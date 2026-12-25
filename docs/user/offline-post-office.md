# A post office with no Internet: the off-grid station

**One computer at the radio runs a RadioPost post office and a gateway. Mail moves by radio,
and over the station's own Wi-Fi.**

| | |
|---|---|
| **Status** | Draft |
| **Version** | 0.7.0 |
| **Updated** | 2026-12-25 |
| **Describes** | RadioPost 0.1.0-beta.87 |
| **Licence** | CC BY 4.0 |

This guide is for an operator who wants RadioPost mail to keep moving when there is no Internet
at all: in the field, after a disaster, or by choice. RadioPost Gateway runs the station's own
post office in its own window. Users call the gateway by radio, as they would any gateway, or
reach it over the station's Wi-Fi with no radio, and their mail stays at the station.

You need no domain published in DNS, no mail server, no certificate and no server on the
Internet. You fill in one form. After that the station runs by itself.

> **Note.** The station has run only in RadioPost's automated tests, on Linux, with a simulated
> radio channel in place of a radio. It has not been run on the air, on Windows or on macOS. A
> test on Windows is planned. [What was tried](#11-what-was-tried) says which steps were run and
> which were not. Try the whole station on the air before you rely on it.

![A whole post office on one computer: users reach the station by radio or by its Wi-Fi](../offline/fig/case-08-off-grid-station.svg)

*A whole post office on one computer, case 8 of [RadioPost when the Internet is missing](../offline/offline-cases.md).*

---

## Contents

1. [What the station does](#1-what-the-station-does)
2. [What you need](#2-what-you-need)
3. [Make the station](#3-make-the-station)
4. [Your own account](#4-your-own-account)
5. [Your users join](#5-your-users-join)
6. [Mail with no radio, on the station's Wi-Fi](#6-mail-with-no-radio-on-the-stations-wi-fi)
7. [Keeping it running](#7-keeping-it-running)
8. [Mail to another station's users](#8-mail-to-another-stations-users)
9. [Try it](#9-try-it)
10. [Setting the station up by hand](#10-setting-the-station-up-by-hand)
11. [What was tried](#11-what-was-tried)
12. [What is not built yet](#12-what-is-not-built-yet)

---

## 1. What the station does

**It carries mail between the station's own users.** Each user has an address at the station's
post office, such as `ana@field.n0call.org`. A user writes a message and calls the gateway, by
radio or over the station's Wi-Fi. The message waits at the post office, and the recipient picks
it up at their next call.

**Users join without the Internet.** Each user gets a code from the operator, then joins in one
of three ways: by radio through the station, on the station's Wi-Fi, or at the station's own
computer. Each checks the post office's key against the fingerprint on the station's card.

**The operator reads their own mail at the station** with no radio: the RadioPost client on the
station's computer reaches the gateway on its *local link*.

**Station-to-station mail (P2P) works as always.** It needs no gateway and no post office at the
time it is sent.

**It does not reach the Internet.** The station has no mail server, so email to an ordinary
address cannot leave and email from the Internet cannot arrive. Mail for users of one other post
office can go by radio, when the two operators set a radio link (section 8).

## 2. What you need

**The station's computer.** RadioPost Gateway runs on Windows, macOS and Linux: a laptop, a mini
PC or a 64-bit Raspberry Pi. The station has run only on Linux so far.

**The programs, downloaded while you still have the Internet.** From RadioPost's
[releases](https://github.com/KK4ODA/RadioPost/releases), RadioPost Gateway for the station's
computer, and RadioPost, the client, for the station's computer and for each user's computer. From
[Aether's releases](https://github.com/KK4ODA/aether-hf/releases), Aether for the radio. Keep
the installers and the manuals (each release has the PDF) on a USB stick.

**A radio and Aether**, set up as [Aether's manual](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md)
says, keying the radio itself (CAT, serial, VOX and so on), as for any gateway
([running a gateway](gateway.md), §1). Aether and RadioPost Gateway read the band rules of the
station's country from a rules file: the United States file is checked by KK4ODA, the United
Kingdom file is a draft not yet checked by a local amateur. With no file for your country, choose
safe mode: you then check every transmission yourself, and the gateway runs nothing on its own.

**A name for the post office**, shaped like a domain: `field.n0call.org`, say. Users' addresses
end in it. Nothing is published in DNS, so any name with a dot in it works. Choose one under a
domain you own: no one else's post office will then ever use it.

**A Wi-Fi router**, if users will join or read mail on their own computers at the station. The
station's computer and theirs join it; it need not reach the Internet. A station whose users all
join by radio, or at the station's computer, needs none.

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

The station's Aether Time can then give the time to the users' computers on the station's Wi-Fi:
tick **Settings**, **Time server for your network** in it, and point each user's computer at the
station's address as its NTP server (Aether Time's README says how, Windows included). Set each
user's clock before they join.

## 3. Make the station

Set Aether up and running first. Then, on a RadioPost Gateway that is not set up yet:

1. Open RadioPost Gateway. Beside **Set up the gateway**, click **Set up a station with no
   Internet**.
2. Fill in the four parts:
   - **1. You**: **Your callsign**, **Your name** and **Your address**, the part before the `@`.
   - **2. Your post office**: **Post office's name**, such as `field.n0call.org`, and **This
     computer's name**, `radiopost-station.local` unless you change it. Users' credentials name
     it, so it cannot change once they have joined. Keep a name that ends in `.local`: users'
     computers then find the station by themselves (section 5). Two stations on one network need
     different names.
   - **3. The station**: **Gateway's callsign** (yours with an SSID, such as `N0CALL-10`),
     **Country** and **Grid**.
   - **4. The radio**: **Modem**, Aether's address as for any gateway. Tick **The modem does not
     check the band rules: I do** only if that is so.

   As you type your callsign, RadioPost suggests the rest from it; change what you like.
3. Click **Make the station**. RadioPost makes the post office, registers the gateway with it and
   starts answering.
4. *The station is made* shows your own code, once. Keep the window open for section 4.

**Start the station when this computer starts** is ticked when you make the station: the computer
then starts RadioPost Gateway when you sign in, and it answers, so the station comes back by itself
after a power cut. It is Setup's **Start with the computer**. Set the computer's account to sign
in by itself, and set its sleep to **Never**: a computer that sleeps answers no calls.

The post office listens on port 8770 of this computer, and the gateway's local link on port 8623,
on every network it is on. On Windows, when asked whether RadioPost Gateway may use networks,
allow **Private** networks only, and make the station's Wi-Fi a private one (**Settings**,
**Network & Internet**, the network's **Properties**, **Private network**).

## 4. Your own account

Enroll your account in the RadioPost app on the station's computer, while *The station is made*
is still open:

1. In the app, on **Setup**, under *Enroll with your post office*, choose **I have a code**.
2. Type the **Address**, **Callsign** and **Code** shown, and in **Post office (if not in DNS)**
   the line the window gives.
3. Click **Enroll**, and check that the app shows the same **Fingerprint** as the gateway's
   window. Then click **Done** in the gateway's window.

The fingerprint is sixteen characters in four groups, such as `3F2A 9C41 07BE D5E8`. Write it on
the station's card (section 5): it is how every user knows they reached this post office and no
other.

The gateway's own credential is listed under your account. Your account is also the post office's
operator's: the **Post office** view in your app is the station's desk, where you set its radio
links (section 8) and see its **Mail out**.

## 5. Your users join

**The Users box** appears among the gateway's boxes once the station is made. **Show** opens it.
For each user, type their name, callsign and the part of the address before the `@`, and click
**Make a code**. A card shows the address, callsign, code, the post office's address and its
fingerprint, with a blank line to write the station's Wi-Fi on. **Print** prints the card alone.
The code works once, and is shown only on this card. Give the card by hand, never in a message by
radio.

Each user then joins in one of three ways.

**By radio, through the station.** In the RadioPost app, **Getting started**, **By radio, through
a station**: the address and post office, the user's callsign, the station's gateway callsign, one
of its channels and the code from the card. **Call and apply** sends the application in an
ordinary call, and the credential comes back in the same call. The code is proven, never sent, so
a listener learns nothing that lets them join in the user's place. A user with no code can apply
with the name on their licence; their application then waits in the Users box under
**Applications waiting**, for you to **Approve** or **Decline**, and the user's **Check now** calls
again to collect the answer. ([The user's manual, 5.6](../manual/manual.md#56-by-radio-through-a-station).)

**On the station's Wi-Fi.** The user joins the station's Wi-Fi and, in **Getting started**,
chooses **A station near me** and **Look for stations**. The station shows up by its post office
and name, such as *field.n0call.org at radiopost-station.local*. The user types the fingerprint on
the card, the address, callsign and code, and clicks **Enroll**. RadioPost keeps nothing unless the
post office's key has the fingerprint typed: any computer on a network can claim to be a station,
so the card decides. A station whose name does not end in `.local` is not listed; such a user
chooses **I have a code** and types the station's address, as in 10.1.
([The user's manual, 5.7](../manual/manual.md#57-a-station-near-me).)

**At the station's computer**, for a user with no computer of their own. In the app's Setup, turn
on **Share this computer** once: type a passcode for each account already on this computer, twice
(six characters at least). The app then opens on *Who is using RadioPost?*, and each person signs
in to their own account with its passcode, the operator included. **Add a user here** takes the
new user's **Name**, **Callsign**, **Address**, **Code**, and a **Passcode** of their choosing. The
account gets a key of its own, made on this computer, and its own address list; it reaches the
gateway on its local link. **Sign out** hands the computer on; ten minutes with nothing clicked or
typed signs out by itself. The passcode keeps one account from reading or sending as another in
the program; it does not hide mail from someone who reads the computer's files directly. A
forgotten passcode cannot be recovered: revoke that device and add the user again with a new code.

In the Users box, **Accounts** lists each account and each device enrolled in it, with its
credential's end. **Revoke**, once you confirm, stops a device at once, for example a lost laptop.

## 6. Mail with no radio, on the station's Wi-Fi

A user's laptop on the station's Wi-Fi, enrolled at its post office, calls the station's gateway
over the network instead of the air. In the RadioPost app the user picks **Gateway** and types the
gateway's callsign; the line under the call box says *N0CALL-10 is the station on this network:
Call reaches it over the station's Wi-Fi, with no radio*. **Call** then carries an ordinary
session: the gateway checks the user's credential, hands over their mail and takes what they send.
One laptop at a time; a second is told the station is busy.

Anyone on the Wi-Fi can reach the link, as anyone in range can call by radio, but mail moves only
with a credential this post office issued. The Wi-Fi's password is what keeps strangers off it.

## 7. Keeping it running

**Credentials last 90 days.** In their last 30 days, a user's client renews during an ordinary
gateway call, by radio or on the station's Wi-Fi, and every hour while it is open on the station's
Wi-Fi. A credential that has run out renews for 30 days more when the user's computer reaches the
post office on the station's Wi-Fi; by radio, the gateway refuses it, and the user applies again
by radio with a new code (section 5). The gateway renews its own credential by itself.

**Keep the clocks right.** A credential's dates are checked against each computer's clock. A
station whose clock is off by days may find its credential refused, or a renewal not offered when
it should be. Aether Time (section 2) keeps them right.

**Back it up.** In the Users box, **Backups**: type a folder as a whole path, on a USB stick or a
second disk (such as `D:\RadioPost backups`), and a passphrase of 12 characters or more, twice, and
click **Save**. The station then writes a copy of itself, post office, accounts and mail included,
once a day, and keeps the newest seven. **Back up now** writes one at once. Each backup is sealed
with the passphrase: write it down and keep it with the stick, since without it a backup cannot be
read.

**Restoring.** On a new computer, install RadioPost Gateway and, beside **Set up the gateway**,
click **Restore a station from a backup**, choose the `.rpbackup` file and type its passphrase. The
station comes back with the same post office, fingerprint, accounts and mail. Users enrolled before
then reach it as before, once **This computer's name** points to the new computer: a `.local` name
does so by itself. Set the **Backups** folder and passphrase again: they are not in the backup.

**What the operator sees.** The desk's **Mail out** lists no mail for the station's own users,
since they read it by radio. Mail for other domains waits there until a radio link carries it
(section 8) or you drop it.

**What fails and does no harm.** Update checks, lookups of other post offices in DNS, and the
clients' renewals over the Internet each fail and say so. Nothing waits on them.

## 8. Mail to another station's users

Two stations with no Internet can carry mail between their users by radio. The two operators
first trade, by voice or on paper, each post office's name, its key's fingerprint and its
gateway's callsign and windows. Then each sets, at the desk in their own app:

1. On the **Post offices** tab, the other post office's name and its key's fingerprint, then
   **Know by fingerprint**. Its key is kept only when it comes on the air with that fingerprint.
2. Under **Settings**, **Radio links**: the other post office's name, this station's gateway,
   which makes the call, the other station's gateway, which answers, and that gateway's dial and
   window. Then **Save link**.

Mail for the other station's users waits 15 minutes in **Mail out**, then goes when this station's
gateway calls the other's in one of its windows. The gateway calls in every window, to collect
too, and one call carries mail both ways. If the Internet comes back first, the first road to
deliver wins and the other copy is dropped. One hop only: a third station's users are not reached
through the second. The [server guide, 13.1 and 13.3](post-office.md#133-a-radio-link-to-another-post-office)
has the details, and [case 10](../offline/offline-cases.md#case-10-two-post-offices-with-no-internet-linked-by-radio)
the picture. The link has run only in automated tests, with networking switched off; it has not
been on the air.

## 9. Try it

Before you need the station, send mail both ways:

1. On a user's station, write a message to the operator and call the gateway, `N0CALL-10`, by
   radio. Users call it by its callsign: with no Internet, their client has no gateway list.
2. On the station's computer, in the operator's RadioPost client, call `N0CALL-10`. The call goes
   over the local link, with no radio, and the message arrives.
3. Reply. The user calls the gateway again and picks up the reply.
4. On a laptop on the station's Wi-Fi, call the gateway with no radio (section 6).
5. Switch the station's computer off and on, and do it again. The station comes back by itself.
6. Restore a backup on a spare computer (section 7), with the first one switched off.

## 10. Setting the station up by hand

Before RadioPost Gateway had **Set up a station with no Internet**, an off-grid station was made by
hand: the post office (`radiopost-po`, in the tools archive) as a program of its own, beside a
gateway that is told where it is. The steps stay here for an operator who wants the post office
apart from the gateway, on a computer with no screen, say. Section 3 is simpler and is what the
rest of this guide describes; a station made by hand has no Users box, no backups to a folder and
no **A station near me**.

The tools archive is `radiopost-tools-linux-x64.zip` (`linux-arm64` on a Raspberry Pi,
`windows-x64` or `macos-arm64` otherwise), on the same releases page.

### 10.1 The post office's address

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

### 10.2 Set up the post office

These steps are for Linux, and were run on Linux with a simulated channel, typed in a terminal on the station's computer. Put your own name for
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
   programs can. Then add `"mail_server": false` to `/var/lib/radiopost/config.json`, before
   the last `}` and after a comma, so that the post office keeps no copies for a mail server it
   does not have (section 7). This line was not part of the run in section 11.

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

**On Windows.**

None of the Windows steps has been run. The programs are the same ones, built for Windows, and
RadioPost's client and RadioPost Gateway are in use on Windows; the post office has never run
there. The commands are for Windows PowerShell, in your own user, not as administrator unless a
step says so.

1. **Unpack the tools** into a folder in your own user folder, where other users of the computer
   cannot read the post office's key (Windows does not restrict `key.hex` by itself): right-click
   `radiopost-tools-windows-x64.zip`, **Extract All**, and give the folder
   `C:\Users\<you>\RadioPost-PO`.

2. **Name the station for itself.** Add the line `127.0.0.1 radiopost-station` to the station's
   own hosts file, as 10.1 says for a user's Windows computer. In Notepad's **Open** box,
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

### 10.3 Codes for the users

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

### 10.4 Enroll each computer

On each computer, with its hosts line in place (10.1) and its clock right:

1. Open RadioPost. On **Setup**, under *Enroll with your post office*, choose **I have a code**.
2. Type the **Address**, the **Callsign** and the **Code**, and in **Post office (if not in DNS)**
   the base URL: `http://radiopost-station:8770/rp/v1`.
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

### 10.5 Set up the gateway

Install RadioPost Gateway on the station's computer and follow [running a gateway](gateway.md),
§2, with these changes:

- **Step 1, the gateway.** Its callsign, such as `N0CALL-1`; **Modem** the Aether on this
  computer, as usual; **Country** where it operates.
- **Step 3, post offices**, before you register: **Domain** `field.n0call.org`, **API address**
  `http://radiopost-station:8770/rp/v1`, then **Save**. DNS does not know this post office, so the
  gateway must be told where it is.
- **Step 2, register**, with your own account (the operator's, enrolled in 10.4).
- Copies placed ahead are not needed: the gateway always reaches its post office.

**The rules.** Aether and the gateway read the rules of the station's country from a rules file
(section 2). With none for your country, choose safe mode in Aether's Setup step 1 and check
every transmission yourself, as your licence requires.

With the command line (for this guide it was run with the simulated channel as the modem, not Aether):

```
radiopost-gateway init --callsign N0CALL-1 --modem ws://127.0.0.1:8515/v1 --country US
radiopost-gateway post-office --domain field.n0call.org --url http://radiopost-station:8770/rp/v1
radiopost-gateway register --grid KP34
radiopost-gateway serve
```

`register` says *N0CALL-1 registered with field.n0call.org's post office*, and `serve` says
*field.n0call.org's post office: keys and revocations kept*.

## 11. What was tried

**Station mode (sections 3 to 9).** RadioPost's automated tests run the station on Linux with a
simulated radio channel: making it, enrolling, renewing and refusing a revoked device (design 10's
M1 to M5); its window, with real panels and the real client, from **Set up a station with no
Internet** to a user's mail (W1 to W14 of `tools/station_check.mjs`); backups and restoring (B1 to
B6); **A station near me** (L1 to L5); the local link on the Wi-Fi (N1 to N4); accounts at the
station's computer (A2 to A5, A7); joining by radio (end to end over a simulated radio, and the
conformance test G-11); and the radio link between two stations (L1 and L2, with networking
switched off). None of it has run on the air, on Windows or on macOS.

**By hand (section 10).** On 2026-12-24, with RadioPost 0.1.0-beta.79 built on Linux, in a network
namespace with no route to the Internet (a check fetch of `github.com` failed). The radio was
RadioPost's simulated channel (`rpmi-loopback`) between the gateway and one user.

| Step | Run |
|---|---|
| 10.2: `init` with a LAN address, with `127.0.0.1`, and with a name; `serve`; the info document read | Yes, Linux. The systemd unit, the `ufw` rule and `"mail_server": false` were not run. |
| 10.3: codes for the operator and a user | Yes |
| 10.4: two clients enrolled by typed address, the key trusted from the info document | Yes, command-line client. The app's form was not used. |
| A client enrolling at another address for the same post office | Refused (*signature-invalid*), as 10.1 says |
| 10.5: gateway made, its post office named, registered, answering | Yes, command line, country `US` and `FI`. With the simulated channel, not Aether. |
| Section 9's first three steps: a message by radio to the operator, picked up on the local link, a reply picked up by radio | Yes |
| Post office and gateway stopped and started again, mail sent again | Yes |
| Renewal by radio | Not run here. RadioPost's automated tests cover it (the client's and the gateway's). |
| Aether, a radio, the air | Not run |
| Windows: every step of 10.2's *On Windows*, the codes on Windows, the client and the gateway enrolled and registered there | Not run. Checked against the code only: the commands and their options are the ones the Linux run used, and nothing in the post office is Linux-only but setting file permissions. Wine 9.0 would not start in the test container, so the Windows program was not run under it either. |
| macOS | Not run |
| Aether Time setting the clocks and serving them on the local network | Not run with this station. Section 2 follows Aether Time's README. |
| The operator's desk over the local network | Not run |

One thing was seen that the guide does not cover: on the simulated channel, a call that came less
than a second after a local-link session ended went unanswered, and the same call two seconds
later was answered. On the air a call's tries are seconds apart, so it should not show there.

## 12. What is not built yet

- **No ordinary email.** The station has no mail server; mail reaches only its own users, and one
  other post office's over a radio link.
- **One hop only.** A radio link reaches the users of the post office at its other end, not those
  of a third.
- **A credential that ran out does not renew by radio.** It renews on the station's Wi-Fi for 30
  days; by radio the user applies again.
- **One address.** The post office takes one base URL, and every client signs it. **This
  computer's name** cannot change once users have joined; a restored station keeps it.
- **One laptop at a time** on the local link over the Wi-Fi.

---

## Change log

| Version | Date | Changes |
|---|---|---|
| 0.7.0 | 2026-12-25 | Rewritten to lead with station mode in RadioPost Gateway (**Set up a station with no Internet**, the Users box and its card, joining by radio, on the Wi-Fi as **A station near me** or at the station's computer with **Share this computer**, the local link on the Wi-Fi, backups and restoring, **Start with the computer**), the radio link to another station, and case 8's picture. The setup by hand is section 10, its Windows steps still marked not run; `"mail_server": false` added to it. Rules files and safe mode in place of Aether's *None*. What was tried lists station mode's automated tests. |
| 0.6.0 | 2026-12-25 | Section 10: mail to another station's users goes by radio in the partner gateway's window, both ways in one call; one hop only. |
| 0.5.0 | 2026-12-25 | Section 10: a radio link to another station's post office can be set; mail for its users waits at the gateway until the session between the gateways is built. |
| 0.4.0 | 2026-12-25 | Section 10: two stations can know each other's post office by the fingerprint of its key; the radio link for their mail is not built yet. |
| 0.3.0 | 2026-12-24 | Aether Time recommended for the clocks in sections 2 and 9: what it takes time from, its holdover, and the station serving time to the users' computers. |
| 0.2.0 | 2026-12-24 | The Windows steps written out (folder, hosts file, firewall and private network, `curl.exe`, a scheduled task that runs on battery and past three days, sleep, codes, backups), all marked not run. |
| 0.1.0 | 2026-12-24 | First draft: a post office and a gateway on one computer with no Internet, its address by a name in the hosts files, the steps run on Linux with a simulated channel, and what was not tried. |
