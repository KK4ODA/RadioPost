// SPDX-License-Identifier: MIT OR Apache-2.0
//! Winlink over packet: a B2F exchange with an RMS Packet gateway over an AX.25 connected-mode
//! link (`aether_packet::connected`), through any TNC that sends and hears whole frames.
//!
//! A [`Tnc`] is the radio side: a KISS TNC over Bluetooth or a serial line, the phone's own
//! 1200 baud modem, or a simulated channel. [`PacketStream`] turns one link over it into bytes
//! that read and write, so [`crate::exchange::over`] runs on it as it runs on a TCP connection to
//! Winlink's servers. An RMS Packet gateway speaks B2F at once: no telnet login comes first.

use std::collections::VecDeque;
use std::io::{self, Read, Write};

pub use aether_packet::connected::{Config, End};

use aether_packet::connected::{Event as LinkEvent, Link, State};

use crate::b2f::Event;
use crate::exchange::{self, Account, Error, Report};
use crate::mailbox::Mailbox;

/// What sends and hears AX.25 frames (without their FCS), and keeps the time.
pub trait Tnc {
    /// Hand a frame over to be sent.
    ///
    /// # Errors
    /// When the TNC is gone.
    fn send(&mut self, frame: &[u8]) -> io::Result<()>;

    /// The next frame heard, waiting until `until` at most; `None` when none came by then.
    ///
    /// # Errors
    /// When the TNC is gone.
    fn receive(&mut self, until: f64) -> io::Result<Option<Vec<u8>>>;

    /// The time, in seconds on a clock that only moves forward.
    fn now(&self) -> f64;
}

/// How long a read waits with nothing due before it looks again.
const IDLE_WAIT_S: f64 = 1.0;

/// One connected-mode link over a [`Tnc`], as bytes.
pub struct PacketStream<T: Tnc> {
    tnc: T,
    link: Link,
    inbox: VecDeque<u8>,
    ended: Option<End>,
}

impl<T: Tnc> PacketStream<T> {
    /// Call `peer` through the digipeaters `via` and wait until the link is up.
    ///
    /// # Errors
    /// When a callsign is not one, the TNC fails, or the call is refused or not answered.
    pub fn connect(
        tnc: T,
        mycall: &str,
        peer: &str,
        via: &[&str],
        config: Config,
    ) -> io::Result<Self> {
        let mut link = Link::new(mycall, config).map_err(invalid)?;
        let now = tnc.now();
        link.connect(now, peer, via).map_err(invalid)?;
        let mut s = Self {
            tnc,
            link,
            inbox: VecDeque::new(),
            ended: None,
        };
        s.wait_for(|s| s.link.state() != State::Connecting)?;
        if s.link.state() == State::Connected {
            Ok(s)
        } else {
            Err(ended_error(s.ended.as_ref(), peer))
        }
    }

    /// Wait for a call to `mycall` and take it.
    ///
    /// # Errors
    /// When the callsign is not one or the TNC fails.
    pub fn accept(tnc: T, mycall: &str, config: Config) -> io::Result<Self> {
        let mut link = Link::new(mycall, config).map_err(invalid)?;
        link.listen(true);
        let mut s = Self {
            tnc,
            link,
            inbox: VecDeque::new(),
            ended: None,
        };
        s.wait_for(|s| s.link.state() == State::Connected)?;
        s.link.listen(false);
        Ok(s)
    }

    /// End the link once what was written is acknowledged, and wait until it has ended.
    ///
    /// # Errors
    /// When the TNC fails.
    pub fn close(&mut self) -> io::Result<()> {
        let now = self.tnc.now();
        self.link.disconnect(now);
        self.wait_for(|s| s.link.state() == State::Disconnected)
    }

    /// End the link now.
    ///
    /// # Errors
    /// When the TNC fails.
    pub fn abort(&mut self) -> io::Result<()> {
        self.link.abort();
        self.flush_frames()
    }

    /// The other station.
    #[must_use]
    pub fn peer(&self) -> Option<String> {
        self.link.peer()
    }

    /// How the link ended, once it has.
    #[must_use]
    pub fn ended(&self) -> Option<&End> {
        self.ended.as_ref()
    }

    /// The TNC, back.
    pub fn into_tnc(self) -> T {
        self.tnc
    }

    fn flush_frames(&mut self) -> io::Result<()> {
        for f in self.link.take_frames() {
            self.tnc.send(&f)?;
        }
        self.inbox.extend(self.link.take_received());
        for e in self.link.take_events() {
            if let LinkEvent::Disconnected(why) = e {
                self.ended = Some(why);
            }
        }
        Ok(())
    }

    /// Hear frames and run the timers until `done`.
    fn wait_for(&mut self, done: impl Fn(&Self) -> bool) -> io::Result<()> {
        loop {
            self.flush_frames()?;
            if done(self) {
                return Ok(());
            }
            self.step()?;
        }
    }

    /// Wait for one frame or the next timer.
    fn step(&mut self) -> io::Result<()> {
        let now = self.tnc.now();
        let until = self
            .link
            .deadline()
            .unwrap_or(now + IDLE_WAIT_S)
            .min(now + IDLE_WAIT_S);
        if let Some(frame) = self.tnc.receive(until)? {
            let now = self.tnc.now();
            self.link.on_frame(now, &frame);
        }
        let now = self.tnc.now();
        self.link.tick(now);
        Ok(())
    }
}

impl<T: Tnc> Read for PacketStream<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            self.flush_frames()?;
            if !self.inbox.is_empty() {
                let n = buf.len().min(self.inbox.len());
                for (slot, b) in buf.iter_mut().zip(self.inbox.drain(..n)) {
                    *slot = b;
                }
                return Ok(n);
            }
            if self.link.state() == State::Disconnected {
                return match &self.ended {
                    Some(End::ByPeer | End::Asked) | None => Ok(0),
                    Some(other) => Err(io::Error::new(
                        io::ErrorKind::ConnectionAborted,
                        end_text(other),
                    )),
                };
            }
            self.step()?;
        }
    }
}

impl<T: Tnc> Write for PacketStream<T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.link.state() != State::Connected {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "the packet link is down",
            ));
        }
        self.link.send(buf);
        let now = self.tnc.now();
        self.link.tick(now);
        self.flush_frames()?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush_frames()
    }
}

/// Call an RMS Packet gateway and run one exchange with it, as [`exchange::with_cms`] does with
/// Winlink's servers: the outbox offered, what arrives kept, the link ended after.
///
/// # Errors
/// When the call fails, or as [`exchange::over`].
pub fn with_rms_packet<T: Tnc>(
    tnc: T,
    mailbox: &Mailbox,
    account: &Account,
    gateway: &str,
    via: &[&str],
    config: Config,
    progress: impl FnMut(&Event),
) -> Result<Report, Error> {
    let mut link =
        PacketStream::connect(tnc, &account.callsign, gateway, via, config).map_err(Error::Link)?;
    let result = exchange::over(&mut link, &[], mailbox, account, gateway, progress);
    match &result {
        Ok(_) => link.close().map_err(Error::Link)?,
        Err(_) => {
            let _ = link.abort();
        }
    }
    result
}

#[allow(clippy::needless_pass_by_value, reason = "used as a map_err function")]
fn invalid(e: aether_packet::ax25::Ax25Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, e.to_string())
}

fn end_text(why: &End) -> String {
    match why {
        End::Asked => "the link was ended here".into(),
        End::ByPeer => "the other station ended the link".into(),
        End::Refused => "the station called refused the connection".into(),
        End::NoAnswer => "the other station stopped answering".into(),
        End::Error(e) => e.clone(),
    }
}

fn ended_error(why: Option<&End>, peer: &str) -> io::Error {
    match why {
        Some(End::Refused) => io::Error::new(
            io::ErrorKind::ConnectionRefused,
            format!("{peer} refused the connection"),
        ),
        Some(End::NoAnswer) => {
            io::Error::new(io::ErrorKind::TimedOut, format!("{peer} did not answer"))
        }
        Some(other) => io::Error::new(io::ErrorKind::ConnectionAborted, end_text(other)),
        None => io::Error::new(io::ErrorKind::ConnectionAborted, "the call ended"),
    }
}
