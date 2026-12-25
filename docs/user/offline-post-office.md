# A post office with no Internet: the off-grid station

**One computer at the radio runs a RadioPost post office and a gateway. Mail moves by radio
only.**

| | |
|---|---|
| **Status** | Draft |
| **Version** | 0.6.0 |
| **Updated** | 2026-12-25 |
| **Describes** | RadioPost 0.1.0-beta.86 |
| **Licence** | CC BY 4.0 |

This guide is for an operator who wants RadioPost mail to keep moving when there is no Internet
at all: in the field, after a disaster, or by choice. The station's computer runs the post office
(`radiopost-po`), RadioPost Gateway and Aether. Users call the gateway by radio, as they would
any gateway, and the gateway carries their sessions to the post office on the same computer.

You need no domain published in DNS, no mail server, no certificate and no server on the
Internet. You type a few commands once. After that the station runs by itself.

> **Note.** This setup has been run on Linux, with the radio replaced by RadioPost's simulated
> channel. It has not been run on the air, on Windows or on macOS. [What was tried](#11-what-was-tried)
> says which steps were run and which were not. Try the whole station on the air before you rely
> on it.

---

## Contents

1. [What the station does](#1-what-the-station-does)
2. [What you need](#2-what-you-need)
3. [The post office's address](#3-the-post-offices-address)
4. [Set up the post office](#4-set-up-the-post-office)
5. [Codes for the users](#5-codes-for-the-users)
6. [Enroll each computer](#6-enroll-each-computer)
7. [Set up the gateway](#7-set-up-the-gateway)
8. [Try it](#8-try-it)
9. [Keeping it running](#9-keeping-it-running)
10. [What is not built yet](#10-what-is-not-built-yet)
11. [What was tried](#11-what-was-tried)

---

## 1. What the station does

**It carries mail between the post office's own users.** Each user has an address at the post
office, such as `ana@field.n0call.org`. A user writes a message, calls the gateway, and the
message waits at the post office. The recipient picks it up at their next call to the gateway.

**The operator reads their own mail at the station** with no radio: the RadioPost client on the
station's computer reaches the gateway on its *local link* ([the user's manual, *Your own mail at
your gateway*](../manual/manual.md#your-own-mail-at-your-gateway)).

**Station-to-station mail (P2P) works as always.** It needs no gateway and no post office at the
time it is sent.

**It does not reach the Internet.** Email to an ordinary address, and mail to users of another
post office, waits at the post office with nowhere to go. Email from the Internet cannot arrive.

**Each user's computer must reach the post office once**, over a local network or at the
station, to enroll. After that, users need only the radio. Their credentials last 90 days and
renew by radio (section 9).

## 2. What you need

**The station's computer.** A Linux computer is what this guide was run on: a laptop, a mini PC
or a 64-bit Raspberry Pi. Windows and macOS have the same programs, untried for this.

**The programs, downloaded while you still have the Internet.** From RadioPost's
[releases](https://github.com/KK4ODA/RadioPost/releases):

- RadioPost Gateway, the installer for your system;
- RadioPost, the client, for the station's computer and for each user's computer;
- the tools archive: `radiopost-tools-linux-x64.zip` (`linux-arm64` on a Raspberry Pi,
  `windows-x64` or `macos-arm64` otherwise). It holds `radiopost-po`, the post office.

And from [Aether's releases](https://github.com/KK4ODA/aether-hf/releases), Aether for the
radio. Keep the installers and the manuals (each release has the PDF) on a USB stick.

**A radio and Aether**, set up as [Aether's manual](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md)
says, keying the radio itself (CAT, serial, VOX and so on), as for any gateway
([running a gateway](gateway.md), §1).

**A name for the post office**, shaped like a domain: `field.n0call.org`, say. Users' addresses
end in it. Nothing is published in DNS, so any name with a dot in it works. Choose one under a
domain you own: no one else's post office will then ever use it.

**A local network for enrolling**: a Wi-Fi router the station's computer and the users' computers
join. Each computer needs it once. Users can also bring their computers to the station.

**A correct clock.** Credentials have a start and an end, so every computer's clock must be right
to within a few minutes. With no Internet to set the time, install
[Aether Time](https://github.com/KK4ODA/Aether-Time) on the station's computer. It runs on
Windows, macOS and Linux (a Raspberry Pi too), as a service that sets the clock, and takes time
from a GPS receiver (serial, USB, Bluetooth or over the network), from gpsd, or from the DT of
FT8 and FT4 decodes. While the computer is still online it learns the GPS receiver's delay; if
every source is lost it keeps correcting from the clock's measured drift. Install it, connect the
GPS and let it learn while you still have the Internet. Its downloads are on its
[releases page](https://github.com/KK4ODA/Aether-Time/releases); the Windows installer is not
code-signed yet, so SmartScreen may warn (**More info**, **Run anyway**).

The station's Aether Time can then give the time to the users' computers on the local network:
tick **Settings**, **Time server for your network** in it, and point each user's computer at the
station's address as its NTP server (Aether Time's README says how, Windows included). Set each
user's clock before they enroll.

## 3. The post office's address

The post office answers at one address, its *base URL*. Every computer that enrolls, and the
gateway, sign that exact address. If it changes, nothing that signed it works there any more: each
user must enroll again.

So give the address a **name**, and let each computer find the station by that name:

```
http://radiopost-station:8770/rp/v1
```

- **On the station's computer**, the name means the computer itself. It works with the network
  cable out or the router off, so the gateway always reaches its post office.
- **On a user's computer**, for enrolling, the name means the station's address on the local
  network, such as `192.168.1.10`.

Each computer learns the name from a line in its *hosts* file.

**On the station's computer** (Linux), once:

```
echo '127.0.0.1 radiopost-station' | sudo tee -a /etc/hosts
```

**On a user's computer**, before enrolling, with the station's address on your network (find it
on the station with `hostname -I`):

- Linux or macOS:

  ```
  echo '192.168.1.10 radiopost-station' | sudo tee -a /etc/hosts
  ```

- Windows: open Notepad as administrator (right-click it, **Run as administrator**), open
  `C:\Windows\System32\drivers\etc\hosts` (choose **All files** in the **Open** box), add the
  line `192.168.1.10 radiopost-station` at the end, and save.

The user's line can be removed once the computer has enrolled. Leave it if the user will enroll
again later.

> **Note.** A fixed address in place of the name, such as `http://192.168.1.10:8770/rp/v1`, also
> works, with no hosts files. But the station's computer must then keep that address: a laptop
> whose Wi-Fi drops, or a router that is switched off, takes it away, and the gateway can no
> longer reach its own post office.

## 4. Set up the post office

These steps are for Linux, typed in a terminal on the station's computer. Put your own name for
the post office, your callsign and your address in place of `field.n0call.org`, `N0CALL` and
`n0call@field.n0call.org`. `--country` is where the station operates, two letters.

1. **Unpack the tools** and put the post office in place:

   ```
   unzip radiopost-tools-linux-x64.zip
   sudo install -m 0755 radiopost-tools-linux-x64/radiopost-po /usr/local/bin/
   sudo useradd --system --home-dir /var/lib/radiopost --create-home --shell /usr/sbin/nologin radiopost
   ```

2. **Make the post office:**

   ```
   sudo -u radiopost radiopost-po --dir /var/lib/radiopost init --domain field.n0call.org \
       --base-url http://radiopost-station:8770/rp/v1 --listen 0.0.0.0:8770 \
       --operator N0CALL --contact n0call@field.n0call.org --country US
   ```

   It makes the post office's key (`key.hex`), its settings and an empty list of accounts. It
   prints DNS records to publish: there is nothing to publish, so leave them. `--listen 0.0.0.0`
   lets the users' computers reach it over the local network; without it, only the station's own
   programs can.

3. **Start it with the computer.** Write this file as `/etc/systemd/system/radiopost-po.service`
   (for example with `sudo nano`):

   ```ini
   [Unit]
   Description=RadioPost post office
   After=network.target

   [Service]
   ExecStart=/usr/local/bin/radiopost-po --dir /var/lib/radiopost serve
   User=radiopost
   Restart=on-failure

   [Install]
   WantedBy=multi-user.target
   ```

   Then:

   ```
   sudo systemctl daemon-reload
   sudo systemctl enable --now radiopost-po
   ```

4. **Check it answers:**

   ```
   curl -s http://radiopost-station:8770/rp/v1/info | head -c 60; echo
   ```

   It prints the start of the post office's signed info document, letters and dots such as
   `eyJhbGciOiJFZERTQSIs…`. `journalctl -u radiopost-po` shows its log. Its lines
   *no `smtp` in config.json: email waits in `outgoing`* and *mail sent and picked up by radio is
   not shown in mail programs* are expected: this post office has no mail server.

5. **Let the local network in**, if the computer has a firewall. With `ufw`, for a network
   `192.168.1.x`:

   ```
   sudo ufw allow from 192.168.1.0/24 to any port 8770 proto tcp
   ```

### On Windows

None of the Windows steps has been run. The programs are the same ones, built for Windows, and
RadioPost's client and RadioPost Gateway are in use on Windows; the post office has never run
there. The commands are for Windows PowerShell, in your own user, not as administrator unless a
step says so.

1. **Unpack the tools** into a folder in your own user folder, where other users of the computer
   cannot read the post office's key (Windows does not restrict `key.hex` by itself): right-click
   `radiopost-tools-windows-x64.zip`, **Extract All**, and give the folder
   `C:\Users\<you>\RadioPost-PO`.

2. **Name the station for itself.** Add the line `127.0.0.1 radiopost-station` to the station's
   own hosts file, as section 3 says for a user's Windows computer. In Notepad's **Open** box,
   choose **All files**: the file `hosts` has no extension and does not show otherwise.

3. **Make the post office:**

   ```
   cd $HOME\RadioPost-PO\radiopost-tools-windows-x64
   .\radiopost-po.exe --dir "$HOME\RadioPost-PO\data" init --domain field.n0call.org --base-url http://radiopost-station:8770/rp/v1 --listen 0.0.0.0:8770 --operator N0CALL --contact n0call@field.n0call.org --country US
   ```

   It makes the folder `data` and the same files as on Linux.

4. **Run it:**

   ```
   .\radiopost-po.exe --dir "$HOME\RadioPost-PO\data" serve
   ```

   It runs while this window stays open and writes its log there. Windows Firewall asks whether to
   let it reach networks: tick **Private networks** and allow it. The station's network must then
   be a private one: in **Settings**, **Network & Internet**, the Wi-Fi network's **Properties**,
   choose **Private network**. Leave the window open for the steps that follow.

5. **Check it answers**, in a second PowerShell window:

   ```
   curl.exe -s http://radiopost-station:8770/rp/v1/info
   ```

   Type `curl.exe`, not `curl`: in Windows PowerShell `curl` is another command. It prints the
   post office's signed info document, letters and dots such as `eyJhbGciOiJFZERTQSIs…`.

6. **Start it with the computer.** Close the window of step 4, open PowerShell as administrator
   (right-click it, **Run as administrator**), and make a task that starts the post office when
   you log on:

   ```
   $po = "$HOME\RadioPost-PO\radiopost-tools-windows-x64\radiopost-po.exe"
   $run = New-ScheduledTaskAction -Execute $po -Argument "--dir `"$HOME\RadioPost-PO\data`" serve"
   $when = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
   $how = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0 -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
   Register-ScheduledTask -TaskName "RadioPost post office" -Action $run -Trigger $when -Settings $how
   ```

   A task made by hand in Task Scheduler stops after three days and does not start on battery
   unless told otherwise; these settings tell it. The post office then runs with no window: check
   it with step 5. Set the computer's account to sign in by itself, or sign in after each start.

7. **Keep the computer awake.** In **Settings**, **System**, **Power**, set sleep to **Never**,
   on battery and plugged in. A computer that sleeps answers no calls.

## 5. Codes for the users

Each user enrolls with a one-time code, good for a week. Make one for yourself first: your account
is the post office's operator's, and the gateway registers through it.

```
sudo -u radiopost radiopost-po --dir /var/lib/radiopost code --address n0call@field.n0call.org --operator N0CALL --send --receive --name 'Pat'
```

It prints the code and whom it is for:

```
LWL9-AKG8  for n0call@field.n0call.org (N0CALL), good for a week
N0CALL operates this post office: whoever enrolls with this code can use the desk
no mailbox made: no way to make mailboxes is set: make it in the mail server, or set one in Settings
email from outside is refused for the account until it has one
```

The last two lines are about a mail server's mailbox. This post office has no mail server, so
leave them.

Then one code a user, with each user's address, callsign and name:

```
sudo -u radiopost radiopost-po --dir /var/lib/radiopost code --address ana@field.n0call.org --operator N1ANA --send --receive --name 'Ana'
```

On Windows, with the post office running, the same commands in PowerShell are:

```
cd $HOME\RadioPost-PO\radiopost-tools-windows-x64
.\radiopost-po.exe --dir "$HOME\RadioPost-PO\data" code --address ana@field.n0call.org --operator N1ANA --send --receive --name "Ana"
```

`code` asks the running post office for the code, on the station's own port 8771: it fails when
the post office is not running.

Give each code to its user by hand or by voice, never in a message by radio. `--send` and
`--receive` let the account send and receive mail.

## 6. Enroll each computer

On each computer, with its hosts line in place (section 3) and its clock right:

1. Open RadioPost. Its **Getting started** looks the post office up in DNS, which this post office
   is not in: click **Set up later**.
2. Open **Setup**, the box **Enroll with your post office**. Type the **Address**, the
   **Callsign** and the **Code**, and in **Post office (if not in DNS)** the base URL:
   `http://radiopost-station:8770/rp/v1`.
3. Click **Enroll**.

The client says it enrolled, and that it trusts the post office's key *from its info document …
signed by the key that signed this credential (DNS gave none)*. That is right for this station:
the key came with the credential.

Enroll the station's own client too, as the operator: the gateway registers through it, and the
operator reads their mail there.

With the command-line client the same is:

```
radiopost enroll --address ana@field.n0call.org --operator N1ANA --code CXFL-9F8B --post-office http://radiopost-station:8770/rp/v1
```

## 7. Set up the gateway

Install RadioPost Gateway on the station's computer and follow [running a gateway](gateway.md),
§2, with these changes:

- **Step 1, the gateway.** Its callsign, such as `N0CALL-1`; **Modem** the Aether on this
  computer, as usual; **Country** where it operates.
- **Step 3, post offices**, before you register: **Domain** `field.n0call.org`, **API address**
  `http://radiopost-station:8770/rp/v1`, then **Save**. DNS does not know this post office, so the
  gateway must be told where it is.
- **Step 2, register**, with your own account (the operator's, enrolled in section 6).
- Copies placed ahead are not needed: the gateway always reaches its post office.

**Aether's rules.** In the United States, Aether checks the band rules as for any gateway. Its
only other profile is *None*: elsewhere, set **Rules** to *None* in Aether's Setup step 1 and
check every transmission yourself, as your licence requires.

With the command line (for this guide it was run with the simulated channel as the modem, not Aether):

```
radiopost-gateway init --callsign N0CALL-1 --modem ws://127.0.0.1:8515/v1 --country US
radiopost-gateway post-office --domain field.n0call.org --url http://radiopost-station:8770/rp/v1
radiopost-gateway register --grid KP34
radiopost-gateway serve
```

`register` says *N0CALL-1 registered with field.n0call.org's post office*, and `serve` says
*field.n0call.org's post office: keys and revocations kept*.

## 8. Try it

Before you need the station, send mail both ways:

1. On a user's station, write a message to the operator and call the gateway, `N0CALL-1`, by
   radio. Users call it by its callsign: with no Internet, their client has no gateway list.
2. On the station's computer, in the operator's RadioPost client, call `N0CALL-1`. The call goes
   over the local link, with no radio, and the message arrives.
3. Reply. The user calls the gateway again and picks up the reply.
4. Switch the station's computer off and on, and do it again. The post office and the gateway
   come back by themselves.

## 9. Keeping it running

**Credentials last 90 days.** In their last 30 days, a user's client asks for a new one during an
ordinary gateway call, and the post office gives it by radio. Someone who makes no gateway call in
those 30 days needs a new code and must enroll again (sections 5 and 6), over the local network or
at the station. The gateway renews its own credential from the post office by itself.

**Keep the clocks right.** A credential's dates are checked against each computer's clock. A
station whose clock is off by days may find its credential refused, or a renewal not offered when
it should be. Aether Time (section 2) keeps them right.

**Back it up.** The post office writes a backup each day to `/var/lib/radiopost/backups/`
(`RadioPost-PO\data\backups\` on Windows). Copy that folder and `key.hex` beside it to a USB
stick now and then, and keep the stick
apart from the computer. `key.hex` is the post office's identity: with it lost, every user must
enroll again with a new post office.

**What the operator sees.** The desk in the operator's client (the user's manual, Part 4) reaches
the post office through `radiopost-station` too. Its **Mail out** fills with a copy of each
message: the post office means to put each one in the user's mail-server mailbox as well, and
there is no mail server. Those copies never go anywhere, and the radio mail is not affected.

**What fails and does no harm.** Update checks, lookups of other post offices, and the client's
Internet renewal attempts each fail and say so. Nothing waits on them.

## 10. What is not built yet

These would make the station simpler or sturdier. None is needed for the steps above.

- **One address only.** The post office takes one base URL, and every client signs it. With a
  second address for the station's own programs (or the gateway reaching its post office by the
  local link), the hosts files of section 3 would not be needed.
- **Getting started takes no address.** It finds the post office in DNS only, so offline users
  enroll from Setup.
- **No mail-server-free setting.** A post office with no mail server still queues a mail-server
  copy of each message in **Mail out** (section 9).
- **No installer for this station.** `radiopost-po install` sets up a public server with a mail
  server and DNS. The steps here are by hand, and on Windows the post office has no service of its own:
  it runs from a scheduled task.
- **Mail to another station's users goes only in a window.** Two such stations know each other's
  post office by the fingerprint of its key ([server guide, 13.1](post-office.md#131-a-post-office-with-no-internet))
  and set a radio link ([server guide, 13.3](post-office.md#133-a-radio-link-to-another-post-office)).
  Mail for the other station's users waits 15 minutes in **Mail out**, then goes when this station's
  gateway calls the other's in its window; one call carries mail both ways. One hop only: a third
  station's users are not reached through the second.
- **No enrollment by radio.** A user who makes no gateway call in their credential's last 30 days
  must reach the station's network, or the station, to enroll again.

## 11. What was tried

On 2026-12-24, with RadioPost 0.1.0-beta.79 built on Linux, in a network namespace with no route
to the Internet (a check fetch of `github.com` failed). The radio was RadioPost's simulated
channel (`rpmi-loopback`) between the gateway and one user.

| Step | Run |
|---|---|
| Section 4: `init` with a LAN address, with `127.0.0.1`, and with a name; `serve`; the info document read | Yes, Linux. The systemd unit and `ufw` rule were not run. |
| Section 5: codes for the operator and a user | Yes |
| Section 6: two clients enrolled by typed address, the key trusted from the info document | Yes, command-line client. The app's Setup form was not used. |
| A client enrolling at another address for the same post office | Refused (*signature-invalid*), as section 3 says |
| Section 7: gateway made, its post office named, registered, answering | Yes, command line, country `US` and `FI`. With the simulated channel, not Aether. |
| Section 8: a message by radio to the operator, picked up on the local link, a reply picked up by radio | Yes |
| Section 8: post office and gateway stopped and started again, mail sent again | Yes |
| Section 9: renewal by radio | Not run here. RadioPost's automated tests cover it (the client's and the gateway's). |
| Aether, a radio, the air | Not run |
| Windows: every step of section 4's *On Windows*, the codes on Windows, the client and the gateway enrolled and registered there | Not run. Checked against the code only: the commands and their options are the ones the Linux run used, and nothing in the post office is Linux-only but setting file permissions. Wine 9.0 would not start in the test container, so the Windows program was not run under it either. |
| macOS | Not run |
| Aether Time setting the clocks and serving them on the local network | Not run with this station. Section 2 follows Aether Time's README. |
| The operator's desk over the local network | Not run |

One thing was seen that the guide does not cover: on the simulated channel, a call that came less
than a second after a local-link session ended went unanswered, and the same call two seconds
later was answered. On the air a call's tries are seconds apart, so it should not show there.

---

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.6.0 | 2026-12-25 | Section 10: mail to another station's users goes by radio in the partner gateway's window, both ways in one call; one hop only. |
| 0.5.0 | 2026-12-25 | Section 10: a radio link to another station's post office can be set; mail for its users waits at the gateway until the session between the gateways is built. |
| 0.4.0 | 2026-12-25 | Section 10: two stations can know each other's post office by the fingerprint of its key; the radio link for their mail is not built yet. |
| 0.3.0 | 2026-12-24 | Aether Time recommended for the clocks in sections 2 and 9: what it takes time from, its holdover, and the station serving time to the users' computers. |
| 0.2.0 | 2026-12-24 | The Windows steps written out (folder, hosts file, firewall and private network, `curl.exe`, a scheduled task that runs on battery and past three days, sleep, codes, backups), all marked not run. |
| 0.1.0 | 2026-12-24 | First draft: a post office and a gateway on one computer with no Internet, its address by a name in the hosts files, the steps run on Linux with a simulated channel, and what was not tried. |
