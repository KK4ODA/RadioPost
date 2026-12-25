<p align="center">
  <img src="app/ui/icon.svg" width="96" height="96" alt="RadioPost's icon: an envelope under two radio waves">
</p>

<h1 align="center">RadioPost</h1>

<p align="center"><b>Email by amateur radio, with no central server.</b></p>

<p align="center">
  <a href="https://github.com/KK4ODA/RadioPost/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/KK4ODA/RadioPost?include_prereleases&label=release"></a>
  <a href="https://github.com/KK4ODA/RadioPost/actions/workflows/check.yml"><img alt="Checks" src="https://github.com/KK4ODA/RadioPost/actions/workflows/check.yml/badge.svg"></a>
  <a href="#licence"><img alt="Licence: MIT or Apache 2.0, documents CC BY 4.0" src="https://img.shields.io/badge/licence-MIT%20%7C%20Apache--2.0%20%7C%20CC%20BY%204.0-blue"></a>
</p>

<p align="center">
  <a href="https://github.com/KK4ODA/RadioPost/releases"><b>Download</b></a> ·
  <a href="docs/manual/manual.md"><b>User's manual</b></a> ·
  <a href="docs/concept/00-concept.md"><b>How it works</b></a> ·
  <a href="spec/README.md"><b>Specifications</b></a>
</p>

RadioPost lets licensed amateurs send and receive **ordinary email by radio**. Your address is an
ordinary one, such as `ana@radiopost.org`, so anyone with Gmail or Outlook can write to you and
read your answers in their usual mail program. They need no radio and no licence. You call a
gateway, another amateur's station on the Internet, and one session sends your outbox and fetches
what waits for you.

![The RadioPost window during a call: the inbox, and a card showing two messages going out and three coming in, about a minute left](docs/images/readme-session.png)

<p align="center"><sub>The RadioPost client in session with the gateway KK4ODA-1 on 3.5915 MHz.
Mail goes both ways in one call.</sub></p>

> **Beta, and on the air.** RadioPost mail has crossed the air through a gateway since
> 2026-11-12, and the project's own post office, `radiopost.org`, has carried email since
> 2026-11-11. Installers for Windows, macOS (Apple Silicon) and Linux are on the
> [releases page](https://github.com/KK4ODA/RadioPost/releases), and the programs update
> themselves. The protocols RP-0 to RP-6 are Stable.

## What sets it apart

Email by radio is not new. This is what RadioPost does differently:

* **Your own address.** An ordinary email address at your post office's domain, such as
  `ana@radiopost.org` or your club's own, not a callsign at one shared domain.
* **No central server.** Clubs and groups run post offices on their own domains, and these work
  as one network, as email providers do. Adding a gateway or a post office needs nobody's
  permission.
* **Any gateway serves any user.** A gateway checks your credential itself, with no Internet
  needed for the check, and passes your session to your own post office, whoever runs the gateway.
* **Open from end to end.** The protocols are published, with test vectors and a conformance
  tester, and the client, the gateway and the post office are open source. Anyone can write a
  program that works with everyone else's. Nothing is encrypted, and every byte RadioPost sends
  follows a published format: over Aether, whose waveform is published too, anyone can read a
  recorded session.
* **Any modem.** One protocol over Aether HF, Mercury, VARA HF and FM, Data2G, ARDOP, AX.25
  packet or TCP, each through a small adapter. A gateway can answer on several modems.
* **Mail keeps moving when the Internet is down.** Your usual gateway holds copies of your new
  mail ahead of time, keeps what you send, hands mail between its own users at once, and can pass
  its queue by radio to a partner gateway that still reaches the Internet.
* **Few turnarounds.** A gateway session takes five transmissions, where the usual radio mail
  exchange takes eight to ten. The list of what waits comes first, and you choose what to fetch.
* **Nothing sent twice.** A message is named by its content, so one you already hold is never
  sent again, through any gateway. A message cut off by a lost link resumes from the last byte
  received, through any gateway.
* **A key for each computer.** Each computer signs your sessions with a key of its own that never
  leaves it, and your post office can revoke one device without touching the others.
* **Forms by their values.** Eighteen forms, FEMA's ICS forms among them, go as the values you
  typed, in less air time than their text. Each shows as the form at the other station, and FEMA's
  print as FEMA's paper forms. A form with a position puts its report on a map. A group can add
  forms of its own, and every station can fetch them.
* **Alerts with no session.** A one-line alert reaches one station or a whole circle as a short
  broadcast, on a path too weak for a session, and can sound an alarm there until someone answers.
  A position report can go to a circle the same way, again every 10 to 60 minutes as you move.

## How it works

![Your station, a gateway, your post office and anyone with email, joined left to right by radio, the Internet and ordinary email](docs/manual/fig/overview.svg)

Four parts, each run by whoever wants to run one:

* **Your station.** The RadioPost program and a modem on your computer, wired to your radio.
  You write and read mail here.
* **A gateway.** Another amateur's station, left on and connected to the Internet. You call it by
  radio, and it passes your session on. Any gateway takes your call, whoever runs it.
* **Your post office.** A server that keeps your mailbox and trades email with the rest of the
  world. Clubs and groups run post offices on their own domains. The project runs
  `radiopost.org`.
* **Everyone else.** Your mail leaves your post office as ordinary email, and their answers come
  back the same way.

There is no central server. Many post offices and gateways, run by different people, work as one
network because they follow the same published protocols, as email providers do. Two RadioPost
stations can also send mail to each other directly, with no gateway and no Internet.

## What you can do

**Read and answer as you would any email.** Reply, reply all, forward, attachments. Change a
message in the outbox until it goes. Print a message or make a PDF of it, and save the files it
carries. A large attachment waits at your post office until you ask for it on a call.

<p align="center"><img src="docs/images/readme-reader.png" width="620" alt="A message open in RadioPost, with Reply, Reply all, Forward and Print, a file it carries with Save, and an attachment held at the post office with a button to ask for it on the next call"></p>

**Send a form in less air time.** Choose a form under **Form** and fill in its fields. RadioPost
holds eighteen: FEMA's ICS 202, 204, 205, 205A, 206, 208, 210, 211, 213, 213RR and 214, and its own
Check-in, Check-out, Communications Log, Damage Report, Position Report, Situation Report and Storm
Report. Only what you type goes on the air, so a short ICS-213 takes about a fifth less time than
the same text typed out. The station that receives it shows the whole form, and prints FEMA's as
FEMA's paper forms. Someone reading by email gets it as text with its labels, and a map link for
each position. A group can write forms of its own: import one, and RadioPost hands it to your post
office, where any station can fetch it with **Get the form**.
[Writing a message](docs/manual/manual.md#7-writing-a-message) says more.

<p align="center"><img src="docs/images/readme-form.png" width="620" alt="The New message form with ICS-213 General Message chosen: To, Subject, and the form's fields filled in for a shelter asking a county EOC for cots and water"></p>

**See the reports on a map.** A damage report, a check-in, a storm report and other forms carry a
position: your GPS's fix, a place you saved, degrees or a grid square, sent exactly as shown.
The **Reports map** shows the ones you received and sent, coloured by one of the form's choices,
such as the damage. Open each report's message or its place on OpenStreetMap, and save them as CSV
for a spreadsheet or GeoJSON for QGIS, ArcGIS or CalTopo.
[Reports map](docs/manual/manual.md#91-reports-map) says how.

<p align="center"><img src="docs/images/readme-reports.png" width="700" alt="The Reports map: damage reports round Atlanta with its Maidenhead subsquares, coloured from None in green to Destroyed in red, one picked, with Open the message, OpenStreetMap, and Save as CSV and Save as GeoJSON above"></p>

**Find a gateway near you.** The list comes from your post office and the ones it knows, sorted
by distance from where you are (a place you saved, or your GPS), with each gateway's channels and
hours. Each channel names its modem, and the list offers the channels your own modem can call. It is kept for when there is no Internet. A map shows the gateways, you, the night side as
it is now and the great circle to the one you pick; it needs no Internet either. Each HF channel
says how likely a link is this hour, or at any hour you pick, and how fast it would go each way:
VOACAP, run on your computer both ways, read through the modem's own measured speeds. A VHF channel
says how the path goes over the terrain. Pick a channel and RadioPost tunes the radio there, and
keys a tuner tone when you ask; the call goes at the channel's bandwidth. A gateway that scans
several channels is reached on any of them: RadioPost keeps calling until it comes round.

<p align="center"><img src="docs/images/readme-gateways.png" width="700" alt="The Gateways page's map: the gateways round Atlanta in their Maidenhead squares, you, and the great circle to N1CALL-10 in Austin, 1309 km at 257 degrees, with a Choose button"></p>

**Mail station to station**, with no gateway and no Internet. Switch on **Listen for P2P** and
RadioPost tunes the radio to the dial you agreed and answers calls to any of your callsigns, at
either bandwidth, session after session, until you switch it off. A line under the switch says
where and how the station answers, to pass on to whoever will call. To call, give the other
station's callsign, the dial and the bandwidth. When that station has a gateway listed under its
callsign, RadioPost predicts the band from the gateway's site, and says when another band would
work better. When you next have the Internet, **Send session reports** tells your post office,
which marks the mail delivered.

**Raise an alert.** Stations that share a keyword make a circle: a family, a net, a team. An
alert to one of them, or to all of them, needs no call. At the other station it can sound an
alarm and bring RadioPost to the front until someone answers: *Received*, *Calling you now*, or a
line of their own. Anyone can read an alert, but only the circle's stations can raise one. A form
with a position, such as a Position Report or a Storm Report, can go to the circle the same way,
once or again every 10 to 60 minutes, from **Alerts and reports**, and lands on each station's
**Reports map**.
[Alerts](docs/manual/manual.md#101-alerts) says how.

<p align="center"><img src="docs/manual/screens/client-alarm.png" width="620" alt="An alert from KK4ODA in the circle Family, Please call me on 146.52 now, with Acknowledge, Call back, three quick replies and a line of your own"></p>

**Keep your contacts and your callsigns.** Import contacts from a phone, Google, Outlook or
Thunderbird, and make groups for a net or a shelter team. Choose how mail from each address
sounds, from silent to an alarm, with quiet hours. Work several callsigns, such as your own and
your club's, each with its own account and mail.

**Run a gateway for others.** RadioPost Gateway answers calls by itself and passes each session to
the caller's post office. It shows who is calling, the copies it holds for when the Internet is
down, and which callers you refuse. It runs on the same Aether station as a Winlink gateway, on
one radio. With Aether it can scan up to four channels, and its registration tells callers how
long to keep calling. It can also answer on another modem, such as Data2G, or on several, one
session at a time: Aether, Mercury and Data2G on one radio, or Aether on HF and packet on VHF. You choose which of your accounts
registers it, and can unregister it to move it to another post office.

![RadioPost Gateway during a session: its modem, post offices, registration, the copies it holds, refused callers, partners, and the session under way with N0CALL](docs/images/readme-gateway.png)

**Run a post office for your club.** Your own domain, your own rules, nobody's permission. The
desk takes applications and checks each callsign against the FCC's licence list. It flags what
looks wrong, such as a club callsign asked for by a stranger, or an address no reply can reach.
It makes every account's mailbox, sets a new password for someone who lost theirs, and watches
the server's health and backups.

<p align="center"><img src="docs/images/readme-desk.png" width="700" alt="The post office desk's Accounts tab: addresses, names, each account's devices with Revoke, and the mail waiting"></p>

## When the Internet is down

RadioPost keeps mail moving when some part of the Internet is gone. Four of the ten cases in
[RadioPost when the Internet is missing](docs/offline/offline-cases.md):

<table>
<tr>
<td width="50%"><img src="docs/offline/fig/case-01-no-internet.svg" alt="Case 1: a user with no Internet calls a gateway by radio; the gateway passes the mail to the post office over the Internet"></td>
<td width="50%"><img src="docs/offline/fig/case-02-gateway-cut.svg" alt="Case 2: a gateway that has lost the Internet hands users the copies of their mail placed ahead, keeps what they send, and reports it when the Internet is back"></td>
</tr>
<tr>
<td><sub><b>The user has no Internet.</b> The ordinary path: write with no Internet, call a
gateway by radio, and the post office sends the mail on as email. On the air since November
2026.</sub></td>
<td><sub><b>The gateway loses its Internet.</b> It still hands users the copies of their mail
placed with it ahead of time, keeps what they send until the Internet is back, and delivers mail
between its own users at once. Automated tests only.</sub></td>
</tr>
<tr>
<td><img src="docs/offline/fig/case-08-off-grid-station.svg" alt="Case 8: a post office and a gateway on one computer with no Internet, users joining by radio or on the station's Wi-Fi"></td>
<td><img src="docs/offline/fig/case-10-post-office-link.svg" alt="Case 10: two post offices with no Internet exchange mail by radio through their gateways"></td>
</tr>
<tr>
<td><sub><b>A whole post office on one computer.</b> RadioPost Gateway runs a post office of its
own for a club or a field station with no Internet at all; users join by radio or on its Wi-Fi.
Automated tests only, on Linux.</sub></td>
<td><sub><b>Two post offices linked by radio.</b> When the Internet is gone, mail for the other
post office goes by radio through the gateways, in windows the operators agree. Automated tests
only, from 0.1.0-beta.87.</sub></td>
</tr>
</table>

The other six: gateways that pass mail along by radio (RP-7, a draft), station to station with
no gateway (on the air), a standby server that takes over from the post office (it keeps hourly
copies on real servers; a take-over has not been drilled), recent mail read at another post
office, the Internet that comes and goes, and joining a post office by radio. Each case has its
schematic, what the user, the gateway and the post office do, how far it has been tested, and its
limits. The manual's
[When the Internet is down](docs/manual/manual.md#14-when-the-internet-is-down) has the steps.

## Coming: an offline library beside your mail

[Arcana](https://github.com/KK4ODA/arcana), by the same author, is a library that works with no
Internet: encyclopedias, medical references, repair guides, amateur radio rules and maps, kept on
a drive or a Raspberry Pi and read from any device on your network. It already lets other
programs in, through its
[integration API](https://github.com/KK4ODA/arcana/blob/main/docs/integration-api.md). RadioPost
will use it:

* **Answer with a source.** When a question comes in by radio and nobody can look it up online,
  search your Arcana library from the message you are writing and put in a short excerpt. It comes
  with a line naming its source, edition and licence, and its warnings: a medical page does not
  go out without them.
* **Where you are.** Your position and grid square from the GPS Arcana reads, and the nearest
  place from its maps, for the gateway list and your messages.

Neither needs the other. You let RadioPost in once, by approving its request in Arcana's
**Settings → Integrations**, and Arcana itself never transmits.

## On the air

RadioPost's first modem is **[Aether HF](https://github.com/KK4ODA/aether-hf)**, an open-source
HF data modem by the same author. On 2026-11-12 a mobile station sent the same 22 kB of RadioPost
mail to the KK4ODA-1 gateway twice on 3.590 MHz, at +4 to +5 dB SNR: Aether carried it in about
three minutes at 2300 Hz, and in under eight at 500 Hz. This is what the gateway heard:

![The gateway's receive audio as a waterfall: three exchanges at 500 Hz and three at 2300 Hz, each the mobile's header and six data frames, then the gateway's short answer](https://raw.githubusercontent.com/KK4ODA/aether-hf/master/docs/images/air-80m-waterfall.png)

<p align="center"><sub>Drawn from the gateway's own recording. The whole account, with the
delivery curves and the constellations, is in
<a href="https://github.com/KK4ODA/aether-hf#on-the-air">Aether's README</a>.</sub></p>

On 2026-11-17 and 18 the same two stations worked 40 m at 2300 Hz, the gateway scanning 7.101
and 3.590 MHz: a 52 kB attachment crossed at about 920 bit/s, and P2P mail crossed between two
RadioPost clients under heavy QRM, an ICS-213 among it. On 2026-11-21 the gateway scanned three
bands, 3.590, 7.101 and 14.107 MHz, and the mobile's mail checks on 80 m and 40 m each found it.
On 2026-11-23 a portable station at 10 W, about 95 km away, checked its mail through the gateway
and worked the home station P2P, on 40 m.

On 2026-11-27 the gateway answered on Aether and Mercury at once, on one radio
([More than one modem](docs/manual/manual.md#more-than-one-modem)). The mobile called it on 7.101
MHz at 2300 Hz, first with Aether and then with Mercury, and both carried its mail: Mercury's second
session sent a message in 85 s, in its most robust mode throughout. In the Aether sessions minutes
before, on the same path, the gateway heard the mobile at -2.7 to +3.9 dB SNR and the mobile heard
the gateway at +7.0 to +8.5 dB. Mercury's logs give no SNR.

RadioPost has crossed FM too, over Aether FM, in beta from Aether 0.3.0-beta.1 (2026-12-16). From
2026-12-14 a RadioPost gateway at Stone Mountain (WD5EMA-12, a Yaesu FTM-6000 at 50 W) carried mail
to and from the home client (KK4ODA, an Icom IC-9700 at 5 W) on 145.530 MHz simplex, about 7 miles.
On 2026-12-15 the author ran Aether FM and VARA FM in turn on that path, through the same radios
and antennas, both sending from the mountain to home. Tuning VARA's drive by hand at both ends
doubled its rate; Aether FM, which sets its own level, was still 1.4 to 1.8 times faster:

| | Aether FM | VARA FM 4.4.0 and 4.4.3 (registered, WIDE at both ends) |
| --- | --- | --- |
| The same 50 kB binary file, over the transfer | 2.95 to 3.77 kbit/s in 5 runs, from the stations' recordings | 0.95 to 1.05 kbit/s in 5 before tuning by hand; 2.08 kbit/s in 1 after, from Winlink Express's log |
| Mid-transfer reading | 4.15 to 4.62 kbit/s (Aether's panel, last 30 s) | 1188 bps in VARA's window before tuning, 2390 bps after |
| Sessions ended inside a message | none | three, resumed by Winlink |
| Drive | set by the far station's measurement, no tuning by hand | repeated Auto Tune runs in both directions, one at the mountain over Remote Desktop |

![Left, the mountain's Aether FM panel during a 50 kB transfer: 16-QAM 5/6, 4.62 kbit/s over the last 30 seconds. Right, the mountain's VARA FM window 12 minutes later: WIDE, 1188 bps](https://raw.githubusercontent.com/KK4ODA/aether-hf/master/docs/images/fm-vara-side-by-side.png)

<p align="center"><sub>Two stations, one path, one day and one direction: an observation, not a benchmark.
VARA FM is read from its own window and from Winlink Express's log at home; its signal was not recorded. The
conditions and limits are in
<a href="https://github.com/KK4ODA/aether-hf/blob/master/docs/research/aether-fm/11-vara-fm-side-by-side.md">Aether's notes</a>.</sub></p>

Aether keys the radio, checks the band rules before every transmission and identifies the
station, in Morse or in its data signal. One Aether station serves RadioPost and Winlink programs
side by side, on one radio.

## Other modems

RadioPost does not depend on Aether. It reaches a modem through an adapter
([RP-4](spec/rp-0004-modem-interface.md)), which RadioPost and RadioPost Gateway run inside
themselves: the **Modem** box names the modem's own port with its name in front, such as
`mercury://127.0.0.1:8300`, and the adapter is updated with the program. Each adapter is also a
program in RadioPost's tools:

| Modem | Address | Adapter program | Tried so far |
|---|---|---|---|
| [Aether](https://github.com/KK4ODA/aether-hf), HF | `ws://127.0.0.1:8515/v1` | `radiopost-aether` | On the air since 2026-11-12 |
| [Aether](https://github.com/KK4ODA/aether-hf), FM (beta), a radio added beside the HF one | `ws://127.0.0.1:8525/v1` (8535, … for the next) | `radiopost-aether` | On the air on 145.530 MHz since 2026-12-14 |
| Mercury HF | `mercury://127.0.0.1:8300` | `radiopost-mercury` | On the air since 2026-11-27; on the bench, against two real Mercury modems |
| VARA HF and VARA FM | `vara-hf://`, `vara-fm://` | `radiopost-vara` | Against a stand-in written from VARA's published commands |
| Data2G 1.0 and later | `data2g://127.0.0.1:8300` | `radiopost-vara --data2g` | On the bench, against two real Data2G 1.0.0-beta1 modems |
| ARDOP (ardopcf) | `ardop://127.0.0.1:8515` | `radiopost-ardop` | Against a stand-in written from ardopcf's documents and source |
| AX.25 packet, on a TNC's AGWPE port (Dire Wolf and others) | `ax25://127.0.0.1:8000` | `radiopost-packet` | Against a stand-in written from the AGWPE interface |

Start the adapter and put its address, such as `127.0.0.1:8600`, in RadioPost's **Modem** box. A
gateway adds its modems under **More modems**
([More than one modem](docs/manual/manual.md#more-than-one-modem)). The adapters are in the tools
archive on the [releases page](https://github.com/KK4ODA/RadioPost/releases). Alerts, scanning
and the tuner tone need Aether. Aether and Mercury have carried RadioPost on the air so far, so a
report from a station on any of the others is welcome. A sixth adapter, `radiopost-tcp`,
joins two stations over the Internet, to try RadioPost before going on the air.

## Get started

### Send and receive mail

1. **What you need:** an amateur licence; an HF radio that sends and receives upper sideband
   data; an audio interface such as a SignaLink, a DigiRig or the radio's own USB audio; and a
   computer with Windows, macOS (Apple Silicon) or Linux.
2. **Set up Aether** with your radio, from
   [its manual](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#part-1-getting-started),
   or another modem with its adapter ([Other modems](#other-modems)). RadioPost's **Getting
   started**, the first time it opens, finds Aether and checks its settings.
3. **Install RadioPost** from the [releases page](https://github.com/KK4ODA/RadioPost/releases):
   the `-setup.exe` for Windows, the `.dmg` for macOS, the `.deb` or `.AppImage` for Linux.
4. **Get an address.** Ask your club whether it runs a post office. If not, use the project's
   own, `radiopost.org`: [Getting an account](docs/manual/manual.md#5-getting-an-account) says
   how. You need the Internet once, for this and the list of gateways. After that, mail goes by
   radio.
5. **Write, choose a gateway, and call.**

The [user's manual](docs/manual/manual.md) takes you through each step with pictures, and each
release carries it as a PDF. To run a post office, start with
[the server guide](docs/user/post-office.md).

### Run a gateway

1. **A station** with Aether keying the radio itself, or another modem with its adapter. An FM
   radio added in Aether goes in **More modems**
   ([An Aether FM radio beside the HF one](docs/manual/manual.md#an-aether-fm-radio-beside-the-hf-one)).
2. **RadioPost on the same computer**, enrolled as you, as above. It registers the gateway in
   your name, and need not stay open afterwards.
3. **RadioPost Gateway**, from the same releases page. In its **Setup**, give the gateway's
   callsign (yours with an SSID, such as `KK4ODA-1`) and its modem, then the account it
   registers with, the channels callers will find it on, and **Register with …**.
4. **Start.** It answers calls by itself and passes each session to the caller's post office.
   On a computer with no screen, `radiopost-gateway panel` runs it and serves its window to a
   browser.

The manual's [Part 3](docs/manual/manual.md#part-3-radiopost-gateway) has every step.

### The client and the gateway on one computer

One Aether serves both. The gateway answers its callsign, such as `KK4ODA-1`, and the client
yours, such as `KK4ODA`, while it listens for P2P. A call from the client tunes the radio, which
ends a gateway's scan. A gateway with other modems on the same radio keeps them quiet only during
its own sessions, so stop it before calling from the client.
[The gateway on its own, and beside the client](docs/manual/manual.md#the-gateway-on-its-own-and-beside-the-client)
says more.

### A gateway on Data2G

[Data2G](https://github.com/arodland/Data2G) 1.0 or later can be a gateway's only modem, with no
Aether:

1. Set Data2G up with the radio, keying it by CAT, then run `data2g-host`.
2. In RadioPost Gateway's **Setup**, put `data2g://127.0.0.1:8300` in **Modem**, Data2G's command
   port, and tick **The modem does not check the band rules: I do**. The gateway runs Data2G's
   adapter itself. List the dial the radio stays on, with **Modem** set to
   **Data2G**, register, and **Start**.

Keep the radio on a dial where an unattended station may send Data2G's signal. Callers need
Data2G 1.0 or later too: 0.x does not hear 1.x. In December 2026, 1.0 is a pre-release,
v1.0.0-beta1, listed below v0.6.1 on Data2G's releases page. `data2g://` needs RadioPost Gateway
0.1.0-beta.52 or later.
[A gateway on another modem](docs/manual/manual.md#a-gateway-on-another-modem) has the steps.

### A gateway on several modems

A gateway answers on any number of modems, one session at a time. While one carries a session,
it keeps the others from answering.

| The gateway answers on | Radios | In the manual |
|---|---|---|
| Aether | One | [Setting up the gateway](docs/manual/manual.md#18-setting-up-the-gateway) |
| Data2G, or Mercury | One | [A gateway on another modem](docs/manual/manual.md#a-gateway-on-another-modem) |
| Aether and Mercury | One | [Aether and Mercury on one radio](docs/manual/manual.md#aether-and-mercury-on-one-radio) |
| Aether and Data2G | One | [Data2G as well](docs/manual/manual.md#data2g-as-well) |
| Aether, Mercury and Data2G | One | [Aether, Mercury and Data2G on one radio](docs/manual/manual.md#aether-mercury-and-data2g-on-one-radio) |
| Aether on HF and packet on VHF | Two | [A modem on a second radio](docs/manual/manual.md#a-modem-on-a-second-radio) |

Modems on one radio share its sound card and key it through rigctld, Hamlib's radio server, since
only one program can hold the radio's CAT port. Only Aether checks the band rules and scans: with
another modem, you keep its transmissions within the rules. Mercury and Data2G answer on whichever
dial Aether's scan is on, and the gateway holds the scan on that dial while one of their calls
arrives or is carried
([Scanning with more than one modem](docs/manual/manual.md#scanning-with-more-than-one-modem)).

## What it is for

**RadioPost is not meant to replace Winlink.** Winlink works: it has hundreds of gateways, carries
email both ways, and is used in emergencies. RadioPost does not speak Winlink's protocol and does
not ask anyone to leave it. A station can run both, on one radio.

It is also a second radio email network beside the one in use. Its gateways and post offices
depend on no central server, so if that network's central servers fail, stations set up for
RadioPost can still exchange mail.

RadioPost is a place for amateurs to **experiment and build**. Its protocols are published, with
test vectors and a conformance tester, so that anyone can write a program that works with everyone
else's:

* Write a client, a gateway or a post office of your own, or change ours. The code is open.
* Put a new modem under it with an adapter. Nothing above the modem interface changes.
* Build an application on top of it: telemetry, a bulletin service, a bridge to something else, or
  a new form ([`forms/`](forms/README.md) says how). A message is addressed and delivered the same
  way whatever it carries.
* Run a post office for your club, on your own domain, with your own rules. Nobody's permission is
  needed.

The common protocol is the point. The programs here are one implementation of it, with no special
standing.

## Build your own

The protocols are the contract, not the programs. The RadioPost client, gateway and post office
service are one implementation each; you may use them, or write your own client, gateway, post
office or modem adapter from the specifications, and it will work with everyone else's.

| You are building | Start with |
|---|---|
| A client | RP-1, RP-2, RP-3; RP-4 to drive a modem; RP-8 for alerts and reports |
| A gateway | RP-1, RP-2, RP-3, RP-5; RP-4 to drive modems; RP-7 to forward when cut off |
| A post office | RP-1, RP-2, RP-5, RP-6 |
| An adapter for a modem | RP-4 |
| A map or list of gateways | [radiopost.org's directory feed](https://radiopost.org/gateways/feed/); RP-5 §4.4 and §4.6 for each post office's own signed lists |

RP-0 holds the conventions they all share. [The index](spec/README.md) says which parts of each
apply. The [test vectors](vectors/README.md) give the exact bytes and verdicts: keys, credentials,
messages and forms, every PDU, whole sessions byte for byte, the modem interface's conversations, the post
office's exchanges, email in and out, and forwarding. Check an implementation against them before
it goes on the air. [The public test service](docs/user/test-service.md) checks a program of yours
against RadioPost's over the Internet.

## Status

**RP-0 to RP-6 are Stable** (1.0.0 on 2026-11-15): radiopost.org's pilot runs them, and a change
an existing implementation cannot ignore now comes only with a new protocol version (RP-0 §8.3).
Since then they have changed only in minor and patch versions, each announced in the release
notes:

* forms by their values (RP-2 and RP-6 1.1.0), then forms for most jobs: positions, dates with
  times, several choices, tables and the eighteen published templates (RP-2 1.4.0 and 1.4.1), map
  links in emailed forms (RP-6 1.3.0), and a group's own templates fetched by fingerprint (RP-2
  1.5.0, RP-5 1.8.0);
* gateways that scan, the tuner tone, and where a station listens for P2P and in which bandwidths
  (RP-4 1.1.0, 1.2.0 and 1.6.0, RP-5 1.1.0);
* alerts, the dial they go on, and reports by broadcast (RP-0 1.1.0 and 1.6.0, RP-4 1.3.0, 1.5.0
  and 1.6.1);
* withdrawing a gateway's registration (RP-5 1.2.0);
* the answers to 35 questions from RadioPostKit, a second implementation, each keeping what
  conforming programs already send (RP-0 1.2.0, RP-1 1.1.0, RP-2 1.2.0, RP-3 1.1.0, RP-4 1.3.1,
  RP-5 1.3.0);
* for choosing a gateway: when it listens and was last seen, where its antennas are and how it
  transmits, and whether it is on the air now (RP-0 1.3.0 and 1.4.0, RP-5 1.4.0 to 1.6.0), and
  whether the station called was heard during a call that failed (RP-4 1.4.0);
* addresses written in lowercase, compared without regard to case (RP-0 1.5.0, RP-1 1.2.0,
  RP-2 1.3.0, RP-5 1.7.0, RP-6 1.2.0);
* mail a user sends from a mail program to another user of the same post office refused when it
  is encrypted or carries a program, as at the door, since it goes on the air (RP-6 1.4.0).

RP-4 also describes the VARA, Data2G, ARDOP and packet adapters. RP-7, forwarding between gateways, and
RP-8, alerts and reports, are drafts. All nine are written, with test vectors for RP-1 to RP-8.

The programs follow the [order of work](docs/design/00-detailed-design.md#9-order-of-work), in
Rust, each checked against the test vectors:

* **The core library and the modem interface** ([`core/`](core/README.md)): RadioPost's objects,
  RP-3's sessions, and RP-4 carrying them between two stations.
* **Six adapters** (`adapters/`): one for [Aether HF](https://github.com/KK4ODA/aether-hf), an
  open-source HF modem, one for the Mercury HF modem, one for VARA HF and VARA FM through their
  published commands and for Data2G, which speaks them with extensions, one for ARDOP (ardopcf), one for AX.25 packet through a TNC's AGWPE port
  (Dire Wolf), and one for TCP.
* **The client** ([`app/client`](app/client/README.md)): mail and forms to another station or
  through a gateway, reports on a map, and alerts and reports to a circle, on the command line,
  from its panel in a browser, or as a desktop application.
* **The gateway**: it answers users' calls, on one modem or several, scanning its channels with
  Aether, and carries their sessions to
  their post offices, as a desktop application of its own, RadioPost Gateway
  ([`app/gateway`](app/gateway/README.md), [the operator's guide](docs/user/gateway.md)). When the Internet is down it serves the copies of
  users' mail placed ahead with it, queues what they send, and reports it all when the Internet is
  back; the client follows what was queued until a post office confirms it. Cut off, it hands
  mail between its own users at once, and its queue by radio to a partner gateway that reaches the
  Internet, calling it inside the partner's windows.
* **The post office service**, beside a mail server, with ordinary email both ways
  ([running a post office](docs/user/post-office.md)). The project's own post office,
  `radiopost.org`, is live. Its mail out waits and retries while the Internet is down; a standby
  server at another hosting company keeps an hourly copy and can take over; a second post office
  can hold users' recent mail, sealed to their devices; and two post offices with no Internet can
  pass mail by radio. Only the standby's copies run on real servers so far; the rest pass
  automated tests ([the offline cases](docs/offline/offline-cases.md)).
* **A station with no Internet**: RadioPost Gateway runs a post office of its own on one
  computer, for a club or a field station, with users joining by radio or on its Wi-Fi.
* **Country rules** from Aether's rules files, so a gateway applies the third-party and
  forwarding rules of its country, and safe mode where no file exists yet.
* **The conformance tester** ([its outline](docs/design/01-conformance.md)), which checks a client,
  a gateway, a post office or an adapter, whoever wrote it.

The programs say when a newer release is out and update themselves. On-air tests can begin:
[between two stations](docs/user/on-air-tests.md), and
[email through a gateway](docs/user/on-air-gateway.md), and
[forwarding between two gateways](docs/user/on-air-forwarding.md) (later).

## Documents

| | |
|---|---|
| [The user's manual](docs/manual/manual.md) | How to send and receive email by radio with RadioPost, how to run a RadioPost gateway, and how to run a post office from its desk: step by step, illustrated, printable. |
| [The server guide](docs/user/post-office.md) | Setting up and looking after a post office on a server of your own. |
| [The concept](docs/concept/00-concept.md) | What RadioPost is and how it works, in plain language, with schematics. |
| [The detailed design](docs/design/00-detailed-design.md) | The programs, the connections between them, and the decisions behind them. |
| [The specifications](spec/README.md) | The protocols: what every client, gateway, post office and modem adapter implements. |
| [The test vectors](vectors/README.md) | Exact inputs and outputs for the protocols, to check an implementation against. |
| [The directory feed](https://radiopost.org/gateways/feed/) | Every gateway the post offices list, with its channels, their modems and whether it is on the air, as one JSON file for maps and directories. |
| [The conformance tester's outline](docs/design/01-conformance.md) | What the tester will check of each role, and what each phase adds to it. |

## In this repository

| | |
|---|---|
| [`spec/`](spec/README.md) | The specifications. Where a program and a specification disagree, the specification wins. |
| [`docs/`](docs/) | The user's manual, the concept, the detailed design and the user guides, with their figures, and this page's pictures (`docs/images/`, from `tools/manual/screens.mjs`). |
| [`vectors/`](vectors/README.md) | The test vectors, generated by `tools/vectors/make.py`, never edited by hand. |
| [`core/`](core/README.md) | The Rust workspace: the core library, the modem interface, the gateway, the post office service, the conformance tester. |
| `adapters/` | The modem adapters: Aether HF, Mercury, VARA and Data2G, ARDOP, AX.25 packet and TCP. |
| [`forms/`](forms/README.md) | The eighteen published form templates, ICS-213 first, and the layouts that print FEMA's as FEMA's paper forms. A changed template is a new template. |
| [`app/`](app/client/README.md) | The client (the `radiopost` program, its panel and the desktop application) and RadioPost Gateway ([`app/gateway`](app/gateway/README.md)). |
| [`tools/`](tools/) | The vectors' reference, the figures' generators and the documents' checker (Python, standard library only). |

## Taking part

Questions, ideas and corrections are welcome as issues. Changes to the specifications go through
pull requests, as [`CONTRIBUTING.md`](CONTRIBUTING.md) describes.

## Licence

| What | Licence |
|---|---|
| The specifications (`spec/`), the documents (`docs/`) and their figures | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) (`LICENSE-CC-BY-4.0`) |
| Code (`core/`, `adapters/`, `app/`, `tools/`) | MIT (`LICENSE-MIT`) or Apache 2.0 (`LICENSE-APACHE`), at your option |

Anyone may implement the protocols, in open or closed software, without asking; please credit the
RadioPost project.
