// SPDX-License-Identifier: MIT OR Apache-2.0
//! Finding the radio interface (the design's D4): the serial ports and the sound card a radio is
//! keyed and heard through, and what each program's settings must say on this laptop.
//!
//! An interface is the USB devices behind one hub: a DigiRig has a hub with a CP2102 serial
//! bridge and a CM108 sound chip behind it, and an FTDX10 or IC-7300 a hub with its serial
//! bridge and its codec. Windows' device tree says which hub each serial port and each sound
//! endpoint hangs from, so they are grouped by that hub. Endpoints of the laptop's own sound
//! hardware (no USB device above them) are no interface; a hub with serial ports and no sound
//! (a GPS) is none either.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::system::Device;

/// A serial port of an interface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    /// `COM9`.
    pub name: String,
    /// Which of its bridge's ports (`MI_00`, `MI_01` of a CP2105 dual bridge): an FTDX10's CAT
    /// port is its first, its PTT port its second.
    pub role: u8,
}

/// An interface found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interface {
    /// The hub's instance ID: the same interface plugged into the same laptop keeps it.
    pub key: String,
    /// What the member reads (`DigiRig Mobile`).
    pub label: String,
    /// Its serial ports.
    pub ports: Vec<Port>,
    /// Its capture endpoint's name (`Microphone (USB Audio CODEC)`).
    pub input: Option<String>,
    /// Its render endpoint's name (`Speakers (USB Audio CODEC)`).
    pub output: Option<String>,
    /// A serial bridge of it has no driver on this computer: no COM port, and none can be had
    /// without admin rights.
    pub no_driver: bool,
}

impl Interface {
    /// One line for the panel: `DigiRig Mobile · COM4 · USB Audio CODEC`.
    #[must_use]
    pub fn line(&self) -> String {
        let mut parts = vec![self.label.clone()];
        parts.extend(self.ports.iter().map(|p| p.name.clone()));
        if self.no_driver {
            parts.push("no driver for its serial port".into());
        }
        if let Some(a) = self.output.as_ref().or(self.input.as_ref()) {
            parts.push(inner_name(a).to_owned());
        }
        parts.join(" · ")
    }
}

fn upper(s: &str) -> String {
    s.to_ascii_uppercase()
}

/// `VID_10C4&PID_EA60` from an instance ID.
fn vid_pid(id: &str) -> Option<(String, String)> {
    let u = upper(id);
    let vid = u.split("VID_").nth(1)?.get(..4)?.to_owned();
    let pid = u.split("PID_").nth(1)?.get(..4)?.to_owned();
    Some((vid, pid))
}

/// `MI_01` from an instance ID.
fn interface_number(id: &str) -> Option<u8> {
    let u = upper(id);
    u.split("MI_").nth(1)?.get(..2)?.parse().ok()
}

/// `COM9` from `Silicon Labs CP210x USB to UART Bridge (COM9)`.
fn com_name(name: &str) -> Option<String> {
    let start = name.rfind("(COM")?;
    let inner = name[start + 1..].split(')').next()?;
    inner[3..]
        .chars()
        .all(|c| c.is_ascii_digit())
        .then(|| inner.to_owned())
}

/// `USB Audio CODEC` from `Speakers (2- USB Audio CODEC)`: the device part of an endpoint's name,
/// without Windows' instance number.
#[must_use]
pub fn inner_name(endpoint: &str) -> &str {
    let inner = match (endpoint.find('('), endpoint.rfind(')')) {
        (Some(a), Some(b)) if a < b => &endpoint[a + 1..b],
        _ => endpoint,
    };
    strip_instance(inner)
}

fn strip_instance(name: &str) -> &str {
    let digits = name.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && name[digits..].starts_with("- ") {
        &name[digits + 2..]
    } else {
        name
    }
}

/// The same endpoint name without Windows' instance number anywhere in it
/// (`Speakers (2- USB Audio CODEC)` and `Speakers (USB Audio CODEC)` read alike).
#[must_use]
pub fn plain_endpoint(name: &str) -> String {
    match (name.find('('), name.rfind(')')) {
        (Some(a), Some(b)) if a < b => format!(
            "{}({}){}",
            &name[..a],
            strip_instance(&name[a + 1..b]),
            &name[b + 1..]
        ),
        _ => strip_instance(name).to_owned(),
    }
}

const SERIAL_VIDS: &[&str] = &["10C4", "0403", "067B", "1A86", "04D8"];

/// Finds the interfaces among the devices present.
#[must_use]
pub fn find(devices: &[Device]) -> Vec<Interface> {
    let by_id: BTreeMap<String, &Device> = devices.iter().map(|d| (upper(&d.id), d)).collect();
    let ancestors = |d: &Device| -> Vec<&Device> {
        let mut out = Vec::new();
        let mut at = d.parent.as_deref().map(upper);
        while let Some(id) = at {
            let Some(p) = by_id.get(&id) else { break };
            if out.iter().any(|o: &&Device| upper(&o.id) == id) {
                break;
            }
            out.push(*p);
            at = p.parent.as_deref().map(upper);
        }
        out
    };
    // the hub a device hangs from, below the computer's own root hub; a device plugged straight
    // into the computer is its own group, keyed by its USB device
    let group_of = |d: &Device| -> Option<(String, Vec<String>)> {
        let chain = ancestors(d);
        let usb: Vec<&Device> = chain
            .iter()
            .copied()
            .filter(|a| upper(&a.id).starts_with("USB\\") && !upper(&a.id).contains("ROOT_HUB"))
            .collect();
        let top = usb.last()?;
        let hub = usb.iter().find(|a| {
            a.class.eq_ignore_ascii_case("USB") && a.name.to_ascii_lowercase().contains("hub")
        });
        let key = hub.map_or_else(|| top.id.clone(), |h| h.id.clone());
        let vids = std::iter::once(d)
            .chain(usb.iter().copied())
            .filter_map(|x| vid_pid(&x.id))
            .map(|(v, p)| format!("{v}:{p}"))
            .collect();
        Some((key, vids))
    };
    let mut groups: BTreeMap<String, (Interface, Vec<String>)> = BTreeMap::new();
    let entry = |groups: &mut BTreeMap<String, (Interface, Vec<String>)>, key: &str| {
        groups
            .entry(upper(key))
            .or_insert_with(|| {
                (
                    Interface {
                        key: key.to_owned(),
                        label: String::new(),
                        ports: Vec::new(),
                        input: None,
                        output: None,
                        no_driver: false,
                    },
                    Vec::new(),
                )
            })
            .clone()
    };
    for d in devices {
        let id = upper(&d.id);
        let Some((key, vids)) = group_of(d) else {
            continue;
        };
        let mut g = entry(&mut groups, &key);
        g.1.extend(vids);
        if d.class.eq_ignore_ascii_case("Ports") {
            if let Some(name) = com_name(&d.name) {
                let role = std::iter::once(d)
                    .chain(ancestors(d))
                    .find_map(|x| interface_number(&x.id))
                    .unwrap_or(0);
                g.0.ports.push(Port { name, role });
            }
        } else if d.class.eq_ignore_ascii_case("AudioEndpoint") {
            if id.contains("{0.0.1.") {
                g.0.input.get_or_insert_with(|| d.name.clone());
            } else if id.contains("{0.0.0.") {
                g.0.output.get_or_insert_with(|| d.name.clone());
            }
        } else if !d.ok && vid_pid(&d.id).is_some_and(|(v, _)| SERIAL_VIDS.contains(&v.as_str())) {
            g.0.no_driver = true;
        }
        groups.insert(upper(&key), g);
    }
    let mut out: Vec<Interface> = groups
        .into_values()
        .filter(|(i, _)| i.input.is_some() || i.output.is_some())
        .map(|(mut i, vids)| {
            i.ports
                .sort_by(|a, b| a.role.cmp(&b.role).then(a.name.cmp(&b.name)));
            i.ports.dedup();
            i.label = label(&vids, &i);
            i
        })
        .collect();
    out.sort_by(|a, b| a.label.cmp(&b.label).then(a.key.cmp(&b.key)));
    out
}

/// A name for an interface from its chips: a guess for the member's eye, never acted on.
fn label(vids: &[String], i: &Interface) -> String {
    let has = |v: &str| vids.iter().any(|x| x.starts_with(v));
    let cm108 = has("0D8C");
    let codec = has("08BB");
    let cp2102 = has("10C4:EA60");
    let cp2105 = has("10C4:EA70");
    let ftdi = has("0403");
    match () {
        () if cm108 && cp2102 => "DigiRig Mobile".into(),
        () if cm108 && i.ports.is_empty() => "DigiRig Lite or another CM108 interface".into(),
        () if codec && cp2105 => "Radio's own USB (Yaesu)".into(),
        () if codec && cp2102 => "Radio's own USB (Icom)".into(),
        () if codec && ftdi => "Radio's own USB".into(),
        () if codec && i.ports.is_empty() => "USB Audio CODEC (SignaLink or a radio)".into(),
        () => i
            .output
            .as_deref()
            .or(i.input.as_deref())
            .map_or_else(|| "USB interface".into(), |n| inner_name(n).to_owned()),
    }
}

/// What the home computer's values become on this laptop: each COM port of the interfaces the
/// stick was built with to the port here in the same role (or the first), and each of their
/// sound endpoints to this interface's.
#[must_use]
pub fn mapping(home: &[Interface], here: &Interface) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for h in home {
        for p in &h.ports {
            let to = here
                .ports
                .iter()
                .find(|q| q.role == p.role)
                .or_else(|| here.ports.first());
            if let Some(to) = to {
                out.push((p.name.clone(), to.name.clone()));
            }
        }
        for (from, to) in [(&h.input, &here.input), (&h.output, &here.output)] {
            if let (Some(f), Some(t)) = (from, to) {
                out.push((f.clone(), t.clone()));
            }
        }
    }
    out.retain(|(f, t)| f != t);
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn dev(id: &str, class: &str, name: &str, parent: &str) -> Device {
        Device {
            id: id.into(),
            class: class.into(),
            name: name.into(),
            parent: (!parent.is_empty()).then(|| parent.into()),
            ok: true,
        }
    }

    /// A laptop with its own sound, a DigiRig Mobile behind its hub, and a GPS.
    pub(crate) fn digirig_laptop() -> Vec<Device> {
        let root = "USB\\ROOT_HUB30\\4&1";
        let hub = "USB\\VID_1A40&PID_0101\\5&2";
        let cm = "USB\\VID_0D8C&PID_013C\\6&3";
        let cm_if = "USB\\VID_0D8C&PID_013C&MI_00\\7&4";
        let cp = "USB\\VID_10C4&PID_EA60\\D1";
        vec![
            dev(root, "USB", "USB Root Hub (USB 3.0)", "PCI\\VEN_8086"),
            dev(hub, "USB", "Generic USB Hub", root),
            dev(cm, "USB", "USB Composite Device", hub),
            dev(cm_if, "MEDIA", "USB Audio Device", cm),
            dev(
                "SWD\\MMDEVAPI\\{0.0.0.00000000}.{AAA}",
                "AudioEndpoint",
                "Speakers (USB Audio Device)",
                cm_if,
            ),
            dev(
                "SWD\\MMDEVAPI\\{0.0.1.00000000}.{BBB}",
                "AudioEndpoint",
                "Microphone (USB Audio Device)",
                cm_if,
            ),
            dev(cp, "USB", "CP2102N USB to UART Bridge Controller", hub),
            dev(
                "USB\\VID_10C4&PID_EA60\\D1\\PORT",
                "Ports",
                "Silicon Labs CP210x USB to UART Bridge (COM4)",
                cp,
            ),
            dev(
                "SWD\\MMDEVAPI\\{0.0.0.00000000}.{CCC}",
                "AudioEndpoint",
                "Speakers (Realtek(R) Audio)",
                "HDAUDIO\\FUNC_01",
            ),
            dev("USB\\VID_1546&PID_01A7\\G", "USB", "u-blox GNSS", root),
            dev(
                "USB\\VID_1546&PID_01A7\\G\\P",
                "Ports",
                "u-blox GNSS (COM7)",
                "USB\\VID_1546&PID_01A7\\G",
            ),
        ]
    }

    /// The home computer: an FTDX10 (CP2105, two ports) and its codec behind its hub.
    pub(crate) fn ftdx10_home() -> Vec<Device> {
        let root = "USB\\ROOT_HUB30\\1";
        let hub = "USB\\VID_0424&PID_2514\\2";
        let cp = "USB\\VID_10C4&PID_EA70\\3";
        let codec = "USB\\VID_08BB&PID_2901\\4";
        vec![
            dev(root, "USB", "USB Root Hub (USB 3.0)", ""),
            dev(hub, "USB", "Generic USB Hub", root),
            dev(cp, "USB", "USB Composite Device", hub),
            dev(
                "USB\\VID_10C4&PID_EA70&MI_00\\5",
                "Ports",
                "Silicon Labs Dual CP2105 USB to UART Bridge: Enhanced COM Port (COM6)",
                cp,
            ),
            dev(
                "USB\\VID_10C4&PID_EA70&MI_01\\6",
                "Ports",
                "Silicon Labs Dual CP2105 USB to UART Bridge: Standard COM Port (COM7)",
                cp,
            ),
            dev(codec, "MEDIA", "USB Audio CODEC", hub),
            dev(
                "SWD\\MMDEVAPI\\{0.0.0.00000000}.{D}",
                "AudioEndpoint",
                "Speakers (2- USB Audio CODEC)",
                codec,
            ),
            dev(
                "SWD\\MMDEVAPI\\{0.0.1.00000000}.{E}",
                "AudioEndpoint",
                "Microphone (2- USB Audio CODEC)",
                codec,
            ),
        ]
    }

    #[test]
    fn a_digirig_is_one_interface_and_the_gps_none() {
        let found = find(&digirig_laptop());
        assert_eq!(found.len(), 1, "{found:?}");
        let d = &found[0];
        assert_eq!(d.label, "DigiRig Mobile");
        assert_eq!(
            d.ports,
            [Port {
                name: "COM4".into(),
                role: 0
            }]
        );
        assert_eq!(d.output.as_deref(), Some("Speakers (USB Audio Device)"));
        assert_eq!(d.input.as_deref(), Some("Microphone (USB Audio Device)"));
        assert_eq!(d.line(), "DigiRig Mobile · COM4 · USB Audio Device");
    }

    #[test]
    fn a_dual_bridge_keeps_its_ports_roles() {
        let found = find(&ftdx10_home());
        assert_eq!(found.len(), 1);
        let f = &found[0];
        assert_eq!(f.label, "Radio's own USB (Yaesu)");
        assert_eq!(
            f.ports,
            [
                Port {
                    name: "COM6".into(),
                    role: 0
                },
                Port {
                    name: "COM7".into(),
                    role: 1
                }
            ]
        );
    }

    #[test]
    fn a_bridge_without_a_driver_is_said() {
        let mut devices = digirig_laptop();
        devices.retain(|d| !d.name.contains("(COM4)"));
        for d in &mut devices {
            if d.id.starts_with("USB\\VID_10C4") {
                d.ok = false;
            }
        }
        let found = find(&devices);
        assert!(found[0].no_driver);
        assert!(found[0].ports.is_empty(), "{:?}", found[0].ports);
        assert!(found[0].line().contains("no driver"));
    }

    #[test]
    fn home_values_map_to_this_laptops() {
        let home = find(&ftdx10_home());
        let here = &find(&digirig_laptop())[0];
        assert_eq!(
            mapping(&home, here),
            [
                ("COM6".to_owned(), "COM4".to_owned()),
                ("COM7".to_owned(), "COM4".to_owned()),
                (
                    "Microphone (2- USB Audio CODEC)".to_owned(),
                    "Microphone (USB Audio Device)".to_owned()
                ),
                (
                    "Speakers (2- USB Audio CODEC)".to_owned(),
                    "Speakers (USB Audio Device)".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn endpoint_names_read_without_the_instance_number() {
        assert_eq!(
            inner_name("Speakers (2- USB Audio CODEC)"),
            "USB Audio CODEC"
        );
        assert_eq!(
            plain_endpoint("Speakers (12- USB Audio CODEC)"),
            "Speakers (USB Audio CODEC)"
        );
        assert_eq!(com_name("u-blox GNSS (COM17)").as_deref(), Some("COM17"));
        assert_eq!(com_name("Something (COMPANY)"), None);
    }
}
