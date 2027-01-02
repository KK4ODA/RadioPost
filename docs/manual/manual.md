# RadioPost user's manual

**The RadioPost client and RadioPost Gateway: email by amateur radio.**

| | |
|---|---|
| **Status** | Current |
| **Version** | 1.157.0 |
| **Updated** | 2027-01-02 |
| **Describes** | RadioPost 0.1.0-beta.97 |
| **Licence** | CC BY 4.0 |

This manual shows you how to send and receive email by radio with RadioPost, how to run a
RadioPost gateway for others, and how a post office's operators look after it from the post office
desk. It is written for licensed amateurs. You do not need to know how RadioPost works inside.

The modem RadioPost uses, Aether HF, has
[its own manual](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md). This
manual points to it wherever Aether is the place to set something.

## Contents

<!-- toc -->

**[Part 1. Getting started](#part-1-getting-started)**

- [1. About this manual](#1-about-this-manual)
- [2. What RadioPost is](#2-what-radiopost-is)
- [3. What you need](#3-what-you-need)
- [4. Installing RadioPost](#4-installing-radiopost)
- [5. Getting an account](#5-getting-an-account)

**[Part 2. The RadioPost client](#part-2-the-radiopost-client)**

- [6. The RadioPost window](#6-the-radiopost-window)
- [7. Writing a message](#7-writing-a-message)
- [8. Calling a gateway](#8-calling-a-gateway)
- [9. Reading your mail](#9-reading-your-mail)
- [10. Station to station](#10-station-to-station)
- [11. Working several callsigns](#11-working-several-callsigns)
- [12. Setup, box by box](#12-setup-box-by-box)
- [13. Addresses and the Trash](#13-addresses-and-the-trash)
- [14. When the Internet is down](#14-when-the-internet-is-down)
- [15. If you run a post office](#15-if-you-run-a-post-office)

**[Part 3. RadioPost Gateway](#part-3-radiopost-gateway)**

- [16. What a gateway does](#16-what-a-gateway-does)
- [17. Before you set up a gateway](#17-before-you-set-up-a-gateway)
- [18. Setting up the gateway](#18-setting-up-the-gateway)
- [19. Running the gateway](#19-running-the-gateway)
- [20. Refusing a caller](#20-refusing-a-caller)
- [21. When the Internet is down at the gateway](#21-when-the-internet-is-down-at-the-gateway)
- [22. Partners: forwarding by radio](#22-partners-forwarding-by-radio)
- [23. A gateway with no screen](#23-a-gateway-with-no-screen)
- [24. What the gateway keeps](#24-what-the-gateway-keeps)

**[Part 4. The post office desk](#part-4-the-post-office-desk)**

- [25. The desk at a glance](#25-the-desk-at-a-glance)
- [26. Applications](#26-applications)
- [27. Accounts and devices](#27-accounts-and-devices)
- [28. Codes](#28-codes)
- [29. Mail out](#29-mail-out)
- [30. Other post offices](#30-other-post-offices)
- [31. Health](#31-health)
- [32. The server: jobs and a terminal](#32-the-server-jobs-and-a-terminal)
- [33. Backups and DKIM keys](#33-backups-and-dkim-keys)
- [34. Settings](#34-settings)

**[Part 5. Help](#part-5-help)**

- [35. RadioPost and Aether HF](#35-radiopost-and-aether-hf)
- [36. The rules](#36-the-rules)
- [37. Troubleshooting](#37-troubleshooting)
- [38. Reporting a problem](#38-reporting-a-problem)
- [39. Glossary](#39-glossary)
- [40. Quick reference](#40-quick-reference)

**[Appendix](#appendix)**

- [Where to read more](#where-to-read-more)
- [Keeping this manual current](#keeping-this-manual-current)
- [Change log](#change-log)

<!-- /toc -->

---

# Part 1. Getting started

## 1. About this manual

### Which version this is

Two numbers at the top of this manual tell you what you are reading:

- **Version** is this manual's own version. It goes up each time the manual changes. The
  [change log](#change-log) at the end says what changed.
- **Describes** is the RadioPost release the manual is written for. It moves with every release.

The copy in the repository follows the programs as they are being built. The manual for exactly
the version you installed comes with it:

- **Installed with RadioPost.** Releases after 0.1.0-beta.41 install this manual as a PDF with
  the client, with RadioPost Gateway and in the tools archive. In either window, open **Setup**,
  then **Manual and licences**, **Open the manual**
  ([Manual and licences](#manual-and-licences)). It needs no Internet, and **Ctrl+F** searches
  it.
- **On the release page.** Releases after 0.1.0-beta.20 carry the same PDF, named
  `RadioPost-Manual-<release>.pdf`, beside the installers.

To see which RadioPost you have, look beside the program's name at the top left of its window:
*RadioPost 0.1.0-beta.29*, or *RadioPost Gateway 0.1.0-beta.29*. The **Updates** box in
**Setup** says it too.

### Printing the manual

- **Print the PDF** installed with RadioPost (**Setup**, **Open the manual**), or download it
  from the release page (see [Installing RadioPost](#4-installing-radiopost)). It is Letter
  size, with a cover, the contents and page numbers, and prints on A4 too.
- **Make it yourself** from a copy of the repository:
  `python tools/manual/build.py pdf`. It needs Python 3.12 or later and Google Chrome or
  Chromium. Without Chrome, `python tools/manual/build.py html` writes a web page you can open
  in any browser and print with **Print**, then **Save as PDF**.

### How the manual is written

- **Bold** is something on the screen you click, tick or read: a button, a box, a tab.
- *Italics* is what a program says to you.
- `Code` is something you type exactly.
- Numbered steps are done in order. Bullet points are not.
- A box like this one is a note you should not skip:

> **Note.** RadioPost never encrypts anything. Everything it sends can be read by anyone who
> hears it. That is the law for amateur radio.

The example people and callsigns in this manual are made up: `N0CALL`, `N1CALL` and so on, with
addresses at `example.com`. `KK4ODA-1` is the project's real test gateway, and `radiopost.org`
is the project's real post office.

## 2. What RadioPost is

RadioPost lets you send and receive **ordinary email by radio**. Your address looks like any
other: `name@radiopost.org`. Anyone with Gmail, Outlook or any email account can write to you,
and get your answers in their usual mail program. They do not need a radio or a licence.

![Your station, a gateway, your post office and the rest of the email world, joined left to right](fig/overview.svg)

*Figure 1. How RadioPost carries your email.*

Four kinds of thing work together:

- **Your station.** Your computer runs RadioPost (the client) and Aether HF (the modem), wired to
  your radio. You write and read mail here.
- **A gateway.** Another amateur's station, left on and connected to the Internet. You call it
  by radio, and it passes your mail on. Any gateway takes your call, whoever runs it.
- **Your post office.** A server on the Internet that keeps your mailbox and exchanges email with
  the rest of the world. Clubs and groups run post offices. The project runs `radiopost.org`.
- **Everyone else's email.** RadioPost mail leaves your post office as ordinary email.

Mail for you waits at your post office. When you call a gateway, the session sends what is in
your outbox and fetches what waits for you. Two RadioPost stations can also send mail to each
other directly, with no gateway and no Internet ([Station to station](#10-station-to-station)).

RadioPost is built to keep mail moving when the Internet is down. A gateway you chose holds
copies of your mail ahead of time and keeps what you send until it can pass it on. Gateways pass
mail to each other by radio. A second post office can keep your recent mail, a standby server can
take over a post office that fails, and a station with no Internet at all can run its own post
office and link to another by radio. [Section 14](#14-when-the-internet-is-down) shows ten such
cases with pictures, and says which have run on the air and which only in automated tests.

**Words you will meet:**

| Word | Means |
|---|---|
| Account | Your mailbox at a post office, with one address. |
| Credential | A small signed file that proves your address and callsign belong together. Your post office issues it. RadioPost keeps it and renews it. |
| Enroll | Get a credential for this computer, with a one-time code. |
| Session | One radio contact between two stations, from the call to the end. |
| Gateway | A station that passes sessions to post offices over the Internet. |

There is a full [glossary](#39-glossary) at the end.

**What RadioPost is not.** It is not Winlink. RadioPost's gateways and post offices do not use
Winlink's protocol and do not talk to Winlink's. It is not meant to replace Winlink. You can run
both on one radio, and RadioPost for Android can also work Winlink, with a separate Winlink
account, once Winlink adds it to its list of client programs: until then Winlink's servers refuse
it, and the app says so. Its Winlink settings can send Internet checks to Winlink's test server
instead (**Use Winlink's test server (cms-z)**), which takes programs not yet on the list; mail
sent there does not reach the Winlink network. RadioPost is a place for amateurs
to experiment and build: every protocol it uses is published.

## 3. What you need

![The RadioPost client and Aether HF on one computer, a USB audio interface, and the radio](fig/station.svg)

*Figure 2. Your station: what connects to what.*

- **An amateur radio licence.** Your post office checks it before it gives you an account.
- **An HF radio** that can send and receive upper sideband data, with its antenna.
- **An audio interface** between the radio and the computer: a SignaLink, a DigiRig, or the
  radio's own USB audio. It carries the sound both ways and keys the radio.
- **A computer** with Windows, macOS (Apple Silicon) or Linux.
- **Aether 0.2.0-beta.146 or later**, set up and working with your radio. It was called Aether HF
  until 0.3.0, which carries FM as well; Aether's FM air needs 0.3.0-beta.1 or later. Its
  [own manual](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#part-1-getting-started)
  says how. RadioPost's **Getting started** finds Aether on this computer, offers its download
  page when it is not there, and checks its settings for you ([5](#5-getting-an-account)). Aether keys the radio, checks the band rules and sends your Morse identifier at the
  end of each session. RadioPost can also call with Mercury or Data2G, through their adapters,
  which it runs itself ([8.4](#84-calling-with-mercury), [8.5](#85-calling-with-data2g)).
- **RadioPost**, the client ([next chapter](#4-installing-radiopost)).
- **The Internet, once**, to get your account and the list of gateways. After that, mail goes by
  radio.

> **Note.** Aether must key the radio **itself**. In Aether's Setup, step 2, choose CAT, serial,
> rigctld, FLRig, CM108 or VOX, not *External program*. Set to *External program*, Aether transmits only for the program
> that keys it, and RadioPost's calls never reach the air.

Aether listens on these ports. RadioPost uses the first two:

| Port | What it is | Who uses it |
|---|---|---|
| 8515 | Aether's control port | RadioPost, RadioPost Gateway, Aether's own window |
| 8600 | Aether's RPMI port, from Aether 0.3.0-beta.6, on its own computer only | RadioPost and RadioPost Gateway, which find it by themselves |
| 8300 (and 8301) | Aether's external programs port | Winlink Express, VarAC, RMS Trimode |

Leave them as they are. Never set the external programs port to 8515: Aether then stops at start.
You still give RadioPost the control port's address, `ws://127.0.0.1:8515/v1`. When the Aether
there has an RPMI port, RadioPost asks Aether where it is and talks to the modem there, in
RadioPost's own language, with nothing between them; the log says *Aether at
ws://127.0.0.1:8515/v1 speaks RPMI itself, on 127.0.0.1:8600: reached there*. An older Aether,
or one on another computer, RadioPost reaches through the control port as before. An Aether
radio added in Aether (control port 8525, 8535, …) has its RPMI port 85 above it (8610, 8620, …).
Leave Aether's **External programs** box unchecked for RadioPost, as it says beside the box.

## 4. Installing RadioPost

1. Open the project's [releases page](https://github.com/KK4ODA/RadioPost/releases). The newest
   release is at the top.
2. Under **Assets**, download the installer named **RadioPost** for your computer:
   - Windows: the file ending in `-setup.exe`.
   - macOS: the file ending in `.dmg`.
   - Linux: the `.deb` file (Debian, Ubuntu) or the `.AppImage` file (any other).
3. Run it. The installers are not signed yet, so your computer asks once:
   - Windows: SmartScreen says it protected your PC. Click **More info**, then **Run anyway**.
   - macOS: drag **RadioPost** to **Applications** and open it there. macOS says Apple could not
     verify it. Close that message, open **System Settings**, **Privacy & Security**, and click
     **Open Anyway** on RadioPost's line under **Security**. Click **Open Anyway** again when
     macOS asks, and give your Mac's password.
4. Open **RadioPost**. The first time, it opens on **Getting started**, which takes you through
   your account, the modem and where you are ([Getting an account](#5-getting-an-account)).

On macOS, RadioPost 0.1.0-beta.51 and earlier say instead that the app is damaged and should be
moved to the Trash, and **Privacy & Security** offers no **Open Anyway**. Those apps carried no
signature at all. The app is not damaged. Drag it to **Applications**, then in Terminal
(Applications, Utilities) type:

```
xattr -dr com.apple.quarantine /Applications/RadioPost.app
```

RadioPost then opens as any other app, and its updates install without asking again. For RadioPost
Gateway, the app is `"/Applications/RadioPost Gateway.app"`, with the quotes.

The same page has **RadioPost Gateway**, the program for running a gateway
([Part 3](#part-3-radiopost-gateway)), a tools archive with the command-line programs, and (after
0.1.0-beta.20) this manual as a PDF.

On Windows, the tools archive of RadioPost 0.1.0-beta.40, `radiopost-tools-windows-x64.zip`, is a
tar archive under a zip's name, and Explorer says it is empty. Windows' own `tar` opens it. In
PowerShell:

```
mkdir C:\RadioPost-tools
```

```
C:\Windows\System32\tar.exe -xf "$HOME\Downloads\radiopost-tools-windows-x64.zip" -C C:\RadioPost-tools
```

The programs are then in `C:\RadioPost-tools\radiopost-tools-windows-x64`. The next release's
archive is a real zip.

**Updates.** When a newer release is out, a line at the top of RadioPost's window says so. Click
**Update and restart**. RadioPost downloads it, checks that the project signed it, installs it
and opens again. On Linux with a `.deb`, it asks for your password, as installing a package does.
RadioPost asks for a newer release when it opens and every six hours. To ask now, as when a
release has just come out, click **Check for updates** in **Setup**, **Updates**.

The tools archive's programs do not update with the window. In the tools folder, this replaces
every RadioPost program in it with the newest release's, once it checks that the project signed
them:

```
.\radiopost.exe update
```

Stop the adapters running from the folder first, and start them again after.

**Where RadioPost keeps your things.** In the folder `.radiopost` in your home folder. On
Windows that is `C:\Users\<you>\.radiopost`. It holds your key, your credential, your mail,
the log `radiopost.log`, and the token of an Aether on another computer, `aether-tokens.json`.
Back it up as you would any mail.

Your favourites, blocks and gateways of your own are in `selection/gateways.json`. RadioPost
also keeps a record of every call you place, in its folder `selection/attempts`: the station
called, the channel, where you were, how much mail was waiting, and how the call ended and why
(answered, no answer, the channel busy, refused, the link lost). RadioPost learns from them how
each gateway works from your station ([8.1](#81-choose-a-gateway), *What your calls teach*); what it
learned is kept in `selection/learned.json`, worked out again whenever the records change, and what
you told it to forget in `selection/forgotten.json`. They stay on this computer, and hold no
addresses or subjects of your mail.

> **Note.** Each computer needs its own enrollment. Do not copy the `.radiopost` folder to a
> second computer: two computers would then share one key.

### 4.1 Running from a USB stick

RadioPost can run from a USB stick on a Windows computer where it is not installed, without
administrator rights, and leave nothing on that computer. A file named `portable` beside the
program turns this on: RadioPost then keeps everything in a folder named `data` beside itself.

1. On a Windows computer where RadioPost is installed, copy the folder `%LOCALAPPDATA%\RadioPost`
   (paste that name into Explorer's address bar) to the stick.
2. In the copy on the stick, make an empty file named `portable`, with no extension. In Notepad,
   save an empty file as `"portable"`, with the quotes, so that Notepad adds no `.txt`.
3. Start the RadioPost program in the copy on the stick: the `.exe` file that is not
   `uninstall.exe`. Windows may ask once, as it does for the installer: click **More info**, then
   **Run anyway**.

The stick is a device of its own. The first time, RadioPost opens on **Getting started** with
nothing in it. Enroll the stick as another of your devices
([5.5](#55-adding-another-of-your-devices)), so that it has its own key and credential. Do not copy
your `.radiopost` folder onto the stick: the stick and the computer would then share one key.

In `data` on the stick, RadioPost keeps:

- `home`: what `.radiopost` holds on an installed copy (your key, your credential, your mail, the
  log `radiopost.log` and `aether-tokens.json`);
- `Downloads`: the attachments you save;
- `RadioPost backups`: the post office's backups, for an operator;
- `terrain`: the terrain tiles;
- `voacap`: the working files of the HF predictions;
- `webview`: the window's own browser data.

A copy on a stick does not update itself. **Setup**, **Updates** says so, and **Check for updates**
is greyed. Refresh the stick from the computer it was made on: copy the program folder again over
the old copy, and leave `data` as it is. Windows are not kept where you left them: each opens at
its usual size.

The command-line programs work the same way: `radiopost.exe` beside a `portable` file keeps its
home in `data\home`, and `radiopost.exe update` refuses there. A home given with `--home` or
`RADIOPOST_HOME` still wins.

Aether runs from the same stick in the same way: see Aether's manual,
[Running from a USB stick](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#running-from-a-usb-stick).

### 4.2 A stick of your ham programs: RadioPost Flash

RadioPost Flash copies the ham programs on your Windows computer to a USB stick, set up as you use
them, so that they run on another Windows laptop without administrator rights and leave nothing
on it. It copies RadioPost, Aether, Winlink Express, VARA HF, VARA FM, VarAC, fldigi, flrig,
flmsg, CHIRP and Graywolf. Other ham programs it finds, such as JS8Call, WSJT-X, Dire Wolf and YAAC,
are listed as *not supported yet*. JS8Call stays home because the security software on managed
laptops stopped it from a stick. It copies programs and their settings only: the mailboxes on the
stick start empty, and logs and received messages stay home.

Flash is one file, `RadioPost-Flash-<version>.exe`, on the release page beside the installers.
It installs nothing. Windows may ask once: click **More info**, then **Run anyway**.

To make a stick, on the computer where the programs are set up:

1. Plug in the stick and start `RadioPost-Flash-<version>.exe`. **Programs on this computer**
   lists what it found, with versions and sizes. While it looks, the list says which program it is
   looking for, how far it has got, and what it has found so far; a look takes a minute or more on
   a computer with many programs. Untick a program to leave it off. Aether must be
   0.3.0-beta.9 or later and RadioPost 0.1.0-beta.65 or later: earlier copies cannot run from a
   stick.
2. Under **Stick**, pick the stick. Flash asks for BitLocker on the stick first, so that a lost
   stick gives away no settings or registrations: **Turn on BitLocker…** opens Windows' BitLocker
   settings, where the stick is under *BitLocker To Go*. Windows Home cannot encrypt a stick; there
   Flash offers **Copy without encryption** instead.
3. Click **Copy to the stick**. Flash puts the programs in `Programs`, its own program file at the
   stick's top as `Start here - RadioPost Flash.exe`, and its notes in `Settings\flash.json`. The
   settings that fldigi, flrig, flmsg, CHIRP and Graywolf keep outside their own folders
   go in a `Flash settings` folder inside each program's folder on the stick. VARA's controls,
   which an installer registers in Windows, go beside VARA with a file that tells Windows where
   they are, so VARA needs nothing registered on the laptop.

On the laptop:

1. Plug in the stick (a stick with BitLocker asks for its password), open it in File Explorer and
   start `Start here - RadioPost Flash.exe`. The window shows a tile for each program.
2. The line at the top names the radio interface plugged in, with its COM port and sound card.
   With several plugged in, pick the one on the radio. With none, the programs keep the COM port
   and sound card they used last.
3. **Start** on a tile writes that interface's COM port and sound card into the program's settings,
   and the stick's drive letter into its paths, then starts the program. A program read from a
   USB stick opens more slowly than from the laptop's own drive: its tile says *Starting* for a
   minute, and its window can take that long to appear. A VARA window that would open off the
   laptop's screen (where it sat on a second monitor at home) is put near its top left corner.
   fldigi, flrig, flmsg and Graywolf are told where their settings are on the stick, and CHIRP
   finds them there too.
4. When you are done, click **Eject**. Flash asks each program to close, as you would, and once
   they have closed it closes itself and asks Windows to eject the stick. Pull the stick when
   Windows says it is safe.

The stick is a RadioPost device of its own: enroll it the first time, as in [4.1](#41-running-from-a-usb-stick).
Windows may ask to let VARA on the network: **Cancel** is right, since the programs on the laptop
reach VARA at 127.0.0.1 all the same.

To bring the stick up to date, plug it into the computer that made it and start
`Start here - RadioPost Flash.exe` from the stick: **Refresh this stick from this computer** copies
only what changed at home since the last copy, and says so for each program: new on the stick,
updated from an older version, how many files were copied, and the files taken off because home no
longer has them. A program that Flash no longer copies (JS8Call, on a stick made by
0.1.0-beta.73) is taken off the stick, and the refresh says so. What a program wrote on the stick (its mail, its logs) stays. A stick made before
0.1.0-beta.73 has `RadioPost Flash.exe` at its top; a refresh puts the new name there and takes
the old one off. A stick not refreshed for 90 days says so on the laptop.

flrig keeps one settings folder for each radio, chosen by its `--config-dir` option. Flash reads
the shortcuts on the desktop and in the Start menu: each shortcut to flrig with its own
`--config-dir` becomes a copy of flrig on the stick, named for that folder (*flrig, 9700* for
`flrig.files-9700`), with its own tile. flrig waits at *Initializing* until its radio answers on
the COM port it names.

Graywolf runs in a black console window that lists what it does and every packet it decodes;
closing that window stops it. Its controls are a web page. Once Graywolf answers, Flash opens
`http://127.0.0.1:8080` in the laptop's browser, and its tile has **Open its page** while it runs;
sign in as at home. Graywolf keeps its settings in a database, which Flash cannot rewrite: on the
laptop, set its sound card and serial ports on that page. Do not run Graywolf from the stick
and at home at the same time, since both would send to APRS-IS under your callsign.

A laptop that an employer or an agency manages may refuse a program started from a stick, or stop
it as suspicious. Flash does not get around that: ask whoever manages the laptop to allow the
programs.

## 5. Getting an account

You need an account at a post office before you can send mail. There are three ways to get one,
and all of them end with a credential on this computer. Two go over the Internet, as Figure 3
shows. The third goes by radio, through a station that answers calls
([5.6](#56-by-radio-through-a-station)). A station with no Internet can also be reached on its own
Wi-Fi ([5.7](#57-a-station-near-me)).

![Two lanes: with a code from the operator, or with an application, both ending with a credential](fig/joining.svg)

*Figure 3. Two ways to get an account.*

Ask your club whether it runs a post office. If not, use the project's, `radiopost.org`.

**Getting started.** The first time RadioPost opens, before this computer has a credential, it
shows **Getting started**: four steps from nothing to your first call. Each step can be skipped,
and each is also in **Setup**. **Set up later** closes it, and RadioPost then opens on the Inbox;
the **Getting started** button at the top of **Setup** brings it back.

1. **Your RadioPost address.** Choose **I need an address** (apply, [5.2](#52-by-applying)),
   **I have a code** ([5.1](#51-with-a-code-from-the-operator)), **On another of my devices**
   ([5.5](#55-adding-another-of-your-devices)), **By radio, through a station**
   ([5.6](#56-by-radio-through-a-station)) or **A station near me**
   ([5.7](#57-a-station-near-me)). **Post office** starts as `radiopost.org`. As soon
   as you leave the box, RadioPost reads the post office's signed information and says whether it
   takes applications. Type only the part before the `@`: RadioPost adds the post office's domain.
   While an application waits, the step says so, and you can go on with the others.
2. **Your modem.** Choose **HF radio**, **FM radio** or **Another modem**; until you choose, the
   choice follows the air the Aether in the **Modem** box runs. RadioPost looks for
   Aether on this computer (its control port, 8515, and the ports of the radios added in Aether,
   8525 to 8585) and asks it how it is set up. Each line is marked: a tick is right, `!` works but
   is worth knowing, and a cross stops RadioPost's calls from reaching the air. A cross says where
   in Aether to change it. The lines are Aether's version, the air it runs (HF or FM), its
   callsign, the sound card, how it keys the radio, the **External programs** box and the band
   rules. Change them in Aether's window and click **Check again**; RadioPost also checks again by
   itself every 5 s while the step is open. **Download Aether** opens Aether's download page in your
   browser: install it, set it up with its own Setup, and come back. With **Another modem**, set
   **Modem** in **Setup** to the modem's adapter.
3. **Where you are.** Type your grid square, or a latitude and longitude, and click **Save**: it
   becomes the place *Home* ([Places and GPS](#places-and-gps)). RadioPost uses it to choose the
   gateways near you. A GPS already in use is said here.
4. **Your first call.** **Write a message** opens the composer. **Choose a gateway** opens the
   gateways near you ([8](#8-calling-a-gateway)).

A step done gets a green tick. RadioPost never installs Aether by itself, and never changes
Aether's settings: Aether keys your transmitter, and its settings stay yours.

![Getting started: an application form filled in, and Aether found with two lines to change](screens/client-start.png)

*Figure 4. Getting started, first time.*

![Getting started with the application waiting, Aether ready and a position in use](screens/client-start-ready.png)

*Figure 5. Getting started, with an application waiting and the modem ready.*

### 5.1 With a code from the operator

1. Email the post office's operator from the address your licence record holds. Give your
   callsign and the name you want before the `@`, such as `ana` for `ana@radiopost.org`. For
   `radiopost.org`, write to `postmaster@radiopost.org`.
2. The operator checks your licence and answers with a one-time **code**, such as `7Q4F-AZ9K`.
   It works once, for seven days.
3. Open RadioPost. On **Setup**, under *Enroll with your post office*, choose **I have a code**.
4. Fill in:
   - **Address**: the address you were given, such as `ana@radiopost.org`.
   - **Callsign**: your callsign as licensed, with no SSID (no `-1`).
   - **Code**: the code.
   - **Post office (if not in DNS)**: leave it empty, unless the operator gave you an address
     for it.
5. Click **Enroll**.

![The Setup page's enrollment box, filled in with an address, a callsign and a code](screens/client-enroll.png)

*Figure 6. Enrolling with a code.*

RadioPost makes this computer's key, finds the post office, and keeps the credential. The top of
the window now shows your address and callsign. Setup says *Enrolled as …* and when the
credential runs out.

### 5.2 By applying

Some post offices take applications from the client. You apply, the operators check your licence,
and RadioPost collects your credential once they approve.

1. On **Setup**, under *Enroll with your post office*, choose **Apply for an account**. Two
   more boxes appear.
2. Fill in:
   - **Address**: the address you want, such as `ana@radiopost.org`. RadioPost writes it in
     lowercase.
   - **Callsign**: your callsign as licensed, with no SSID.
   - **Name on your licence**: exactly as it is printed on the licence.
   - **Your email now**: an ordinary email address where the post office can write to you about
     the application.
   - **Post office (if not in DNS)**: leave it empty.
3. Click **Apply**.

![The Setup page with Apply for an account chosen and the form filled in](screens/client-apply.png)

*Figure 7. Applying for an account. The marks show the list of callsigns (1), the choice (2) and
the Apply button (3).*

The form is replaced by *Applied for …*. Leave RadioPost open. It asks the post office every
minute, and takes the credential as soon as the operators approve. To ask at once, click
**Check now**.

A test post office, such as the public test service, approves every application as it arrives.
RadioPost then takes the credential at once and says *Approved: …*, with no wait.

![The Applied for box, with Check now and Forget it](screens/client-applied.png)

*Figure 8. An application waiting for the operators.*

What the operators can decide:

| RadioPost says | What it means | What to do |
|---|---|---|
| *Approved: … Welcome to RadioPost.* | Your account is ready. | Nothing. You can send mail. |
| *The application … was declined.* | The operators said no. Their reason is shown. | Fix what they asked for, and apply again. |
| *A code … is coming by post.* | They want proof of where you live. A card goes to the address on your licence. | When it comes, choose **I have a code** and enroll with it. |
| *The post office no longer knows the application* | Applications are kept 30 days. | Apply again. |

When the operators approve, the post office also sends a welcome email to **Your email now**. It
says that you need no code and have nothing to type: RadioPost takes the account by itself, on the
computer you applied from, within a minute of being open (**Check now** does it at once). The
password in that email is for a mail program only ([section 9.2](#92-in-a-mail-program)). If the
computer you applied from no longer shows the application, ask the operator for a code and
choose **I have a code**.

### 5.3 If the post office refuses

| RadioPost says | What it means | What to do |
|---|---|---|
| *it takes no applications, or not for that domain* | The post office is not taking applications now, or the address is at a domain it does not serve. | Check the part after `@`. Ask the operator for a code instead. |
| *that address is taken, or already asked for* | Someone has that address, or an application for it is waiting. | Choose another address. |
| *a field is not as it should be* | Usually an SSID on the callsign, a character in the address other than letters, digits, `.`, `-` and `_`, or an empty name. | Fix the field, then **Apply** again. |
| *… operates this post office, so nobody may apply with it* | That callsign runs the post office. Nobody becomes an operator by applying. | The operator makes a code for it instead ([New codes](#28-codes)). |
| *cannot reach …* | No Internet, or the post office is down. | Try again later. |

### 5.4 Your credential

Your credential lasts 90 days. In its last month RadioPost renews it by itself: over the Internet
while its window is open, listening for P2P calls or not, or during a call to a gateway. The log at
the bottom says when it did, or why it could not. **Renew credential**, in Setup, renews it at
once.

If your post office's key is ever stolen, its operators replace it and revoke the old one.
RadioPost then renews your credential within the hour, under the new key, with no code to type.
It needs the Internet once for that: until then, a gateway refuses your calls.

If it runs out while you have no Internet and reach no gateway (a storm, an attack on the Internet),
Setup says so in red, and RadioPost still renews it over the Internet at your first chance in the
30 days after, with no code to type. After 30 days ask your operator for a new code and click
**Enroll again with a new code**.

### 5.5 Adding another of your devices

Once one computer is enrolled, it can let your other computers and phones join the same account
with no code from the operator. The enrolled one makes a **grant**: a long text, good for one
device and for 10 minutes. Each device gets its own key and its own credential.

1. On the enrolled computer, in **Setup**, click **Add a device**. The grant appears with the time
   it runs out, as a QR code and as text.
2. On a phone with RadioPost for Android, tap **Join my account**, then **Scan the QR code**,
   and point the camera at the code. The phone joins the account there and then.
3. On another computer, click **Copy** and bring the text to it: paste it into a message to
   yourself, a note shared between your devices, or a file. Never send it by radio: anyone who
   has it before it is used can add a device to your account. Open RadioPost there. On **Setup**,
   under *Enroll with your post office*, choose **Another of my devices**, paste the grant into
   **Grant**, and click **Enroll**.

The new device takes the address, callsign and rights of the one that made the grant. It finds
the post office from the grant itself. Setup says *… added at … by another of its devices*.

| RadioPost says | What it means | What to do |
|---|---|---|
| *that is not a device grant* | Part of the text is missing. | Copy the whole grant again. |
| *refused (403 not-authorized)* | The grant ran out, was used already, or came from a gateway's credential. | Make a new grant. |
| *refused (403 refused-by-policy)* | The post office's operators turned grants off. | Ask the operator for a code ([5.1](#51-with-a-code-from-the-operator)). |
| *refused (… credential-revoked)* | The device that made the grant was revoked. | Make the grant on another enrolled device, or ask for a code. |

On the command line, `radiopost grant` prints a grant and `radiopost enroll --grant TEXT` uses
it.

### 5.6 By radio, through a station

Some stations run a post office with no Internet, for a club, a shelter or a camp. You get an
account there by calling the station: RadioPost sends the application in the call, and the
credential can come back in the same call. The station's operator gives you a card with its
callsign, its channels, perhaps a code, and its post office key's **fingerprint**, sixteen
characters in four groups such as `3F2A 9C41 07BE D5E8`.

1. Open **Getting started** (the button at the top of **Setup**). In step 1 choose **By radio,
   through a station**.
2. Fill in:
   - **Address**: the part before the `@`, and in **Post office** the station's domain, as the
     card gives them.
   - **Callsign**: your callsign as licensed, with no SSID.
   - **Station**: the station's callsign, such as `N0CALL-10`.
   - **Channel, MHz**: one of its channels, or leave it empty if the radio is already there.
   - **Code, if you have one**: the code on the card or the one its operator gave you.
   - **Name on your licence**: needed only without a code.
3. Click **Call and apply**. RadioPost makes this computer's key and calls the station. The call
   takes about as long as an ordinary call to a gateway.

With a code, the station's post office approves at once. Without one, its operator decides
later: RadioPost says *Sent.*, and **Check now** in **Setup** calls the station again to ask.

When the application is approved, RadioPost shows the post office key's fingerprint and asks you
to compare it with the card, or with what the station's operator reads out on the air. Type it in
the box and click **Accept**. Spaces and case do not matter. RadioPost keeps the credential and
trusts the key only if what you typed matches. A key that does not match is not your post
office's: do not accept it, and tell the station's operator.

**Accept without comparing** keeps the credential with no check. Use it only when you have no
card and no way to ask. **Setup** then lists the post office with *(key accepted without comparing
its fingerprint)*.

| RadioPost says | What it means | What to do |
|---|---|---|
| *… does not take applications by radio* | The station's program is older, or its operator has not turned applications on. | Ask the station's operator for another way to enroll. |
| *… has taken four applications for this callsign in the last hour* | Too many tries from your callsign. | Call again in an hour. |
| *… cannot reach its post office now* | The station could not pass the application on. | Call again later. |
| *the post office already has an account for this callsign* | You, or someone with your callsign, enrolled there already. | Ask the station's operator. |
| *the link to … broke before it answered* | The call dropped before the answer came. | Call again: **Check now** asks after it. |

The same can be done from the command line: `radiopost apply-by-radio N0CALL-10 --address
ana@field.n0call.org --operator N0CALL --code CODE`, then `radiopost accept-key "3F2A 9C41 07BE
D5E8"`. `radiopost apply-by-radio --ask` asks after an application with no code.

Applying by radio has run only in automated tests, over a simulated radio, so far
([case 9](#case-9-join-a-post-office-by-radio)).

### 5.7 A station near me

A station with no Internet often has its own Wi-Fi, or sits on a club's network. When your computer
is on that network, RadioPost finds the station by itself: no address to type. You need the
station's card, with its post office key's **fingerprint**, and a code from its operator.

1. Join the station's Wi-Fi (the card may name it).
2. Open **Getting started**. In step 1 choose **A station near me**, then click **Look for
   stations**. After a few seconds RadioPost lists each station it heard by its post office and
   name, such as *field.n0call.org at radiopost-station.local*. Pick yours.
3. Fill in **Fingerprint on the card**, **Address** (the part before the `@`), **Callsign** and
   **Code**.
4. Click **Enroll**.

RadioPost reads the station's post office key and keeps nothing unless its fingerprint is the one
you typed. Spaces and case do not matter. Any computer on a network can claim to be a station, so
the card decides, not the list: if RadioPost says *… has no key with the fingerprint …*, check the
card, and if it is right, do not use that station and tell its operator.

Once enrolled, choose **Gateway** and type the station's gateway callsign (on the card, or ask its
operator): while your computer is on the station's Wi-Fi, **Call** reaches it with no radio
([section 21](#a-station-with-no-internet)).

RadioPost finds the station by its own means, so this works on a computer that does not know
names ending in `.local` (some Linux and some managed Windows computers). A station whose name
does not end in `.local` is not listed: enroll with **I have a code** and the address its operator
gives you.

---

# Part 2. The RadioPost client

## 6. The RadioPost window

![The RadioPost window with numbered marks on its parts](screens/client-window.png)

*Figure 9. The RadioPost window.*

1. **Who you are**: your address and callsign. With several callsigns, this is a list to choose
   from ([Working several callsigns](#11-working-several-callsigns)). To its left, beside
   *RadioPost*, is the version you are running.
2. **What the station is doing**: *Idle*, *Calling …*, *Listening*, *Waiting for the modem*,
   *In session with …* or *Renewing credential*. After a failed session it reads *Last session
   failed*: point at it to see why.
   Beside it, while the station is idle or listening, a second mark says what the modem says
   between calls: *Aether HF not answering* in red (point at it for why and since when; **Call**
   is greyed until it answers again), or *Channel busy* in amber (another station on the air, or
   another program's session on this station). RadioPost asks the modem every 30 seconds, so a
   modem that stops answering is shown within 40 seconds. When Aether restarts, as it does when
   you load a profile in its window, RadioPost tries again every half second for 10 seconds, so
   **Call** comes back about a second after Aether does.
3. **Write**: a new message. In a narrow window it opens in a window of its own
   ([In a narrow window](#71-in-a-narrow-window)).
4. **The folders**, with how many messages each holds:
   - **Inbox**: messages received.
   - **Outbox**: messages waiting to go out on the next session.
   - **Sent**: messages another station has taken.
   - **Waiting**: what waited at your post office at your last call to a gateway.
   - **Trash**: messages you deleted.
   - **Addresses**: your address list.
   - **Alerts and reports**: alerts to and from the stations that share a keyword with you
     ([Alerts](#101-alerts)), and reports with a position sent to them
     ([Send a report](#105-send-a-report)).
   - **Reports map**: the forms you received or sent that carry a position, on a map
     ([Reports map](#91-reports-map)).
5. **Station**: whom to call, on which channel, and the **Call** and **Listen for P2P** buttons.
   The box called **Call** keeps the last gateway, or the last station, you called, and **▾** at
   its right lists the others. The green **Call** button puts the station on the air. **Listen for P2P** is a switch:
   click it and it stays in, its lamp lit, and reads **Listening for P2P**. RadioPost then answers
   station-to-station calls to your callsign until you click it again. When RadioPost starts, it
   asks whether to switch it on ([section 10](#10-station-to-station)). **Radio** is the radio
   RadioPost works: the tune, the tuner tone, calls, **Listen for P2P**, beacons and alerts all go
   through it. It lists each Aether radio on this computer by the name in its Setup (**Rig**) and
   its air, such as *FTDX10 · Aether HF* and *IC-9700 · Aether FM*, as Aether's own windows name
   them. **Other modem…** shows the **Modem** box, where RadioPost finds any other modem: Mercury
   or Data2G ([8.4](#84-calling-with-mercury)), or an Aether on another computer, for which a
   **Token** box shows under it ([35](#35-radiopost-and-aether-hf)). With no Aether on this
   computer, only **Modem** shows.
6. **The folder or message you are looking at.** Click a row to read it. A paperclip marks a
   message with files. A faded one means its files are held at the post office
   ([9](#9-reading-your-mail)). Rest the mouse on it to see how many and how large.
7. **Setup**: your account, post office, accept list, usual gateways and keys. It stays at the
   foot of the left column, as does **Post office** for an operator, however tall the column.
8. **The log**: what RadioPost did, line by line, with the time. A long line wraps, so the log
   never scrolls sideways.

Every button and box has a tooltip: rest the mouse on it to read what it does.

Two borders move. Drag the border above the log up or down to make the log taller or shorter, and
the border to the right of the left column sideways to make the column wider or narrower. The
border shows a blue line while the mouse is on it. With the keyboard, press **Tab** until the line
shows, then use the arrow keys: each press moves the border 10 pixels, or 50 with **Shift**. A
double click puts a border back where it was. RadioPost keeps both sizes for the next time it
starts. The folder or message you are looking at always keeps some room: the log stops 160 pixels
under the top bar, and the column stops 400 pixels from the window's right edge. The column is
never narrower than 220 pixels, so each folder's name and count stay on one line.

When the window is narrow (720 pixels wide or less, at 100 % display scale), its parts stack in
one column: **Write**, the folders side by side, **Station**, then the folder or message you are
looking at. The buttons keep their own widths there, **Call** and **Listen for P2P** among them,
not the window's.

## 7. Writing a message

![Sending: Write, Call a gateway, the gateway passes it on, email arrives. Receiving: an email to you, your post office keeps it, you call, it reaches your Inbox](fig/journey.svg)

*Figure 10. A message out, and the answer back.*

You write messages at any time. They wait in the outbox until a session carries them.

1. Click **Write**.
2. In **To**, type the address. Several addresses go with commas between them:
   `maria@example.com, Jim Ortega <jim@hampost.org>`. As you type, RadioPost offers addresses
   from your address list: use the arrow keys and **Enter**, or click one. RadioPost writes every
   address in lowercase, so `Maria@Example.com` and `maria@example.com` are one address.
3. **Cc** takes copies the same way.
4. Type a **Subject** and the **Text**.
5. Leave **Priority** at *Routine*. *Emergency* is for emergency traffic only.
6. To attach a file, click **Attach**. Keep files small: every byte goes on the air. A file must
   fit on the air on its own (64 kB). A photo (JPEG, PNG or WebP) is made small as you attach
   it: a JPEG 640 pixels on its long side, as a post office makes one, so a phone's 3 MB photo
   becomes about 50 kB. The list under **Attach** says what each file weighs as it will travel.
   Tick **Send photos full size** to send them as they are. RadioPost cannot read a HEIC photo:
   it goes as it is, and says so. The photo made small carries none of the camera's details,
   such as where it was taken.
7. Under the files, a line says how long the message takes on the air: at the rate your last
   sessions carried, or, before any session has measured one, a range from a good path
   (1000 bit/s) to a weak one (50 bit/s).
8. Click **Put in outbox**.

![The New message form, with two addresses, a subject, a short text and a photo made small](screens/client-compose.png)

*Figure 11. Writing a message.*

RadioPost checks each address before it takes the message. If one is wrong, it says which, and
keeps what you wrote.

**Forms.** To send a form, such as an ICS-213 General Message, choose it under **Form**. Its fields
appear below. Fill in the ones marked with a star, and any others you need. The **Subject** is the
form's subject, and the date and time are the message's own. **Note** takes anything you add below
the form; it is usually empty.

![The New message form with ICS-213 General Message chosen and its fields filled in](screens/client-form.png)

*Figure 12. Writing a form.*

Only what you type goes on the air. The form's wording stays on each computer, so a form takes less
time than the same text typed out (about a fifth less for a short ICS-213). The station that
receives it shows the whole form, by gateway or P2P ([9](#9-reading-your-mail)). Someone reading
it by email gets it as text, with the labels, and under **Maps:** a link to OpenStreetMap for each
position (with a `geo:` address after it, for map apps).

If a field is missing or too long, RadioPost says which, and keeps what you wrote. A form that
reaches a program without that form shows its values by field number.

**The forms.** RadioPost holds FEMA's ICS forms **ICS-202 Incident Objectives**, **ICS-204
Assignment List**, **ICS-205 Incident Radio Communications Plan**, **ICS-205A Communications
List**, **ICS-206 Medical Plan**, **ICS-208 Safety Message/Plan**, **ICS-210 Resource Status
Change**, **ICS-211 Incident Check-In List**, **ICS-213 General Message**, **ICS-213RR Resource
Request Message** and **ICS-214 Activity Log**, and its own **Check-In**, **Check-Out**,
**Communications Log**, **Damage Report**, **Position Report**, **Situation Report** and **Storm
Report**. Their dates and times are UTC, and their signatures are left for the paper form.

**Your group's own forms.** A group can write forms of its own, in the same way as RadioPost's.
Import one from its file in Setup ([Forms kept here](#forms-kept-here)), or get it from a form that
came in ([9](#9-reading-your-mail)): it is then under **Form** with the others. RadioPost hands it
to your post office, so that someone reading your form by email gets its labels too, and other
stations can get it from there. Every station that reads your form needs it: give them the file,
or let them click **Get the form**.

Some fields take more than text:

- **A position**, such as a report's **Location**, starts with where your station is
  ([Places and GPS](#places-and-gps)): the GPS's fix, or your place. Under it RadioPost says where
  it came from and exactly what goes, such as *Goes as: 33.78123, -84.38765 (EM73ts)*. Type
  another as decimal degrees, north and east positive (`33.78123, -84.38765`), or as a grid
  square (`EM73ts`). It goes exactly as shown. To send less, type fewer decimals or a grid square:
  a grid square goes as its centre, with how far off that may be (*±108.1 km* for EM73).
- **A date and time** is UTC.
- **Check boxes** in a row: tick every one that applies.
- **A number with a unit**, such as **Hail size (in)**, takes decimals up to the places the form
  allows; RadioPost says when there are more.
- **A table**, such as an ICS-205's channels, has a row of boxes for each line. **Add a row** adds
  one and **×** removes it. Empty rows are left out.

![The New message form with Storm Report chosen: the location from the GPS and what goes, two events ticked, hail size and wind speed with their units](screens/client-form-report.png)

*Figure 13. A Storm Report, its location from the GPS.*

**Who can write back.** Your post office lets email in only from addresses on your **accept
list**. Writing to someone adds them to it, so their answer gets through. You can add others in
Setup ([Accept list](#accept-list)).

**The outbox.** Messages wait there until a session carries them. A message a gateway took while
it could not reach the Internet carries a tag: *queued at* that gateway
([When the Internet is down](#14-when-the-internet-is-down)).
A line above the list says how many messages wait, their bytes as a session sends them, and how
long they take on the air; point at a message to see its own.

![The Outbox with two messages, one tagged queued at N1CALL-10; the pointer on the first shows its pencil and trash can](screens/client-outbox.png)

*Figure 14. The outbox.*

**Changing a message.** Until it leaves your computer, a message in the outbox can be changed, all
of it.

1. Point at its row and click the pencil, or open it and click **Edit**.
2. **Edit message** holds what you wrote: **To**, **Cc**, **Subject**, **Priority**, the text, and
   the form with its fields if it has one. Its files are listed, ticked: untick one to leave it
   out. **Attach** adds others.
3. Click **Save in outbox**. The changed message takes the old one's place in the outbox, and the
   old one is gone. **Cancel** leaves it as it was.

RadioPost does not change a message that has left, or may be leaving, and says why:

- a message tagged *queued at* a gateway: that gateway passes it on as it is;
- a message in **Sent**;
- any message while a session is under way: it may be going out. Edit it when the session ends.

To correct a message that has left, write a new one.

While **Listening for P2P** is on and no station has called, you write, change and delete
messages as usual. A station that calls takes what is in the outbox for it at that moment.

**Changed your mind?** The trash can at the end of a row moves the message to the **Trash**.
The note that follows has **Undo**.

### 7.1 In a narrow window

In a narrow RadioPost window the folders and the call box come first, and a message being written
would be far down the window. So there **Write** opens the message in a window of its own, beside
the RadioPost window: you need not make the RadioPost window wider to write. **Reply**, **Reply
all**, **Forward**, **Edit**, and writing to an address or a group open in a window of their own
too.

![The RadioPost window, narrow, with the folders side by side under Write, and the New message window beside it](screens/client-compose-window.png)

*Figure 15. A narrow RadioPost window, and a message written in a window of its own.*

It is the same form, and it works as above: forms, files, the message you answer or change.

- **Put in outbox** (**Save in outbox** for a message changed) puts the message in the outbox and
  closes the window. If the RadioPost window shows a folder or a message, it shows the **Outbox**.
- **Discard** closes the window, and the message is gone (**Cancel** leaves a message changed as it
  was).
- **Write** clicked again while its window is open brings that window to the front, with what you
  typed; so does **Edit** on the same message.
- The window opens where you left the last one, at the same size.
- Closing RadioPost closes these windows too, with what is in them.

With `radiopost panel` in a web browser, the message opens in a pop-up window. If the browser
blocks pop-ups, RadioPost says so and you write in the panel as in a wide window; allow pop-ups
for the panel's address to write in a window of its own.

## 8. Calling a gateway

A call to a gateway sends your outbox and fetches what waits for you, in one session.

### 8.1 Choose a gateway

1. Under **Station**, choose **A gateway**, then click **Choose a gateway**.
2. Click **Refresh over the Internet**. The list comes from your post office, and from the post
   offices it knows. RadioPost keeps it for when there is no Internet. While the window is open
   it also fetches the list by itself when it has none, and when the one it keeps is six hours
   old; the log says *fetched the gateway list: 7 gateways*.
3. The nearest gateways are at the top. Each gateway's block on the left gives its callsign
   with its distance from where you are, the post office that lists it, its place and grid
   square, and a grey line of facts about it. The distance is measured to where the
   gateway's antennas are, when its record says, else to the middle of its grid square. The line beside
   **Places** says which position that is, such as *In use: the GPS, EM73tr, 2 s ago* or *In use:
   Home, EM73tr*. Your places and your GPS are set in **Setup**, under
   [Places and GPS](#places-and-gps); **Places** takes you there.
4. Each gateway shows its **Channels** (dial frequency, upper sideband, the modem the gateway
   answers on there, and the bandwidth a call there goes at; on an FM channel, *FM* and the
   channel's width, such as *145.050 MHz, Aether FM, FM, 12.5 kHz*) and its **Hours**. A gateway
   with two modems can list one dial twice, once for each, such as *7.1035 MHz, Aether HF, 500 Hz*
   and *7.1035 MHz, Mercury, 2300 Hz*. A channel marked *scanned* is one of several the gateway
   listens on in turn with one radio. A call there keeps trying as long as the gateway's scan,
   so it meets the gateway when the scan comes back. Under each channel, a smaller line in colour says how likely a
   call there is to work now. Click **Choose** beside the one you want. Its callsign goes
   in **Call**, and the radio is tuned at once ([8.2](#82-tune-and-call)) to the first of its
   channels in **Channel**.

   **Channel** offers only the channels of the radio picked in **Radio**, and of the other Aether
   radios on this computer: RadioPost asks the modem its name when the window opens and when the
   pick changes. It offers them all while it does not know the modem yet, and when the gateway
   lists none for it. Then the line under **Channel** says so, such as *N2CALL-5 lists only Aether
   HF channels. It will not answer a call from Mercury.*

   Picking a channel picks the radio that runs it. With an HF radio and an FM radio added in
   Aether, an HF channel turns **Radio** to the HF radio and an FM channel to the FM radio, so the
   radio **Radio** shows is the one tuned, keyed and called through. When no radio of the
   channel's air answers on this computer, nothing is sent to the radio: the line under
   **Channel** says so, such as *This channel is for Aether FM, and the radio picked is Aether
   HF: start the Aether FM radio, or pick it in the Radio list, before tuning or calling.* A call
   on such a channel is refused with the same reason: an FM channel (above 54 MHz) never goes
   to an HF modem, and an HF channel (below 28 MHz) never to an FM one.

![The Gateways page: each gateway's callsign, distance, post office and place in one block, its channels, and its last call, each HF channel with its chance at 20Z, a favourite starred and a gateway of your own](screens/client-gateways.png)

*Figure 16. Choosing a gateway.*

**The views.** The tabs above the list show it four ways:

- *Recommended*: every gateway listed, and your own, nearest first. Each HF channel shows its
  chance this hour, corrected by what your calls taught once there are some (below). Ranking the
  list by them comes in a later version.
- *Favourites*: the gateways and channels you starred.
- *Recent*: your last calls, newest first: whom you called, on which channel, how it ended
  (*completed*, *no answer, nothing heard*, *the channel was busy*, *the link was lost*…) and how
  long it took. **Choose** picks that gateway again. Under the list, *What your calls teach* says
  how many calls learning uses, and forgets some of them (below).
- *Worked from here*: the gateways you finished a session with from within 50 km of where you
  are now (2 km on channels of 30 MHz and up).

![The Recent view: five calls with their channel, how each ended and how long it took, and under them what your calls teach, with one rule forgetting the calls before a day](screens/client-recent.png)

*Figure 17. Your last calls.*

**Marking gateways.** Click **☆** beside a gateway's callsign to make it a favourite, or beside
one of its channels to make only that channel one. A favourite channel is offered first when you
choose the gateway. **Details** and **Block** are the small links under **Choose**. **Block**
leaves a gateway out of the list; the line under the list counts
what is left out, and **Show them** brings them back so you can **Unblock** one. **⊘** beside a
channel leaves only that channel out. **Last call** says how your last call to each gateway
ended. In its grey line of facts, each gateway says when it answers (a long text is cut short:
rest the mouse on it to read it all) and how long ago its record *changed*.
One that gives listening times says whether it listens now (*listening now, until 02:00*, or *not
listening now: from 18:00*). Each says when it was last *seen* by its post office, that is when
its computer was last on and reached the Internet. A gateway not seen for two days is shown faded: its computer
may be off, or it may have lost the Internet and still answer by radio. So is one whose
post office's list has not been fetched for a week, with the list's age. One your modem has heard
on the air in the last seven days says when, how strongly and where: *heard 12 min ago at +6 dB on
7.101 MHz*. That is one direction only: how you hear it.

**The map.** Above the list, **Map** shows the gateways of the view on a map of the world, with
you (◎), the night side as it is now and the Maidenhead fields. Zoomed in, the squares are drawn
too, and named as you come closer. ○ is a gateway listed, ■ one of your own, ★ a favourite and ◆
one worked from here. A faded mark is one not seen for days. Click a gateway, on the map or on its
row in the list, to pick it: it is marked in both, the great circle from you to it is drawn, and
the line under the map says where it is, how far, and its bearing from you, the way to point a
beam. **Choose** there does what it does in the list. Turn the mouse wheel to zoom about the
pointer, or click **+** and **−**. Drag to move. **Fit** shows you and the gateways of the view,
**World** the whole world. A gateway whose record gives no grid square is not on the map, and the
**Map** line says how many. The map needs no Internet: its land is Natural Earth's, and comes with
RadioPost. Click **Map** to fold it away; RadioPost remembers.

![The map: the gateways round Atlanta in their Maidenhead squares, you, and N1CALL-10 in Austin picked, with its great circle, distance and bearing](screens/client-gateway-map.png)

*Figure 18. The gateways on the map, one picked.*

**The chance on an HF channel.** Under each of a gateway's HF channels a line says how likely a
link is at this hour, and how fast it would go: *Likely to work: connects on about 98 % of days
at 20Z, at about 2.2 kbit/s each way*, in green, amber (*may work*) or red (*unlikely to work*). RadioPost
works it out with VOACAP, the HF propagation model, run on this computer: once from you to the
gateway and once back, since each way has its own transmitter and its own receiver's noise. Your
end is the station profile in use (Setup, [Station profiles](#station-profiles)), and the
gateway's is what its record says, else 100 W into a dipole 10 m up. The chance is the share of the
month's days, at this hour, when your call and the gateway's answer both get through and the band
is open. The rate is Aether's own at the strength VOACAP predicts, on the days it links, read from
Aether's measured ladder for the kind of path: one hop, near-vertical, several hops. Point at the
line to see the strength each way, the path, and what was assumed. A channel for another modem says
how open the band is and how strong each way, without a rate: RadioPost has no measurements of
that modem. The prediction is worked out for the month, once, and kept: it needs no Internet.

It is a monthly average, not today's band, and often optimistic: on one 69 km path on 80 m that
Aether measured on the air, VOACAP's median was 6 to 8 dB stronger than what was read. Once you
have called a gateway on a band, RadioPost corrects it from your own calls (*What your calls
teach*, below). If the line says *No HF prediction*, it says
why: RadioPost does not know where you are, the gateway's listing does not say where it is, or the
channel is outside 80 m to 10 m. A band your station profile leaves out says so: *No prediction on
60 m: your station profile leaves that band out*.

The VOACAP engine comes with RadioPost's installers. It was developed by NTIA's Institute for
Telecommunication Sciences; RadioPost carries the voacapl port of it, built by hf-predict, and NTIA's
notice and the port's terms are installed with it. If the engine is missing, the line above the
list says so once. The command-line `radiopost panel` looks for it where `RADIOPOST_VOACAP` says, or
in a folder named `engine` beside the program.

**What your own receiver heard.** If [hf-predict](https://github.com/KK4ODA/hf-predict) runs on
this computer and listens to FT8 with WSJT-X, RadioPost asks it what you heard in the last hour from
stations near each gateway. The answer goes in a second line under the channel: *Your receiver decoded
FT8 from 3 stations near it on 40 m in the last hour, the strongest at -8 dB*, or *Your receiver
heard no FT8 from near it on 40 m in the last hour (25 min of listening)*. Three stations or more raise the chance that
the band is open toward the gateway, by a fixed amount for now. They never change the rate: FT8 is
heard far below what a link needs. A band not listened to says nothing. Without hf-predict, or at
another time, the line is simply not there.

**Another time.** To see which gateway to try tonight, or on another day, pick it in **At** beside
**Places**: the next evening at 20:00, the next morning at 08:00, or **A date and hour…**, which
opens a box for any date and hour of your local time. Each HF channel then shows its chance at that
hour of that month, and each gateway whether it listens then. A VHF path does not change with the
time. The line above the list says what is assumed: *Today, 08:00 PM local (01Z): the month's
prediction for that hour; today's conditions not included; no storm forecast; your position as in
use now*. **Now** goes back to the present. The *Recent* view, your past calls, has no **At**.

**What your calls teach.** Every call you place is kept (section [4](#4-installing-radiopost)),
and RadioPost learns from them how each gateway's path compares with the model, each way, how often
the gateway answers at each time of day, and how fast Aether carries there. Once you have called a
gateway on a band, the line under that channel is worked out with what was learned and ends
*adjusted by your past calls*: *Likely to work: connects on about 92 % of days at 20Z, at about
2.3 kbit/s sending, 2.7 kbit/s receiving, adjusted by your past calls*. Point at it to see the model's own line and what
was learned: how many decibels stronger or weaker each way is than predicted, with how sure that
is, how often the gateway answered, and how much of Aether's expected rate it carried. A VHF
channel gets a second line under its terrain, *Learned from your calls: margin about 31 dB · likely
to work*. A call that failed teaches too: one with nothing heard is shared between the gateway being
away and the path being too weak, by how likely each was then; one where the gateway was heard but
did not answer says it was there and your signal did not reach it. A cancelled call, a busy
channel or a fault at your own station teaches nothing about the gateway. Older calls count less:
half as much after two months for the path, after two weeks for when it answers.

**Details**, under each gateway's **Choose**, shows what the model says now, what was learned and what your
calls measured in the last 30 days, side by side for each of its channels: the signal each way,
how often it answered, the chance of a link, the rate and the links lost. A disagreement shows
there rather than being averaged away. Under them, how often it answered in each three hours of the
day, and your last calls to it. **Close** puts the details away.

![A gateway's details: on 40 m the model, what was learned and what was measured for the signal each way, answers, links, rate and links lost; 80 m not called yet; answers through the day and the last calls](screens/client-gateway-details.png)

*Figure 19. What your calls taught about KK4ODA-1.*

**When your own station is at fault.** If your last calls in a day, to two gateways or more, all
failed with nothing heard though each was likely to work, the line under the list says so: *Your
last 4 calls failed on 2 gateways that usually answer. Check the radio, antenna and audio before
blaming the gateways.* Until it clears, those calls count less against the gateways. Check the
cable to the radio, the antenna and Aether's levels.

**Forgetting.** After a change to your station, a new antenna or more power, the old calls no
longer say how your station works now. **Forget its history** in a gateway's details leaves your
calls to it so far out of learning. In the *Recent* view, *What your calls teach* forgets the calls
made within a kilometre of where you are now (**Forget calls made near here**, clicked twice), the
calls before a day you pick (**Forget calls before** and **Forget them**), or every call so far
(**Forget everything**, clicked twice). Forgetting deletes nothing: the calls stay in the list,
and **Show forgotten calls** shows them struck through. Each rule is listed with an **Undo**, and
**Bring its history back** in a gateway's details undoes its rule. Calls placed after a rule count
as usual.

**The terrain of a VHF path.** Under a gateway's channel of 30 MHz or more, a line says how the
path from you to it goes over the ground: *Fresnel zone partly obstructed at 1.5 km · diffraction
about 4 dB (P.526) · margin about 54 dB · likely to work*, in green, amber (*may work*) or red
(*unlikely to work*). It needs three things. The gateway's record must say where its antennas are,
not only its grid square. Where you are must be better than a grid square's middle: a place typed
as a latitude and longitude, picked on the map, or the GPS. And the terrain between must be on this
computer: RadioPost fetches it only when you ask, since a tile of a degree square is about 5 MB
(45 MB at 30 m). Until then the line says what is missing, such as *Terrain not downloaded yet:
1 map tile, about 5 MB*.
Paths over 150 km are not worked out.

Click **Terrain** on the line to see the path. The card opens at once, and a running bar with
*Working out the path…* shows while RadioPost reads the terrain; it shows again when you try
another height. The drawing shows the ground between you, with the
Earth's bulge added, the straight line between the two antennas, and below it the dashed line of
60 % of the first Fresnel zone, which a path wants clear. A dot marks where the ground comes
closest, or stands highest above the line. The table gives the link budget each way: what reaches
the other radio, what its modem needs, the margin and the chance. Under it, every value RadioPost
had to assume, such as the gateway's feed line or your antenna's height, is named. Move **Your
antenna** to try another height: the path and the budget are worked out again, the line above the
slider says how much more or less margin that gives than your profile's height, and your station
profile keeps its own. **Fetch the terrain** fetches the tiles this path crosses, and **Fetch
finer data, 30 m** the same at 30 m. The data is the Copernicus DEM, a surface model: trees and
buildings count as ground, as the radar saw them between 2010 and 2015.

![A VHF gateway's terrain: the path from downtown Atlanta to Stone Mountain drawn over the ground, the budget each way and what was assumed; under it the gateway's line in the list](screens/client-terrain.png)

*Figure 20. The terrain to a VHF gateway.*

The diffraction is worked out by ITU-R P.526-16, and the chance from the margin against a 10 dB
spread over places. Where ground stands close to an antenna (trees or a building a few hundred
metres away, or a slope rising steeply from it), the line ends *less certain*, with where: *less
certain: ground 0.1 km from the gateway's antenna, 13° up*. No terrain model has been checked on
such paths, and two of them can differ there by 10 dB or more, so the chance is read against a
14 dB spread instead, and **Terrain** says so under the table. It is a guide, not a promise: buildings near you, the antenna's pattern, and the
gateway's real power all count. The radio's own threshold is assumed too, since no modem publishes
one as a measurement.

**The terrain map.** Under the world map, **Terrain map** shows you and the VHF gateways of the
view whose records say where their antennas are, over the ground as the terrain on this computer
shows it: hills lit from the north-west, drawn twice as steep as they are so that gentle country
still shows, and the sea pale blue. Drawing it takes a few seconds over a large area: a running bar
with *Drawing the terrain…* shows over the map until the shading is in. Where no terrain is held it
is left empty. A line runs from you
to each gateway, in the colour of its chance: green *likely to work*, amber *may work*, red
*unlikely to work*, grey dashes where the path is not worked out yet. A triangle marks where a path
is obstructed, amber where the ground is inside the Fresnel zone and red where it rises above the
line between the antennas. Click a gateway or its line to pick it: its line thickens, and it is
picked in the list and on the world map too. The bar at the bottom left is the scale. The map
needs no Internet and fetches nothing: it is drawn from the terrain already held. Click **Terrain
map** to fold it away; RadioPost remembers.

![The terrain map round downtown Atlanta: five VHF gateways, three likely to work, one may work and is blocked 20 km out, its line picked](screens/client-area.png)

*Figure 21. The terrain map.*

Under the map, as under the terrain of a path, is the notice the elevation data's licence asks for.
Figures 19 and 20 are drawn from Copernicus GLO-90: produced using Copernicus WorldDEM™-90 © DLR
e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the
European Union and ESA; all rights reserved. The organisations in charge of the Copernicus
programme by law or by delegation do not incur any liability for any use of the Copernicus
WorldDEM™-90.

To save a place from the map, click **Save a place from the map**, then click the spot. The line
under the map gives its latitude and longitude. Type a name and click **Save as a place**. It joins
your places in **Setup**, under [Places and GPS](#places-and-gps), and **Set from** says *The map*.

**A gateway of your own.** For a station no post office lists, such as a partner for
station-to-station mail, a test gateway, or a club's station not yet registered, open **Add a
gateway of your own**. Type its callsign, grid square and where it is, a channel's **Dial** in MHz
and its **Bandwidth**, and when it answers, then click **Add**. Add again with the same callsign
to give it another channel. It is marked *yours*, and **Remove** forgets it. It stays on this
computer: your post office never places mail at it.

### 8.2 Tune and call

**A gateway you called before.** When you choose **A gateway**, **Call** shows the last gateway you
called, on the channel you called it on: when RadioPost starts, and when you come back from P2P.
If you had put another gateway there before switching to P2P, that one comes back instead. When
RadioPost starts, it tunes the radio to that channel as soon as Aether answers, as if you had
picked it, and the line under **Channel** says what happened. If Aether is not running yet,
RadioPost tries again every 5 seconds until it is, unless you pick another channel or call first.
If RadioPost Gateway on this station scans its channels, the radio stays with the scan, since a
tune would end it: *The station scans 7.101, 3.583 MHz for its gateway: the radio stays with the
scan, not on 7.083 MHz.* Coming back from P2P tunes nothing. For another gateway you called,
click **▾** at the right of **Call**, or press
the down arrow in it. The list shows each gateway you called once, newest first, with its channel
and how long ago. Click one, or move to it with the arrows and press Enter. Its channels go in
**Channel**, the one you called it on picked, and the radio is tuned there at once. Escape closes
the list. A gateway you blocked is not in it, and one no longer listed keeps only the channel you
called it on.

1. Pick the **Channel** to call on. RadioPost tunes the radio there at once, before you call, so
   you can set the radio and the antenna tuner for it. The line under it says what happened:
   - *✓ Tuned the radio to 7.101 MHz.* Aether set the radio's dial (it reaches the radio over
     CAT, rigctld or FLRig).
   - *Set the radio to 7.101 MHz USB by hand: your modem cannot change the frequency.* Aether
     keys this radio without CAT, so it cannot set the dial. Turn the radio to that dial yourself.
     Aether's own manual says how to let it set the dial: CAT keying in its
     [Setup step 2](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#step-2-radio-interface).
     On an FM channel (Aether FM, VARA FM) the line says *FM*: *Set the radio to 145.530 MHz FM by
     hand*, and a call names no bandwidth.

   The call goes at the bandwidth listed with the channel, 500 or 2300 Hz, whatever Aether's own
   **Bandwidth** (its Setup step 4) says. Aether moves to it for the call and goes back after.
   The log says it: *calling KK4ODA-1 at 2300 Hz*. Before RadioPost 0.1.0-beta.38 a gateway call
   went at Aether's own **Bandwidth**, and a gateway on 2300 Hz answered a 500 Hz call at 500 Hz.

   A gateway the kept list does not hold (you typed its callsign, and no list came yet) is
   called on the dial the radio is on, at Aether's own bandwidth, and the call keeps trying 57
   seconds in case the gateway scans its channels: Aether makes seven tries, and gives up after
   about 103 seconds if nobody answers, where it would make two in 44 seconds. The log says so:
   *KK4ODA-1 is not in the gateway list kept here: the call keeps trying 57 s, in case it scans
   its channels* and *the
   bandwidth of KK4ODA-1's channel is not known here: the call goes at the bandwidth the modem
   runs*. The same holds when the list holds the gateway on other channels only. Choosing the
   gateway from a list fetched over the Internet gives the call its channel's own length and
   bandwidth.
2. If your antenna needs a tuner for this channel, click **Tuner tone**. Aether keys ten seconds of
   steady carrier at its transmit level. Set the tuner while it sounds. Click **Stop tone** to stop
   it sooner. Aether keys no tone while it hears the channel in use.
3. Listen for a moment. Do not call over another station.
4. In RadioPost, set **Fetch**:
   - **Everything waiting**: all your mail comes.
   - **Up to 10 kB each** or **Up to 50 kB each**: only messages up to that size come. The rest
     wait for a later call.
   - **Only the list of what waits**: nothing comes but the list. Use it on a weak path.

   Messages of 1,000 bytes or less come anyway, whatever **Fetch** says.
5. Click **Call**. If the radio is not on the channel any more, RadioPost tunes it there first.
   After the session the radio stays on the channel: you chose it.

![The Station box with KK4ODA-1 chosen: its channel, the radio tuned, Tuner tone and the green Call](screens/client-call.png)

*Figure 22. The radio tuned to the channel picked.*

On a *scanned* channel the gateway may be on another channel when you call. RadioPost asks Aether
to keep calling as long as the gateway's record says it takes to come round, often a minute or
more. An Aether before 0.2.0-beta.162 cannot be asked: the log says the call may end before the
gateway comes round. Call again, or call on another of its channels.

On such a long call, Aether may go on at 500 Hz after four tries at 2300 Hz go unanswered, to a
station it does not know runs 2300 Hz. The log then says *connected to KK4ODA-1 at 500 Hz* and
*the link runs at 500 Hz, not the 2300 Hz asked: the modem moved the call*.

### 8.3 During the session

The state at the top reads *Calling …*, then *In session with …*. A card at the bottom right
shows how far the mail has got:

- While RadioPost calls, and then while it finds out what there is to carry, a short arc spins
  round the envelope: amber while it calls, blue once in session, like the state at the top.
- The **outer ring** is what you send, in orange-red, the colour of transmitting. The **inner
  ring** is what comes in, in green. The ring of the way not moving just now is faded, and so is
  the dot on its line.
- The lines say which message is crossing and of how many (*Sending 1 of 1*), the kilobytes,
  and about how long is left. Before the modem has measured a rate, the time left comes from the
  rate your recent sessions carried; its tooltip says which.
- Once all of yours is across and nothing is coming in, the card reads *Waiting for the gateway's
  reply…* and counts the seconds. The gateway is handing your mail to the post office and
  writing its answer, with the mail waiting for you: this often takes 10 to 30 seconds, longer on
  a weak path. The session is not over. Disconnect then and that answer waits for your next call. Once the session ends they say how many crossed whole (*Sent 1
  of 1*, *Received 0 of 2*).
- The header shows the same as a small ring with the percentage.
- When the session ends the card stays a few seconds, both rings in one colour: green with a tick
  when everything crossed or there was nothing to carry, amber when some of it did not or you
  stopped it, red when the session failed.

Red on the card means only mail going out, or a session that failed.

A message counts as sent once Aether has put it on the air, not when RadioPost hands it over.

![The window during a session: 49% carried, with the transfer card and its Disconnect button at the bottom right](screens/client-session.png)

*Figure 23. A session under way.*

The log says what happens: the call, each message delivered or received, what waits, and the end.
A few short messages take a minute or two at 2300 Hz on a fair path, longer on a weak one. Your
email reaches the other end within a minute of the session, from your RadioPost address.

**Stopping.** While a call or a session is under way, the card has a button under its lines:

- **Stop calling**, while RadioPost calls. The call stops at once. Nothing has gone out.
- **Disconnect**, during a session. Aether sends what it already holds, then ends the link. The
  other station hears it end.
- **Abort** takes Disconnect's place once you have clicked it. Click it when Disconnect takes too
  long on a weak path: the link ends at once, and what Aether still held is dropped.

Nothing is lost either way. Mail the other station did not take whole stays in your **Outbox**
and goes on your next call. A message you received in part is kept, and the rest comes on your
next call, through any gateway. The state at the top reads *Stopped*, and the card ends amber, not
red. A call you stopped does not count against the gateway in what your calls teach
([8.1](#81-choose-a-gateway)).

Closing the window during a call or a session asks first, then aborts it the same way before
RadioPost closes.

### 8.4 Calling with Mercury

RadioPost calls through the modem its **Modem** box names. A gateway that also answers on Mercury
([More than one modem](#more-than-one-modem)) can be called with Mercury:

1. Start Mercury, keying your radio itself. With an interface keyed by its RTS line, such as a
   DigiRig on COM9, in PowerShell in Mercury's folder:

   ```
   .\mercury.exe -P serial -A COM9 -i 'CAPTURE-ID' -o 'PLAYBACK-ID'
   ```

   `.\mercury.exe -z` lists the sound cards and their IDs, and the same command with `-Q` in place
   of `-i` and `-o` keys the radio for one second, to test the keying
   ([section 18](#aether-and-mercury-on-one-radio) has both). Close Aether first if it holds the
   same port. If Aether runs on this computer with its external programs port or its KISS port on,
   start Mercury with `-p 8400 -b 8410` as a gateway does.
2. In RadioPost, put `mercury://127.0.0.1:8300` in **Modem**: Mercury's control port, with its
   name in front, or `mercury://127.0.0.1:8400` for Mercury on 8400. RadioPost runs Mercury's
   adapter itself, and updates it when it updates.
3. Choose the gateway, set the radio's dial yourself, and call, as in [8.2](#82-tune-and-call).

With Mercury:

- The line under **Channel** says *Set the radio to … MHz USB by hand: your modem cannot change the
  frequency*.
  Mercury reaches no dial. There is no **Tuner tone** either, and no alerts.
- **Channel** offers the gateway's Mercury channels only, such as *7.101 MHz, Mercury, 2300 Hz*.
  A gateway with no Mercury channel stays in the box, its other channels listed, and the line
  under **Channel** says it lists none for Mercury: a call from Mercury is not answered there.
- Mercury checks no band rules. Keep your transmissions within them yourself.
- After the session the adapter identifies your station with Mercury's CQ frame, which carries
  your callsign. Mercury sends no Morse identifier.

Mercury first carried RadioPost on the air on 27 November 2026: a mobile's two sessions with the
KK4ODA-1 gateway on 7.101 MHz at 2300 Hz.

### 8.5 Calling with Data2G

A gateway that also answers on Data2G can be called with Data2G, as with Mercury in
[8.4](#84-calling-with-mercury). You need Data2G 1.0 or later: Data2G 0.x does not hear 1.x on
the air. In December 2026 1.0 is a pre-release: on
[Data2G's releases](https://github.com/arodland/Data2G/releases) it is **v1.0.0-beta1**, listed
below **v0.6.1**, which GitHub marks *Latest*.

1. Start Data2G, keying your radio itself ([Data2G's User's Guide](https://github.com/arodland/Data2G/blob/master/docs/user-guide.md),
   its section 4). If Aether runs on this computer with its external programs port or its KISS
   port on, give Data2G other ports in its Settings, Station, **Ports**: **VARA command port**
   8500 and **KISS port** 8510.
2. In RadioPost, put `data2g://127.0.0.1:8500` in **Modem**: Data2G's command port, with its
   name in front, or `data2g://127.0.0.1:8300` for Data2G on its own ports, 8300 and 8301.
   RadioPost runs Data2G's adapter itself.
3. Choose the gateway, set the radio's dial yourself, and call, as in [8.2](#82-tune-and-call).

With Data2G, as with Mercury, you set the dial by hand, **Channel** offers the gateway's Data2G
channels only, such as *7.101 MHz, Data2G, 2300 Hz*, and nothing checks the band rules but you.
Data2G identifies your station by itself, with a short ID burst at the end of each session.

## 9. Reading your mail

Click a message in the **Inbox** to read it.

![A message open in the reader, with a file to save and an attachment held at the post office](screens/client-reader.png)

*Figure 24. Reading a message.*

- **Reply** answers the sender. The other end's mail program keeps the thread. RadioPost does not
  quote the message you answer, because every byte goes on the air: it shows the original under
  your text, for you only. A form shows there as its text, the sender's note below it.
- **Reply all** also copies everyone else it went to.
- **Forward** passes the message on, with its text and files. You can untick files you do not
  want to carry. A form goes as its text, each label with its value, the sender's note below it.
  So its **Subject**, **Date** and **Time** stay the original's (sent as a form again, they would
  be your message's own), and the station it reaches shows it as text, not as a form. The labels
  go on the air too, so it takes a little longer than the form did.
- **Save as email** saves it in your **Downloads** folder as an email file (`.eml`), for any mail
  program to open ([Mail as files](#mail-as-files)).
- **Print** prints it. To make a PDF, choose *Save as PDF* (on Windows, *Microsoft Print to
  PDF*) as the printer. A message prints as it shows, without the buttons. An ICS form prints as
  FEMA's paper form (ICS 202, 204, 205, 205A, 206, 208, 210, 211, 213, 213 RR and 214), its
  blocks numbered as there, its tables with their rows, and its signature lines blank to sign on
  paper. Under it come the sender, the recipients, the date and time in UTC, the
  message's ID, its files and the sender's note.
- **Delete** moves it to the Trash (or press the Delete key).
- **Edit**, on a message in the **Outbox**, changes it before it goes
  ([section 7](#7-writing-a-message)).
- **Add to addresses**, beside the sender, puts the sender on your address list.

**A form** shows as the form, in a box under the attachments: its name, then each field filled
in, its label beside its value, in the form's order, under the form's headings; a table shows as
a table. The **Subject**, **Date** and **Time** are the message's own. The sender's note, if any, follows in a box of its own. A form your computer
does not hold shows as *Form* and a number, its values by field number. Click **Get the form**
under its name: RadioPost asks your post office for it, then the sender's, and shows the form once
it has it. Only the form's wording comes, over the Internet; nothing goes on the air. If neither
post office has it, ask the sender for the form's file and import it in Setup
([Forms kept here](#forms-kept-here)).

**Files.** Click **Save** beside a file to save it in the **Downloads** folder in your home
folder. RadioPost never writes over a file already there: a second `grid.txt` is saved as
`grid (2).txt`. It says where the file went. Open it from there with the program of your choice.
A file came from another station, so treat it as you would a download: RadioPost keeps only the
last part of its name and leaves out characters your system does not allow. On Windows it marks
the file as downloaded, so Windows warns before running it and opens a document in its
protected view.

**Attachments held at the post office.** A file too large for the radio does not come with its
message. Under it you see *held at the post office* and the button **Ask on the next call**.

1. Click **Ask on the next call**.
2. Call a gateway. It answers that your files are coming in a new message.
3. Call again. The files come in a message from `postmaster@` your post office.

A file larger than the largest message the radio path carries (64 kB at radiopost.org) cannot come
by radio at all, even in a message of its own. In its place the reader says *too large to send by
radio: read it by email*, and there is no button. A message held before RadioPost 0.1.0-beta.66
has no such mark and still shows the button; if you ask, the gateway answers that the attachment
is too large, and nothing comes. What a gateway says during a call, such as this, shows at the
bottom right of the window as *The gateway says: …*, and in the log.

**A reply the post office trimmed.** When a reply quotes earlier mail, the post office may cut
that quoted history before it goes by radio, to save air time. Under the reply the reader then
says *The post office cut the quoted history*, and shows the message it answers as your computer
holds it, from your Inbox, Sent, Outbox or Trash, in grey. **Open it** opens that message. If your
computer does not hold it, the reader says so: the whole reply, history included, is still in your
mailbox at the post office, for an email program to read.

**The Waiting folder** shows what waited at your post office at your last call to a gateway.
Tick a message to fetch it on the next call, whatever **Fetch** says. **Time** is about how long
it takes to come, at the median rate of your sessions in the last 30 days with the gateway that
listed it (with any gateway when you have had fewer than two with that one), counted over each
whole session. A 20 kB message on a weak path can take a quarter of an hour: leave it for a better
path, or untick **Fetch** for it, before you call. Its tooltip gives the rate and the sessions
behind it; a dash means no session of yours was long enough to measure. A message a gateway with no Internet
kept for you has no tick box: it comes with what you fetch. A faded paperclip marks a message
whose files are held at the post office: they do not come with it. Once it has come, open it to
ask for them.

![The Waiting folder with three messages, one ticked to fetch, and each one's expected time](screens/client-waiting.png)

*Figure 25. Choosing what to fetch next.*

### 9.1 Reports map

Forms that carry a position show on the **Reports map**: a damage, storm or situation report, a
check-in or check-out, a position report, an ICS-206's helipads. Click **Reports map** in the list
on the left. The map shows where each one is, and the list under it each report, the newest first.
The reports your circles sent by broadcast are there too, and yours: the list says *Position
Report, in Riverside net*, with the sender's callsign, or *To* and the station you sent yours to. A
report you sent to one station says whether that station's RadioPost said *heard*: *heard* and the
time, or *not heard yet*. Before it is on the air it says *waiting for the modem*, or *not sent* if
it could not go ([10.5](#105-send-a-report)).

- **Form** shows one form's reports, or all of them.
- **Written** shows those written in the last day, three days or week, or at any time.
- **Colour by** colours the marks by one of the form's choices, such as a Damage Report's
  **Damage**: the first choice green, the last red, *Unknown* and *Other* grey. The key above the
  map names the colours.
- Click a mark or a line to pick it in both. Under the map RadioPost says what and where it is,
  and, for a report you sent to one station, when that station said *heard*.
  **Open the message** opens it; a report sent or heard by broadcast has no message to open
  ([10.5](#105-send-a-report)). **OpenStreetMap** shows the place on openstreetmap.org, with its
  streets, in your web browser; openstreetmap.org then knows the place.
- **Fit** shows every report shown, and never less than 10 degrees of longitude across (about
  925 km at Atlanta's latitude). At that width coasts and the Maidenhead squares show, each square
  named, and reports in one town sit on one spot. Click **+** or turn the mouse wheel to zoom in
  on them, down to about 2 km across; **−** zooms out, and dragging moves the map. Closer than
  about 150 km across the map draws the subsquares too, and closer than about 45 km it names them
  in place of the squares. A square or subsquare whose corner is off the map is named at the
  map's edge, so the one in the middle is always named. The map draws land only roughly:
  **OpenStreetMap** shows the streets.
- **Save as CSV** writes the reports shown to a file for a spreadsheet: a line for each
  position, with the date, the sender and recipients, the form, the position and its grid square,
  and, when all are of one form, each of its fields. **Save as GeoJSON** writes them for a map
  program such as QGIS, ArcGIS or CalTopo. Both go in your **Downloads** folder, never over a file
  already there.

![The Reports map: damage reports in Atlanta, zoomed in to the Maidenhead subsquares around EM73ts, coloured from None in green to Destroyed in red, one picked, and the list under it, where one sent by broadcast to N3CALL says heard](screens/client-reports.png)

*Figure 26. Damage reports, coloured by damage, zoomed in from Fit.*

### 9.2 In a mail program

When you have the Internet, an ordinary mail program reads your RadioPost mailbox: Thunderbird,
Outlook, or the mail app on a phone. The RadioPost client has no button for this, since it fetches
mail only by radio. The mailbox is on your post office's mail server: RadioPost reaches it by radio
through a gateway, the mail program over the Internet.

**The password.** The post office makes your mailbox with your account and gives its password
once. If you applied, it is in the welcome email sent to **Your email now**. If you enrolled with
a code, the operator gives it to you with the code. It is the mailbox's password only: RadioPost
never uses it. Change it the first time you sign in, on the mail server's web page: open the
server's name in a web browser, such as `https://po.radiopost.org`, and sign in with your address.
If you lose the password, ask your operator for a new one ([section 27](#27-accounts-and-devices)).
Your RadioPost computers go on working.

**The settings.** Some mail programs find them from your address. If yours does not, type them in.
In Thunderbird, add the account with your address and the mailbox's password, click **Configure
manually**, and fill in:

| Field | Incoming server | Outgoing server |
|---|---|---|
| **Protocol** | IMAP | SMTP |
| **Hostname** | `po.radiopost.org` | `po.radiopost.org` |
| **Port** | 993 | 465 |
| **Connection security** | SSL/TLS | SSL/TLS |
| **Authentication method** | Normal password | Normal password |
| **Username** | Your address, such as `ana@radiopost.org` | Your address, such as `ana@radiopost.org` |

Other mail programs ask for the same values under similar names. `po.radiopost.org` is the mail
server of `radiopost.org`. At another post office, use the server its welcome email names, or ask
its operator.

**What the two share.** Each shows what you did in the other:

- Mail sent to you comes to both: to the mail program as it arrives, to RadioPost on your next
  call.
- Mail you pick up by radio is marked read in the mail program within a few minutes.
- Mail you send by radio appears in the mail program's Sent folder, marked read.
- Mail you read in the mail program still comes by radio, unless you tick **Skip mail I have read
  in a mail program** in Setup ([Usual gateways](#usual-gateways)). With it ticked, the post office
  takes what you read there as picked up: it leaves your waiting mail, and gateways holding copies
  of it for you drop them.
- Mail you send from the mail program goes as ordinary email, and its recipients join your accept
  list, so their answers reach you. RadioPost's **Sent** does not show it: the client lists only
  what it sent itself.

The read marks, the Sent folder and **Skip mail I have read in a mail program** need your post
office to reach its mail server's mailboxes
([the post office guide, chapter 15](../user/post-office.md#15-one-mailbox-radio-and-mail-programs)).
If they do not work, tell your operator.

**Mail to another RadioPost user.** Mail you write in a mail program to another RadioPost user
reaches them by radio too, so it goes on the air. Write it as you would by radio: plain text, never
encrypted, no business ([section 36](#36-the-rules)). Your post office refuses mail to a user of
its own that is encrypted or has a program attached (a file such as `.exe`, `.bat` or `.js`), and
your mail program shows why: *Mail to radiopost.org travels by amateur radio, where encryption is
not allowed and programs are not carried.* Then it goes to nobody on the message. Send it again
without the encryption or the program, or send it to the others alone. The post office cannot tell
that a licensed amateur wrote it, so it counts as third-party traffic: a gateway hands it only to
stations in its own country, or in one with a third-party arrangement.

## 10. Station to station

Two RadioPost stations can send mail to each other directly by radio. No gateway, no post office
and no Internet are needed during the session. Each station proves who it is with its
credential.

![Station A calls, station B listens, mail crosses both ways, and each post office is told later](fig/direct.svg)

*Figure 27. Station to station.*

Agree on a frequency and a bandwidth first.

**The station that answers:**

1. Choose **P2P (another client's station)** and type the frequency in **Dial, MHz**.
   **Listen for P2P** tunes the radio there when it starts. If RadioPost Gateway on this station
   scans its channels, the radio stays with the scan, and callers call on one of those channels.
2. Click **Listen for P2P**. The switch stays in, its lamp lights green, and it reads
   **Listening for P2P**. The state reads *Listening*. RadioPost answers P2P calls to the callsign
   at the top of the window or to any other of yours. Rest the mouse on the switch to see the
   callsigns it answers as. While it listens, Aether runs 2300 Hz, which answers calls at 500 Hz
   too, whatever Aether's own **Bandwidth** says; it goes back when you stop listening.
   The line under the switch says where and how the station answers, as Aether reports it:
   *Listening for calls to KK4ODA on 7.103 MHz, at 2300 or 500 Hz.* With a gateway that scans,
   it names the channels: *on 7.101, 3.590 and 14.107 MHz (scanning)*. Tell this to the station
   that will call you. In amber, *Only 500 Hz
   calls are answered* means a 2300 Hz call is not answered: an external program on Aether, such as
   VarAC, chose 500 Hz for the station.
3. Leave it on. After each session, however it ended, RadioPost listens again by itself. If
   Aether goes away (it restarts, say), the lamp turns amber and the state reads *Waiting for the
   modem*. RadioPost tries again every 5 seconds and listens as soon as Aether is back.
4. To stop listening, click **Listening for P2P** again. During a session, the session goes on to
   its end, and listening stops then.

![The Station box with Listening for P2P switched on: the switch sunk in, its lamp lit green, Call greyed, and under it the line saying the station listens on 7.103 MHz at 2300 Hz and answers 500 Hz calls too](screens/client-listening.png)

*Figure 28. Listening for P2P, switched on.*

While the switch is on, **Call** and **Tuner tone** are greyed: the radio is listening. Click
**Listening for P2P** to stop listening, then call.

The line under the switch follows Aether. Pick another bandwidth or load another profile in
Aether's own window, and the line says the new bandwidths at once; an older Aether is read again
within 30 seconds.

When RadioPost starts, it asks whether to listen for P2P, so a station left listening needs one
click. **Listen for P2P** switches it on, as if you had clicked the switch: RadioPost tunes the
radio to the P2P **Dial, MHz** and listens there, or listens where the radio is when that box is
empty. **Not now**, or the Esc key, leaves it off. If you never listen, untick **Ask each time
RadioPost starts**: RadioPost then asks no more, and Setup's **When RadioPost starts** brings the
question back ([section 12](#12-setup-box-by-box)). It asks once each time it starts, not each time
the window opens again, and only when the callsign in use has a credential. A click on **Listen
for P2P** or **Call** before you answer also answers it.

![The question when RadioPost starts, over the window: Listen for P2P? Answer P2P calls to N0CALL from now on, on 7.103 MHz. The buttons Listen for P2P and Not now, and the box Ask each time RadioPost starts, ticked](screens/client-ask-listen.png)

*Figure 29. The question when RadioPost starts.*

Everything else goes on while the station listens. Write, change and delete messages as usual: a
station that calls takes what is in the outbox for it then, even a message saved a moment before.
During a session, **Write** and the buttons that change messages are greyed until it ends.
**Disconnect** on the session card ends a session you answered, as it ends one you called
([8.3](#83-during-the-session)); the station goes on listening. RadioPost renews your credential while it listens, as it does at other times
([5.4](#54-your-credential)), and a station that calls meanwhile is answered at once.

**The station that calls:**

1. Under **Station**, choose **P2P (another client's station)**. **Call** shows the last station
   you called, with that call's **Dial, MHz** and **Bandwidth**. When RadioPost starts in P2P, it
   tunes the radio to that dial, as it does a gateway's channel ([8.2](#82-tune-and-call)).
2. In **Call**, type the other station's callsign, or pick one your modem heard or you called
   before under **▾** (below).
3. In **Dial, MHz**, type the frequency you agreed, such as `7.103`. RadioPost tunes the radio
   there at once, or says which dial to set yourself, as in [8.2](#82-tune-and-call).
   **Tuner tone** keys ten seconds of carrier for your antenna tuner.
4. Choose the **Bandwidth** you agreed: **2300 Hz** or **500 Hz**. For the call, Aether moves the
   whole station to it, and back after. A station listening with RadioPost answers either.
5. Click **Call**.

A station takes only mail addressed to its own RadioPost address, the one its credential names.
A message in your **Outbox** for anyone else, such as the other operator's Gmail address, stays
there until you call a gateway. Once the other station has proved who it is, the log says so:
*"Test" does not go to KK4ODA: it is addressed to kk4oda@gmail.com. KK4ODA takes only mail to its
own RadioPost address, kk4oda@radiopost.org. The message stays in the Outbox until you call a
gateway.* The station that answers says the same of its own **Outbox**. The log file keeps the
line without the address or the subject.

When the station you call has a gateway listed under its callsign (KK4ODA's KK4ODA-1), the line
under the dial predicts the band as if the station were where that gateway is: *40 m: unlikely to
work. A call connects on about 12 % of days at 00Z. This assumes KK4ODA is where KK4ODA-1 is,
95 km away. 80 m (3.590 MHz) does better: 86 % of days.* It is amber when the band is unlikely to
work. Short paths close on the higher bands after dark: 40 m can skip right over a station 100 km
away in the evening, when 80 m still works. With no gateway listed, the line predicts where the
station's own beacon said it is, when your modem heard one in the last seven days: *This uses the
position in N2CALL's last beacon, 95 km away*. Nothing shows for a station with neither. When
nothing can be predicted, the line says only why, such as *No HF prediction: RadioPost does not
know where you are (Setup, Places and GPS).*

If the other station also runs a gateway that scans its channels, and you call on one of them, the
call keeps trying as long as the gateway's scan, so it reaches the station when the scan comes back
to that channel. The activity says *a gateway at KK4ODA's station scans 7.101 MHz: the call keeps
trying 54 s*. On a frequency the gateway does not scan, the station hears you only if its operator
stopped the scan and tuned there.

![The Station box for a station call: the callsign, the dial and the bandwidth, the band predicted unlikely to work with 80 m likely, and the dial to set by hand](screens/client-call-station.png)

*Figure 30. A station call: the band predicted, on a radio whose dial Aether cannot set.*

**The stations your modem heard.** In P2P, the number beside **▾** at the right of **Call** says
how many stations your modem heard in the last half hour. Click **▾**, or press the down arrow in
**Call**, to see them. The list groups them by where they were heard: *On 7.101 MHz, where the
radio is*, then the other dials of the same band, then the other bands. Each line gives the
callsign, the strength your station heard it at and how long ago, and under it what was heard: a
beacon, a station calling another, a session with you. A beacon from an Aether that says so tells
whether the station answers calls now, and where it is: the line gives its distance and bearing
from you. *beacon (rung 0, 400 Hz)* is what the beacon went as: Aether's are 400 Hz wide on its tone
floor whatever the station runs. *runs 2300 Hz* is the bandwidth the station runs, which its frames
state and a call to it goes in. *P2P worked Nov 12* means a session with that station came up before. Lines more than
half an hour old are faded, and those more than six hours old wait behind **Show older**. After
the stations heard come the stations you called before and have not heard lately, with the dial
and bandwidth of that call.

Click a line, or move to it with the arrows and press Enter: its callsign, the dial it was heard
on and the bandwidth it runs go in, and the radio is tuned there at once. Type in **Call** to
narrow the list to the callsigns that start with what you typed. Escape closes the list. While the
list is open it does not reorder: readings change in place, and a new station joins the end of its
group. A station shows in the list, and in the number beside **▾**, within about a second of your
modem hearing it.

The strength is what your station heard: one direction only. A beacon reads low on a strong or
fading path, so a station heard at +5 dB may be stronger. A modem hears only stations of its own
kind: Aether hears Aether stations, Mercury hears Mercury's CQ frames, and Data2G Data2G's. With
Mercury or Data2G the list fills while you listen or call; VARA lists nothing yet. Gateways are left out. A station using
one of your own callsigns is listed: it is your other station, such as the home station
beaconing as the callsign you also have at the mobile. RadioPost keeps what it heard for seven days, each station once a band, in `stations.json` in
your home folder.

Choosing **A gateway** again brings back the gateway that was in **Call**, on its channel
([8.2](#82-tune-and-call)), and choosing P2P again brings back this station. Switching tunes
nothing.

![The Station box on P2P with the list under Call open: on 7.101 MHz, N6CALL starred, a favourite, worked before; N2CALL at +8 dB 2 minutes ago, a beacon on rung 0, 400 Hz wide, that answers calls, running 2300 Hz, 95 km at 40 degrees; N5CALL-7 calling N3CALL; on 40 m at another dial N4CALL; on 80 m N7CALL, faded; then the heading of the stations called before](screens/client-called.png)

*Figure 31. The stations your modem heard, and those you called before.*

**Beacons.** **Beacon**, beside **Call**, puts your callsign on the air, addressed to nobody, so
that stations listening list you, with how well they hear you. It is a switch, as **Listen for P2P**
is: click it and it stays in, its lamp green, and RadioPost beacons every 15 minutes for four hours
at most, until you click it again. A click shows at once, even while RadioPost is still busy with
something else, and the log says it: *beacon: repeating every 15 min, four hours at most*, or
*beacon: repeating stopped*. Its lamp is amber while a beacon waits for a clear channel. The
line under **Listen for P2P** says what it does: *Beacon every 15 min · next about 3:38 PM · last
3:17 PM*.

Click **▾** beside it, or right-click either part, for its menu:

- **Send a beacon now**: one beacon, on the channel picked or where the radio is. It waits up to
  two minutes for a clear channel. While you listen it goes on the listening connection, and
  listening goes on; otherwise the Station box reads *Sending a beacon* until it has gone. The line
  under **Listen for P2P** then says what it did: *Beacon sent at 3:17 PM on 7.101 MHz*, or why it
  did not go. Another may go a minute after. For 15 seconds after a beacon goes, *Beacon sent ·
  rung 0 · 400 Hz* shows beside **Beacon**: what the modem says it went as. Aether's beacon is
  400 Hz wide on its tone floor whatever bandwidth the station runs; the 2300 Hz in *Listening for
  calls to …* is the bandwidth of the calls it answers, which the beacon states.
- **Repeat**: **Off**, **10 min**, **15 min**, **30 min** or **60 min**. An interval starts
  repeating at it; **Off** stops it.
- **Only while listening for P2P**, ticked at first: beacons go only while **Listen for P2P** is
  on, so that a station that lists you can call you. Unticked, they go whether you listen or not,
  and say that you do not answer calls.
- **Position in the beacon**: **None**, **4-char grid**, **6-char grid** or **Exact**, the
  default. The line under it says what your next beacon tells of where you are, and where that
  came from: the GPS, or a place ([Places and GPS](#places-and-gps)). A place given as a grid
  square goes as that square at most. Everyone listening hears it. With no position in use, Aether
  puts in its own Setup grid square, if it has one; with **None** it puts in nothing.
- **Next**, **Last** and **Repeats until**.

The interval counts from when your callsign was last on the air for RadioPost: a beacon, a call or
a session, so a station in use beacons less. Up to a minute is added at random, so that two
stations started together drift apart. A beacon waits while you call or are in a session; one that
cannot go within its two minutes is skipped, and the next keeps to the interval. With a RadioPost
gateway on the same Aether scanning its channels, each beacon goes on the next of them. While Aether
repeats a beacon of its own (its **Repeat**), RadioPost sends none. Repeating stops after four hours
and when the rules refuse a beacon, such as under automatic control. RadioPost does not start it
again when it restarts. A beacon on a timer is for when you are at the station: a station left
alone is under automatic control, where a beacon is allowed only in a few segments (§97.203(d)).

A beacon also says whether calls to your callsign are answered now: yes while you listen for P2P.
It needs a modem that sends beacons: Aether 0.2.0-beta.183 or later, Mercury with its busy
detector on, or Data2G 1.0 or later. VARA sends none for RadioPost yet. RadioPost keeps your choices in `beacon.json` in
your home folder.

![The Station box on P2P, listening, with Beacon pressed in and its menu open under its arrow: Send a beacon now; Repeat with 15 min chosen; Only while listening for P2P ticked; Position in the beacon with Exact chosen, saying 33.78123, −84.38765 from the GPS 4 s ago; the next beacon due in 8 minutes, the last sent at 3:17 PM on 7.101 MHz, and repeating until four hours from its start](screens/client-beacon-menu.png)

*Figure 32. Beacon's menu.*

**A station's details.** A right click on a line of the list, or Shift+F10 on the line picked,
shows what RadioPost knows of the station: how often and how strongly it was heard, on which dials
and bands, whether it answers calls, where its beacon says it is and how far away, and your P2P
sessions with it and how it heard you. **Call on 7.083 MHz** puts it in **Call** with its dial and
bandwidth. **Pin to the top** makes it a favourite: a star, first in its group. In Setup, *Sounds
and notifications* can give *A favourite station heard again after three hours* a sound; it has
none at first. RadioPost keeps your favourites in `stations.json`. **Show on the map** is there
when the station's beacon gave its position. It opens the map of the stations heard with that
station in the middle, its dot larger and ringed in blue, 2 degrees of longitude across (about
185 km at Atlanta's latitude).

![A station's details: N4CALL heard 6 times, last 25 minutes ago, a beacon at 500 Hz; at EM78, within about 100 km, 520 km at 350 degrees; its readings on 7.083 MHz at +6, +4 and +2 dB and one on 80 m at -1 dB; Call on 7.083 MHz, Pin to the top and Show on the map](screens/client-station-details.png)

*Figure 33. A station's details.*

**On the map.** When a station heard gave its position, the list's last line is **Show on the
map**: the stations on the world map, bright when heard in the last half hour and faded after, and
you in blue. **Fit** shows you and every station placed, never less than 10 degrees of longitude
across (about 925 km at Atlanta's latitude). At that width coasts and the Maidenhead squares show,
and two stations 95 km apart stand about 70 pixels apart. **+** and **−**, or the mouse wheel, zoom
about the pointer, down to about 2 km across, since a beacon can give an exact position; drag to
move. Click a station to put it in **Call**. Escape or **Close** closes the map.

![The stations heard on the map, with Fit, + and − above it: four bright dots and a faded one around the position in use in Georgia, in the Maidenhead fields EM and FM with the coast to the east, and a note that one station heard gave no position](screens/client-heard-map.png)

*Figure 34. The stations heard, on the map.*

Mail addressed to the other station's address crosses. Each side keeps a record of the session.
When you next have the Internet, a line under the Station box says how many sessions wait to be
reported: click **Send session reports**. Your post office then marks your sent mail as delivered.

**A station that also runs a gateway.** RadioPost Gateway holds the gateway's own callsign, such
as `KK4ODA-1`. A station call to a gateway RadioPost has listed is not placed: RadioPost says
*KK4ODA-1 is a gateway: it takes gateway calls, not P2P calls. For P2P, call the station's own
callsign, KK4ODA*, and the message's **Call KK4ODA** button calls that one. A gateway not listed
yet still answers the call, then hangs up and says *KK4ODA-1 is a gateway: for P2P, call the other
operator's own callsign while their client listens*. To work that operator station to station,
call their own callsign (`KK4ODA`). Their RadioPost client must be listening (**Listen for P2P**) under it, beside the
gateway on the same Aether. The gateway need not close: Aether serves both programs, each for its
own callsigns.

### 10.1 Alerts

An alert tells another station, or a group of stations, that you need them now. It is one line
of text, such as *Please call me on 146.52 now*. At the other station it sounds an alarm and
brings RadioPost's window to the front until the operator answers it.

An alert needs no call and no session. Aether sends it once, to everyone listening, as a short
broadcast: about 16 seconds on the air, and 11 for each answer. It gets through on a path too weak
for a session, and it can reach a whole group at once.

An alert goes on one dial, and only stations listening there hear it. RadioPost picks the dial
for you (section 10.3): the other station's gateway channel when it runs a listed gateway,
otherwise the circle's **watch dial**, the dial its stations agree to keep their radios on.
Every answer goes back on the dial the alert was heard on.

Only stations that share a **keyword** can alert each other. Stations that typed the same keyword
make a **circle**: a family, a net, a team. Every alert carries a short check that only that
keyword can make, so RadioPost sounds only for alerts from your circles. Anyone listening can
still read every alert: nothing is encrypted.

You need:

- Aether as your modem. VARA, ARDOP, Mercury, Data2G and packet carry no alerts.
- RadioPost open. Alerts arrive only while its window is open (or `radiopost panel` runs).
- A clock right to a few minutes. An alert more than ten minutes from your clock is not taken.

![Alerts and reports: an alert sent and answered, one heard, Send a report folded, and two circles with their checks, Family's keyword shown](screens/client-alerts.png)

*Figure 35. Alerts and reports.*

### 10.2 Set up a circle

Agree on a keyword with the others first, by voice or in person, never on the air. Four words or
more. RadioPost can make one for you.

1. Click **Alerts and reports** in the left-hand column.
2. Under **Circles**, type a **Name** for it, such as `Family`. The others may name it otherwise.
3. Type the **Keyword**, or click **Make one** and tell the others the words it shows. Capitals and
   extra spaces do not count.
4. Type the **Watch dial, MHz**, if the circle keeps one: the dial its stations keep their radios
   on, such as `7.101`. Agree on it with the keyword. You can leave it empty, and change it later
   in the circle's row.
5. Choose **When an alert arrives**: **Time-sensitive** sounds the alarm. The others are quieter
   (see [Sounds and notifications](#sounds-and-notifications)).
6. Click **Add the circle**.
7. Read the circle's **Check**, such as `9853 7abf`, to the others. The same check at every station
   means the same keyword. A different check means a typing mistake: delete it and add it again.

Short keywords can be guessed from one alert heard on the air, so RadioPost refuses one under 8
characters and warns under four words.

RadioPost keeps each circle's keyword on this computer, hidden. To tell it to someone who joins
the circle later, click **Show** in the circle's **Keyword** column: the words appear, in lower
case with single spaces, as the circle's key is made from them. **Hide** covers them again, and
they are hidden again when you leave **Alerts and reports**. Tell them by voice or in person,
never on the air.
A circle added before RadioPost kept keywords says *Not kept*. Type its keyword again under
**Circles** and click **Add the circle**: the circle keeps its name, check and settings, and its
keyword is kept from then on.

**Delete** at the end of a circle's row removes the circle from this computer, its keyword with
it. Click it, then click **Click again to delete** within four seconds. Its alerts are no longer
heard or sent here, and its alerts and reports still waiting for the modem do not go out. The
other stations keep the circle. To join it again, add it with its keyword.

**Answer by itself**, ticked, sends *heard* as soon as an alert for you arrives, or a report sent
to you alone ([10.5](#105-send-a-report)), even when nobody is at the radio. That is an automatic
transmission: untick it where your rules allow those only in some segments
([section 36](#36-the-rules)).

**Keep your radio on the watch dial.** Alerts to the whole circle go there. If your radio is on
another dial, a red line at the top of **Alerts and reports** says so. If your station also runs
RadioPost Gateway and the gateway scans, make the watch dial one of the gateway's channels:
the scan then visits it, and the red line says when a circle's watch dial is not one of them.

### 10.3 Send an alert

1. Under **Send an alert**, choose the **Circle**.
2. In **To**, type the callsign of the station to alert. Leave it empty to alert everyone in the
   circle.
3. Check the **Dial**. RadioPost offers, in this order:
   - the channels of the other station's gateway, when it runs one in your gateway list, the one
     predicted best first;
   - the circle's watch dial;
   - **Where the radio is**.
4. Type the **Message**: one line, up to 100 bytes. Plain words: anyone can read it.
5. Click **Send alert**. While it goes out the state reads *Sending an alert*; a call cannot start
   meanwhile.

RadioPost tunes the radio to the dial to send the alert, and leaves it there to hear the answers.
A modem that cannot set the radio's dial sends it where the radio is, and the log says so. If your
own RadioPost Gateway scans this radio, tuning it stops the scan, as any tuning does.

**A station whose gateway scans** visits each of its dials for only a few seconds, less than an
alert takes on the air. So when the other station's gateway scans the dial you send on, RadioPost
sends the same alert again and again until the gateway has had time to come round to that dial,
at most about a minute. It stops as soon as a *heard* comes back. An alert to the whole circle
does the same when any gateway in your list scans the watch dial.

The list shows what each alert became:

- *on the air*, then *heard* when the other station's RadioPost has it, *seen* when its operator
  has answered the alarm, and *answered* with their line. The dial it went on shows beside the
  callsigns;
- *not heard* when no *heard* came: RadioPost sent it a second time after a minute, then gave up;
- *not sent* when it could not go out, with the reason: the station was busy with a session for
  five minutes, or the modem carries no alerts.

### 10.4 When an alert arrives

For a time-sensitive circle, an alarm sounds every 20 seconds, RadioPost's window comes to the
front, and a red box shows the alert, with the dial it was heard on.

![An alert from KK4ODA in the circle Family, with Acknowledge, Call back, three quick replies and a line of your own](screens/client-alarm.png)

*Figure 36. An alert arriving.*

- **Acknowledge** stops the alarm. The other station sees *seen*.
- **Received**, **Calling you now** and **Can't now** answer with that line, and stop the alarm.
- Type a line of your own and click **Reply** to answer with it.
- **Call back** stops the alarm, puts the sender's callsign in **Call**, as a P2P call, and the
  dial the alert was heard on in **Dial, MHz**. Check it and click **Call**
  ([section 10](#10-station-to-station)).

Your answers go on the dial the alert was heard on, even minutes later. If your station's gateway
scans, the scan goes back to that dial to send them.

If several alerts wait, the oldest shows first. An alert from a circle at another level shows as
a banner instead, with its own sound. If one callsign sends more than five alerts in ten minutes,
the rest are shown quietly.

### 10.5 Send a report

A circle can also share reports by broadcast: a Position Report, a Storm Report or any form with a
position, for the circle's map, with no call. Only stations that know the circle's keyword show it.
Anyone listening can read it.

1. In **Alerts and reports**, open **Send a report**.
2. Choose the **Circle**. Leave **To** empty for everyone in it, or type one station's callsign,
   such as net control's. A station you name answers *heard* when the report arrives.
3. **Dial** is where it goes, as for an alert: the circle's watch dial, or where the radio is.
4. Choose the **Form**. Only forms with a position are offered. Fill it in as in a message
   ([7](#7-writing-a-message)). The position is filled with where your station is each time you open
   **Send a report**, and when you come back to **Alerts and reports** with it open. A position you
   typed stays; an empty box is filled again. If the GPS has no fix yet, the box stays empty: fold
   the card and open it again once the GPS has one.
5. **Send** says how often: **Once**, or **Every 10 min**, **15**, **30** or **60**.
6. Click **Send report**.

![Send a report: a Position Report to Riverside net on its watch dial, every 15 minutes, with the line that says when it goes next and Stop](screens/client-report.png)

*Figure 37. A Position Report going to a circle every 15 minutes.*

A report sent again goes only while RadioPost's window is open, and for four hours at most. Each
time, a position that was your station's own (not one you typed) is brought up to date, so the net
sees you move. The line under the button says when it goes next. **Stop** stops it, and so does
sending another report.

**A report to one station is answered.** That station's RadioPost says *heard* as soon as the report
arrives, as it does for an alert, unless **Answer by itself** is unticked there
([10.2](#102-set-up-a-circle)). The answer takes about 11 seconds on the air. When it comes,
RadioPost says so, such as *N3CALL has heard your report*, and the **Reports map** shows *heard* and
the time beside the report ([9.1](#91-reports-map)). Until then the report says *not heard yet*.
RadioPost does not send a report again because no *heard* came: send it again yourself, or send it
as mail.

**A report to everyone in the circle is not answered.** Every station's *heard* would go on the
air for each report, every 10 minutes when it repeats. To be sure such a report arrived, send it
to one station, or as mail.

Keep reports short: every 33 bytes is about five seconds more on the air with Aether. A Position
Report with its position and status is about 16 seconds. RadioPost refuses one over 512 bytes,
about 86 seconds. Reports you send and hear show on the **Reports map**
([9.1](#91-reports-map)).

## 11. Working several callsigns

One RadioPost can work several callsigns, such as your own and a club callsign. Each callsign has
its own account, its own address and its own mail.

![One computer with three callsigns, each its own account, and a shared key, address list and log](fig/callsigns.svg)

*Figure 38. Several callsigns on one computer.*

### 11.1 Add a callsign

Before you start:

- RadioPost must already work with your first callsign.
- You need RadioPost 0.1.0-beta.13 or later. If Setup has no **Add another callsign** button,
  update first.
- The computer must be on the Internet.
- Choose the new address, such as `club@radiopost.org`. Use lowercase letters, digits, dots,
  dashes or underscores before the `@`.
- Have ready the callsign exactly as licensed (no SSID), the name on that licence, and an email
  address where the post office can reach you now.

Steps:

1. Make sure the state at the top says **Idle**.
2. Click **Setup**.
3. Click **Add another callsign**, at the bottom of the first box. RadioPost switches to the new
   callsign. The list at the top reads *New callsign, not yet enrolled*.
4. If the post office's operator gave you a code for it, choose **I have a code** and enroll as
   in [section 5.1](#51-with-a-code-from-the-operator). Otherwise choose **Apply for an
   account** and apply as in [section 5.2](#52-by-applying) (Figure 7 shows this case).
5. Leave RadioPost open, with the new callsign chosen, until it says *Approved*. It only checks
   the application while that callsign is chosen.

### 11.2 Use it

- **Choose a callsign before each session**, from the list at the top of the window. A call goes
  out as the callsign shown there. **Listen for P2P** answers calls to any of your callsigns. A call
  to another than the one shown is carried by that callsign: its mail goes to that callsign's
  folders, and the log says *answering as …*.
- You can change it only while the station is idle.
- Each callsign has its own folders. The address list and the log are shared.
- Every credential renews while RadioPost is open, chosen or not.

### 11.3 Answer at an SSID

Your laptop and your station's computer can both be enrolled as `KK4ODA`. To let a listener tell
them apart, give each an SSID of its own, such as `KK4ODA-2` on the laptop and `KK4ODA-7` on the
station's computer.

1. Open **Setup**. Find the **SSIDs** box, under the enrollment box.
2. In **Also answer P2P calls at**, type the SSIDs, with commas between them: `KK4ODA-2`.
3. Click **Save**.
4. If **Listen for P2P** is on, press it twice: off, then on. The SSIDs are claimed when
   listening starts.

**Listen for P2P** then answers calls to `KK4ODA-2` as well as to `KK4ODA`, and the log says
*listening as KK4ODA, KK4ODA-2*. The session's mail goes to the folders of the callsign the SSID
belongs to.

- An SSID must belong to one of your callsigns. RadioPost refuses `N0CALL-2` if you are `KK4ODA`.
- At most eight.
- If another program on the same Aether already holds an SSID, such as RadioPost Gateway holding
  `KK4ODA-1`, the log says *KK4ODA-1 is not answered here* and the rest still answer.
- Calls you place still go out as the callsign chosen at the top.
- On the command line: `radiopost callsigns ssids KK4ODA-2`; `radiopost callsigns ssids` alone
  clears them.

### 11.4 Take one off

Choose it at the top, open **Setup**, and click **Remove this callsign**, then click again to
confirm. This only works once its folders and trash are empty. Its credential stays valid at the
post office until it runs out or is revoked. Your first callsign cannot be removed: the others
are kept inside its folder.

> **Note: if you run the post office yourself.** You approve the application from your own
> callsign:
>
> 1. In the list at the top, choose your own callsign. The **Post office** button appears.
> 2. Open **Post office**, then **Applications**, and click **Approve**. Tick **Role mailbox**
>    first if several licensed operators will share it, as with a club callsign.
> 3. Choose the new callsign again, open **Setup** and click **Check now**.
>
> If the application was refused with *it takes no applications*, turn applications on first:
> **Post office**, **Settings**, tick **Take applications for accounts**. It saves at once.
> Or skip the application: make a **New code** on the desk, and enroll the new callsign with it.

## 12. Setup, box by box

Click **Setup** at the bottom of the left-hand column.

![The Setup page: enrollment, post office, accept list and usual gateways](screens/client-setup.png)

*Figure 39. Setup.*

### Getting started

The button at the top of Setup opens **Getting started**, the four steps of
[section 5](#5-getting-an-account), even after you closed it with **Set up later**.

### Enroll with your post office

Says whom this computer is enrolled as, and until when. **Enroll again with a new code** is for a
credential that ran out or was revoked. **Add a device** makes a grant for another of your devices
([section 5.5](#55-adding-another-of-your-devices)). **Add another callsign** and **Remove this callsign** are
here too ([section 11](#11-working-several-callsigns)).

### SSIDs

**Also answer P2P calls at** lists SSIDs of your callsigns that **Listen for P2P** answers too
([section 11.3](#113-answer-at-an-ssid)). **Save** keeps them; an empty field answers at none.

### Post office

Says how RadioPost reaches your post office: *Found by its domain's DNS records* is normal.
**API** is only for a post office whose records are not published yet: type the address its
operator gave you and click **Save**. **Renew credential** renews at once.

### Copy of recent mail

![The Copy of recent mail box in Setup, the copy kept at hampost.org](screens/client-held-setup.png)

*Figure 40. Copy of recent mail.*

Your post office may have another post office keep a copy of the last seven days of your mail, at
most 50 MB, for when your own cannot be reached. Its operators choose the other post office; you
choose whether your mail is copied. Tick **Keep a copy of my recent mail at** to have it copied,
and clear it to stop: the other post office then deletes your copies the next time it asks, within
an hour.

Each message is sealed to your devices before it leaves your post office, so the other post office
keeps it without being able to read it. Only RadioPost reads the copies, on a device enrolled for
your account; a mail program does not see them.

The line under the box says how it stands: copied, waiting for the other post office's next
request, or refused because it has no more room. When your post office names no other post office,
the box is greyed and says so.

Copies of recent mail have run only in automated tests, with a stand-in mail server, and are not
yet on a live post office ([case 6](#case-6-read-your-recent-mail-at-another-post-office)).

### Accept list

Email reaches you only from the addresses and domains listed here. Writing to someone adds them.
To let a whole organisation write to you, add its domain with an `@` in front, such as
`@redcross.org`. Click **Add**. **Read** fetches the list from your post office. **Remove**
takes one off.

### Usual gateways

The gateways you name here get a copy of your waiting mail ahead of time, so you can pick it up
there while the Internet or your post office is down
([section 14](#14-when-the-internet-is-down)).

1. Tick the gateways you call most. Each one says whether it *holds copies*.
2. Tick **Skip mail I have read in a mail program** if you also read your mail on the Internet
   ([section 9.2](#92-in-a-mail-program)): mail you already read there is not offered by radio.
3. Click **Save**. Your post office keeps the setting. **Read** fetches it again.

The list needs the Internet and a gateway list ([section 8.1](#81-choose-a-gateway)).

### Places and GPS

Where your station is. The gateway list is in order of distance from it
([section 8.1](#81-choose-a-gateway)), and each call's record keeps it, on this computer only.

![Setup's Places and GPS: two places saved, the GPS read from an iPhone over TCP, and the position in use](screens/client-places.png)

*Figure 41. Places and GPS.*

The line at the top says which position is in use, and why when it is not the GPS's present fix:
*In use: the GPS, EM73tr, 2 s ago*, or *GPS silent for 6 minutes: using Home, EM73tr.*

**Places.** Type a **Name** and where the place is: a grid square such as `EM73tr`, or a latitude
and longitude such as `33.75, -84.39` (or `33.75N 84.39W`). Click **Add**. A grid square is used
by its centre, and **Set from** says so: a 6-character square is about 5 by 8 km. **Add from GPS**
saves the GPS's present fix as a place, with its height. **Add from the map** takes you to the map
on the Gateways page: click the spot, name it and save it ([section 8.1](#81-choose-a-gateway)).
The **Default** place is used when
nothing better is known. **Station** names the station profile the place uses (below). **Remove**
forgets a place. If you had typed a grid square on the Gateways page before, it is your first
place, *Home*.

**Position** chooses what is used:

- *Automatic*: the GPS while its fix is less than two minutes old. Otherwise the place you saved
  nearest the GPS's last fix, within 2 km. Otherwise the default place.
- *The GPS*: the same, but it says that the GPS gives no position when there is no GPS.
- *Always Home* (one for each place): that place, whatever the GPS says.

**GPS.** In **Read from**, choose where the position comes from, then click **Save**:

- *A serial port: USB or Bluetooth*: a GPS receiver on USB, or a Bluetooth receiver paired as a
  serial port. Pick its **Port** (click **List again** after plugging it in). Leave **Speed** on
  *Find*: RadioPost tries 4800, 9600, 38400 and 115200 baud and keeps the one that works.
- *A phone or program, over TCP*: an app that serves NMEA, such as GPS2IP on an iPhone (its
  socket mode) or Share GPS on Android. Type the phone's address and port. Over the iPhone's own
  hotspot the address is `172.20.10.1`; GPS2IP's examples use port `11123`.
- *A phone or program, over UDP*: an app that sends NMEA to this computer. Type the port it
  sends to.
- *gpsd*: on Linux, when gpsd already reads the receiver. Its port is 2947.
- *No GPS*: places only.

The line under the settings says what the GPS is doing: *reading: fix, 2 s ago*, *no fix for 30 s*
(the receiver is still finding satellites), *silent for 2 minutes*, or *not connected* and why. The
free GPS2IP Lite stops sending after four minutes; RadioPost says so and uses your places.

Your position stays on this computer. The log says only the 6-character grid square, and nothing
is sent to a post office or a gateway. The call records keep the position itself.

### Station profiles

What your station is, so that a prediction of a path need not guess. The **VHF** side is what the
terrain of a VHF path is worked out with ([8.1](#81-choose-a-gateway)), and each call's record
names the profile in use.

![Setup's Station profiles: a mobile profile and a home one, each value set or assumed](screens/client-stations.png)

*Figure 42. Station profiles.*

Each profile shows what a prediction would use at **HF** and at **VHF** and above: the power, the
antenna and its height, its gain, and the feed line's loss, and the **Noise** where it is. A value
in plain type is one you set. One in faint italics is assumed, because you left it empty: 100 W at
HF with a dipole 10 m up, 25 W at VHF with 0 dBi 5 m up (2 m in a vehicle), 1 dB and 2 dB of feed
line, a residential neighbourhood's noise.

To add one, open **Add a profile**. Give it a **Name**, and fill in what you know: **Radio**, **In
a vehicle**, then **Power, W**, **Antenna**, **Height, m**, **Gain, dBi** and **Feed line, dB** at
HF and at VHF, and **Noise** (industrial, residential, rural, remote). Leave the rest empty. Click
**Save profile**. **Edit** changes one, and **Remove** forgets it.

**Profile in use**: *Automatic* takes the profile the place in use names in its **Station**, else
the default place's, else the first. Or pick one.

### Terrain

The elevation data RadioPost judges VHF paths with ([8.1](#81-choose-a-gateway)). It is fetched only
when you ask, from the Copernicus DEM's public copy, and kept on this computer.

![Setup's Terrain: what is held, the area within 50 km being prepared at 90 m, and the notices of the data held](screens/client-terrain-setup.png)

*Figure 43. Terrain.*

The first line says what is held: tiles of a degree square, at 90 m or 30 m, their size, and the
folder. To have the terrain before you go where there is no Internet, pick how far around the place
in use (**Within** 25, 50, 100 or 150 km) and the **Data** (**90 m**, or **30 m, finer**, about nine
times the size), then click **Prepare this area**. The line under it says how many tiles and about
how many MB, at most: the sea has no tiles, and what is held is not fetched again. While tiles are
fetched, a line says which, and **Cancel** stops after the one under way. A tile that could not be
fetched is named, with why. The notices under them are what the data's licence asks to be said.
The card follows the position in use: save, choose or remove a place, or let the GPS find a fix,
and its lines change at once.

### Sounds and notifications

RadioPost plays a sound when something happens, and tells you about new mail by its sender.

![Setup's Sounds and notifications: speakers chosen, a sound for each event, quiet hours, and how mail arrives](screens/client-sounds.png)

*Figure 44. Sounds and notifications.*

**Mind the radio's sound card.** If this computer's sound goes to the radio's sound card (a
SignaLink, or the radio's own USB audio), these sounds go on the air, and with VOX they key the
radio. Choose your speakers in **Play them on**, or untick **Play sounds**.

- **Play sounds** turns every sound on or off.
- **Play them on** chooses the speakers. If the list shows no names, click **Name the devices**:
  the window opens the microphone for a moment to read them. Where the window cannot choose,
  sounds play on the system's default output.
- **Volume** sets every sound's loudness.
- The table gives each event its sound. **Play** plays it.
- **Quiet hours**: tick **From** and set the times. Then only time-sensitive alerts and mail
  sound; the rest is shown quietly.
- **Mail from anyone else** says how mail arrives from an address with no level of its own.
- **Notify me when this window is in the background** also shows the system's notification.

Every arrival has one of four **levels**:

| Level | What happens |
|---|---|
| **Silent** | Counted in its folder. No sound. |
| **Normal** | A soft sound and a note at the bottom right. |
| **Important** | Its own sound, and a banner at the top until you open it or dismiss it. |
| **Time-sensitive** | An alarm every 20 seconds until you answer it, through quiet hours too. |

A circle has its level ([section 10.2](#102-set-up-a-circle)). Mail takes its sender's level, set
in Addresses ([section 13](#13-addresses-and-the-trash)). Emergency mail arrives at least as
Important. Only an address or a group you set can reach Time-sensitive: anyone can choose
Emergency.

### When RadioPost starts

**Ask whether to listen for P2P**: ticked, RadioPost asks each time it starts whether to listen
for P2P ([section 10](#10-station-to-station)). Untick it and RadioPost starts with
**Listen for P2P** off and asks nothing. It holds for every callsign on this computer.

### Forms kept here

The forms your group made, kept on this computer for every callsign it works. RadioPost's own
forms come with the program and are not listed.

- **Import a form…** takes a form's file: the JSON a group writes its forms in, as RadioPost's own
  are written, or the file **Export** made. RadioPost checks it and says what is wrong with one
  that is not a form.
- **Export** saves a form in your **Downloads** folder, to give to another station.
- **Remove**, clicked twice, stops holding a form. Its forms then show by field number until you
  get it again.

RadioPost hands each form kept here to your post office over the Internet, once, when you import it
and then every hour until it gets through. The post office then writes your forms into email with
their labels, and gives the form to any station that asks for it.

![Setup's Forms kept here: two forms of groups' own, each with Export and Remove, and Import a form](screens/client-forms-kept.png)

*Figure 45. Forms kept here.*

### Mail as files

Your mail as email files (`.eml`), which any mail program opens: Thunderbird, Outlook, Apple Mail.
Each message is written as the email your post office would make of it, with its files and the
line RadioPost puts at the end of every email. A form is written as its text. RadioPost keeps its
own copy of every message; these files are copies, for reading elsewhere and for backups.

- **Export all mail** writes every message in your **Inbox**, **Sent** and **Outbox** to a new
  folder in **Downloads**, named *RadioPost mail* and the date, with a folder for each. Each file
  is named by the message's date and subject.
- **Import email files…** reads `.eml` files in. Mail you sent goes to **Sent**, the rest to the
  **Inbox**. A message RadioPost already holds is not read in twice: exported and imported again
  on this computer, nothing changes. A reply still answers the message it answered when that
  message is here, or is read in with it. A form comes back as its text, and the line at the end
  of every email is taken off.

To save one message, open it and click **Save as email** ([section 9](#9-reading-your-mail)).

### This device's key, Credential, Post offices trusted

These three boxes are for tests and special cases. You do not need them with a normal account:
enrolling fills them in.

- **This device's key** is this computer's public key. A test post office may ask for it.
- **Credential** takes a credential issued by hand, pasted in hexadecimal.
- **Post offices trusted** lists the post offices whose keys RadioPost trusts. A test post
  office's operator may give you a domain and key to add. A key accepted by radio without
  comparing its fingerprint is listed with *(key accepted without comparing its fingerprint)*
  ([5.6](#56-by-radio-through-a-station)).

### Updates

The version of RadioPost you are running, when it last asked for a newer release, and what it
found. It asks when it opens and every six hours. **Check for updates** asks now. When a newer
release is out, the line at the top of the window offers **Update and restart**. A copy run from a
USB stick says that it is not updated by itself, and **Check for updates** is greyed
([4.1](#41-running-from-a-usb-stick)).

### Manual and licences

- **Open the manual** opens this manual, the PDF installed with RadioPost, in your PDF viewer.
  It needs no Internet, and **Ctrl+F** searches it. The server guide, for a post office's
  operators, is in the same folder.
- **Licences** opens the folder of licences installed with RadioPost: its own (MIT or Apache 2.0
  for the programs, CC BY 4.0 for the documents) and those of the open-source parts it is built
  from. You agree to nothing to use RadioPost; the licences say what you may do when you copy or
  change it.

A copy built from the repository has none installed: both buttons open the copies on GitHub
instead.

### Problems and ideas

**Report a problem…** and **Suggest a feature…** open RadioPost's bug report or feature request
on GitHub, filled in with what you choose ([section 38](#38-reporting-a-problem)).

## 13. Addresses and the Trash

**Addresses** is your address list. Everyone you write to is added, with the name you typed before
the address. To and Cc offer it as you type. Addresses are kept in lowercase: `Ana@HamPost.org` and
`ana@hampost.org` are one entry. A list from an earlier version that held both shows them as one,
its messages counted together.

- **Find** shows the entries that match.
- Type `Name <address>` in the box and click **Add** to add one by hand.
- Click a row, or its pencil, to write to it. The trash can takes it off the list (with
  **Undo**).
- **Import contacts…** reads a contact file: a vCard (`.vcf`) from a phone, Google Contacts,
  Outlook or Apple Contacts, or a CSV export from Google, Outlook or Thunderbird. Its addresses
  join the list with their names. An address already on the list keeps its name. The file's
  groups, labels or categories become groups. RadioPost says what it added and what it left out.

**Groups** put several addresses under one name, for a net or a shelter team:

1. Under **Groups**, type the group's name, then its addresses with commas between them. The
   address list is offered as you type.
2. Click **Save**.
3. To write to it, type its name in **To** and pick it, or click its row or its pencil. Every
   address in it goes in To.

The people button changes a group; the trash can takes it away (with **Undo**), and its addresses
stay on the list. Every address in a group goes on the air, so a large group makes a long
header.

**Notify** says how mail from an address, or from anyone in a group, arrives: **Silent**,
**Normal**, **Important** or **Time-sensitive** ([Sounds and
notifications](#sounds-and-notifications)). **Default** follows Setup. An address in several
groups takes the highest of their levels, and its own if it has one.

The address list and the groups are this computer's own. Who may email you is the accept list,
in Setup.

**Trash** holds what you deleted, and says which folder each message came from.

- **Restore** puts a message back where it was.
- **Delete forever** removes it for good: click twice.
- **Empty trash** deletes everything in it for good.

Deleting is on this computer only. Your post office, gateways and other stations keep what they
hold.

### Lists

A **list** is an address at your post office whose mail goes to all its members. A group's
coordinators write to one address, and every member gets the message: an emergency coordinator's
deployment instructions, for example. Your post office's operator makes a list and names who keeps
it. A list differs from a group: it is kept at the post office, the same for everyone; its one
address goes on the air; and only its **senders** may write to it.

![Lists in Addresses: the county's ARES list, and who has the instructions sent to it](screens/client-lists.png)

*Figure 46. A list, and who has its mail.*

**Lists**, under Groups, shows the lists that name you, as your post office last gave them. Click
**Refresh** to ask it again, over the Internet. **You are** says what you are on each list:

- **member**: its mail comes to you, as any mail does.
- **sender**: you may write to it. Click its row or its pencil, or type its name in **To** and pick
  it: the list's address goes in To. A message to a list you are not a sender of is refused,
  whole, when it reaches your post office or a gateway that cannot reach it, and the log says why.
  Send it again without the list.
- **owner**: you may change it. The people button opens its **Name**, **Members**, **Senders**,
  **Owners** and **Gateways**, with commas between the addresses or callsigns. Click **Save
  changes** to send them to your post office. A list keeps at least one owner.

**Gateways** are where the list's mail waits for every member at your post office, as well as at
each member's usual gateways. Name the gateways your group's members are likely to reach. A member
who calls any of them finds the message there, even while that gateway is cut off from the
Internet. A gateway cut off from the Internet also hands a sender's new message to the members who
have called it in the last 30 days.

**Who has it**, for a sender or an owner, lists each message sent to the list in the last 30 days,
and each member's state:

- **Picked up**, with when your post office learned it.
- **Waiting**: not picked up yet. Call those members by voice.
- **Sent on: not known**: a member at another post office or at an ordinary email address. The
  message went on to them, and nothing comes back.

A member who picked the message up at a gateway cut off from the Internet shows as **Waiting**
until that gateway reports to the post office.

A message to a list says so beside its **To**. In one you sent, **Who has it** above the message
shows the same for that message alone. **Reply all** leaves the list out: you answer the sender
and the others named, not every member.

**Notify** sets how mail to a list arrives, as for an address. Set your group's list to
**Time-sensitive**, and its instructions ring even when other mail is quiet.

**By email.** A sender can also write to the list from an ordinary mail program, over the
Internet: from a phone's mail app, Gmail or Outlook, or from a mail program signed in to your post
office. Write to the list's address, from your own address as the list names it. The post office
takes the email only when it shows that it is yours: your mail provider signs it (Gmail, Outlook
and Yahoo do), or you signed in to your post office as that address. Otherwise the email comes
back, refused, with the words *is a list: only its senders may write to it, each from their own
address*. An email to a list reaches the members as a message by radio does. **Who has it** shows
it too.

### Role mailboxes you keep

A role mailbox is an account several licensed operators share, such as a shelter's or a club's.
Each operator's computer has its own credential for it, under that operator's callsign. Your post
office's operator can name you a **trustee** of one. A trustee adds and removes the role mailbox's
volunteers without asking the operator.

**Role mailboxes**, under Lists, shows each role mailbox you keep, as your post office last gave it.
It appears only to a trustee. Click **Refresh** to ask again, over the Internet. Each line is a
volunteer's callsign:

- *credential 7, until 2027-03-25*: a computer enrolled under that callsign. **Remove**, then again
  to confirm, revokes every credential of that callsign for the mailbox. That computer can no
  longer log in or call a gateway, at once.
- *code not yet used, until 2027-01-01*: a code you made that nobody has used. **Withdraw** takes it
  back.

To add a volunteer, type their callsign under **Make a code** and click it. The code appears once,
with **Copy**. Give it to the volunteer off the air, by phone or in person. They enroll with it as
any new account does ([section 5.1](#51-with-a-code-from-the-operator)), with the role mailbox's address and their
own callsign. A code lasts a week.

A trustee cannot make a code for, or remove, a callsign that operates the post office: only the
operator does that. The operator can also name or remove trustees at any time.

The same from the command line: `radiopost roles` lists them, `radiopost roles code ADDRESS CALL`
makes a code, and `radiopost roles revoke ADDRESS CALL` removes a volunteer.

Members who read their mail by email get the list's copy, from the list's address: *Maria
Alvarez via DeKalb ARES*. **Reply** answers the sender. **Reply all** in an ordinary mail program
includes the list. Unless you are one of its senders, the list refuses the reply: answer the
sender alone.

The lists come from your post office over the Internet. Without it, RadioPost uses the copy it
kept, and **Who has it** cannot ask.

## 14. When the Internet is down

RadioPost keeps mail moving when part of the Internet is gone: at your station, at a gateway, at
your post office, or everywhere at once. This section shows ten such cases, what you or an
operator do in each, and how far each has been tested. The pictures use made-up names: Ana
(N0CALL) and Ben (N3CALL) are users, N1CALL-10 and N2CALL-5 are gateways, and `north.example`
and `south.example` are post offices. A dashed orange line is radio, a solid dark line is the
Internet, and a dashed red line is the Internet cut.

Each case says how far it has been tested, in one of three ways. *On the air* means RadioPost has
done it over real radios between real stations. *Real servers* means it runs on the project's own
servers. *Automated tests* means the real programs ran together in a test, with a simulated radio
channel or a stand-in for a mail server, and no radio or live server took part.

| Case | What keeps working | Tested | What someone does first |
|---|---|---|---|
| 1 | You, with no Internet, send and receive through a gateway | On the air | Nothing |
| 2 | A gateway with no Internet serves its users | Automated tests | You name usual gateways |
| 3 | Gateways pass mail to each other by radio | Automated tests | Operators set partners and windows |
| 4 | Two stations exchange mail, with no gateway | On the air | Nothing |
| 5 | A standby server takes over the post office | Real servers (copies only) | The operator takes over by hand |
| 6 | You read recent mail at another post office | Automated tests | You opt in; both operators agree |
| 7 | The Internet comes and goes: mail waits, credentials renew | Automated tests | Nothing |
| 8 | A whole post office runs on one computer | Automated tests (Linux) | The operator sets up the station |
| 9 | You join a post office by radio | Automated tests | The operator gives a code or approves |
| 10 | Two post offices with no Internet swap mail by radio | Automated tests | Both operators set the link |

### Case 1. You have no Internet

![Ana's station, with no Internet, calls a gateway by radio; the gateway reaches the post office over the Internet](../offline/fig/case-01-no-internet.svg)

*Figure 47. Case 1: you have no Internet.*

This is how RadioPost always works. You write mail with no Internet and call a gateway by radio
([section 8](#8-calling-a-gateway)). The gateway checks your credential, takes your mail and hands
you what waits for you. Your post office sends your mail on as ordinary email.

Tested: on the air, on 80 m and 40 m, since November 2026. A gateway that has the Internet must be
in radio range; when none is, one of the next cases applies.

### Case 2. The gateway has lost the Internet

![The post office copies Ana's mail to her usual gateway ahead of time; with the Internet cut, the gateway still hands the copies over and keeps what she sends](../offline/fig/case-02-gateway-cut.svg)

*Figure 48. Case 2: the gateway has lost the Internet.*

Your post office places copies of your new mail ahead of time at the gateways you named as usual
ones. A gateway with no Internet still hands you those copies, keeps what you send, and reports it
when the Internet comes back. Mail between two of its own users is handed over at once. Name your
usual gateways before the Internet fails ([section 12](#usual-gateways)); the details are below,
in [At a gateway with no Internet](#at-a-gateway-with-no-internet), and the gateway's side is in
[section 21](#21-when-the-internet-is-down-at-the-gateway).

Tested: in automated tests only. Only mail that reached your post office before the Internet went
down is copied, and only to your usual gateways, for about seven days.

### Case 3. Gateways pass mail along by radio

![A gateway with no Internet calls its partner gateway by radio in a window; the partner has the Internet and passes the mail to the post office](../offline/fig/case-03-forwarding.svg)

*Figure 49. Case 3: gateways pass mail along by radio.*

A gateway that has had no Internet for a while calls a partner gateway that has the Internet, by
radio, in the partner's windows. It hands over the mail its users sent and collects the mail the
post office placed at the partner for them. The operators set partners and windows beforehand
([section 22](#22-partners-forwarding-by-radio)).

Tested: in automated tests only. The protocol behind it, RP-7, is still a draft, and the first
trial on the air waits until there are more gateways.

### Case 4. Station to station, with no gateway

![Ana calls Ben by his callsign; mail crosses both ways; each post office is told later](../offline/fig/case-04-station-to-station.svg)

*Figure 50. Case 4: station to station.*

Two RadioPost stations send mail straight to each other by radio, with no gateway and no Internet.
Each checks the other's credential, and each tells its post office about the session the next time
it has the Internet ([section 10](#10-station-to-station)).

Tested: on the air, on 40 m in November 2026, with an 8.4 kB message and an ICS-213 form. Both
stations must be on the same frequency at the same time, one of them listening.

### Case 5. The post office's server fails

![A standby server at another provider fetches copies of the post office every hour and takes over when the main server stops](../offline/fig/case-05-standby.svg)

*Figure 51. Case 5: a standby server takes over.*

A second server at another provider keeps a fresh copy of the post office: its files every hour,
its mailboxes every night, and the recent mail of accounts the operator chooses every hour. If the
main server stops, the operator takes over on the standby and points the post office's DNS at it.
Users and gateways change nothing: the standby has the same key, addresses and credentials. The
desk's [Standby](#standby) box looks after it.

Tested: on real servers for the copies, since 24 December 2026. A take-over has not been drilled
yet, and recent mail has been copied only from a stand-in mail server. The project's standby
cannot send email yet, because its provider blocks outgoing mail for new accounts.

### Case 6. Read your recent mail at another post office

![Ben's post office is down; his client opens the last seven days of his mail, sealed to his devices, at a second post office](../offline/fig/case-06-held-copies.svg)

*Figure 52. Case 6: recent mail at another post office.*

A second, independent post office can keep the last seven days of your mail, sealed so that only
your devices can open it. You opt in with [Copy of recent mail](#copy-of-recent-mail) in Setup.
When your own post office does not answer, the mail shows in a **Held at** folder
([When your post office is down](#when-your-post-office-is-down)).

Tested: in automated tests only, with a stand-in mail server. It is not yet installed on a live
post office. At most seven days and 50 MB, read only by the RadioPost client, and read-only.

### Case 7. The Internet comes and goes

![Over several hours the Internet goes down and comes back; mail waits at the post office and goes once when it returns](../offline/fig/case-07-intermittent.svg)

*Figure 53. Case 7: the Internet comes and goes.*

When storms or an attack take the Internet down for hours, mail waits. The post office tries each
outgoing message every 20 seconds and sends it once when the Internet returns; a message nobody
holds is given up after three days ([section 29](#29-mail-out)). Your credential lasts 90 days and
renews by itself in its last 30, over the Internet or through any gateway that has it; one that
ran out while the Internet was down still renews for 30 more days
([section 5.4](#54-your-credential)).

Tested: in automated tests only. Real outages of hours have not been run. After 120 days with no
contact, a device must enroll again.

### Case 8. A whole post office on one computer

![A station with no Internet: RadioPost Gateway runs its own post office; users join by radio or on the station's Wi-Fi](../offline/fig/case-08-off-grid-station.svg)

*Figure 54. Case 8: a whole post office on one computer.*

A club or a field station runs a post office with no Internet at all, inside RadioPost Gateway on
one computer. Users join by radio or on the station's Wi-Fi, a laptop on the Wi-Fi sends mail with
no radio, and users with no computer of their own sign in at the station's computer
([A station with no Internet](#a-station-with-no-internet)).

Tested: in automated tests only, on Linux, with a simulated radio. Not yet run on the air, on
Windows or on macOS. Mail stays among the station's users unless case 10 links it to another post
office; there is no ordinary email.

### Case 9. Join a post office by radio

![A new user's client sends a signed application by radio through a gateway; the credential and the post office's key come back in the same call](../offline/fig/case-09-enroll-by-radio.svg)

*Figure 55. Case 9: joining by radio.*

A new user with no Internet applies for an account over the air, through a station. With a code
from the operator, the credential comes back in the same call; without one, the operator decides
later. You check the post office's key against the fingerprint on the station's card
([section 5.6](#56-by-radio-through-a-station)).

Tested: in automated tests only, end to end over a simulated radio. Not yet on the air.

### Case 10. Two post offices with no Internet, linked by radio

![Two post offices with no Internet exchange mail by radio through their gateways in a window](../offline/fig/case-10-post-office-link.svg)

*Figure 56. Case 10: two post offices linked by radio.*

Two post offices that have lost the Internet, such as two stations with no Internet, exchange mail
by radio through their gateways. Mail for the other post office tries the Internet first; after 15
minutes it also goes by radio, and whichever road delivers first wins. The operators set the link
at the desk from each other's card ([Radio links](#radio-links)).

Tested: in automated tests only, with networking switched off. Built in release 0.1.0-beta.87 and
not yet installed anywhere. One hop only, and only between RadioPost users.

### At a gateway with no Internet

![Before: the post office copies your mail to your usual gateway. During: the gateway serves the copies and keeps what you send. After: it reports](fig/cutoff.svg)

*Figure 57. At a gateway with no Internet: before, during and after.*

**Before.** Name your usual gateways in Setup ([section 12](#usual-gateways)). Your post office
then copies each new message for you to them as it arrives.

**During.** Call a gateway as usual. If it cannot reach your post office, the log says so in a
notice. The gateway:

- hands you the copies it holds for you;
- keeps what you send, to pass on later;
- hands you mail from its other users at once, if it holds copies for you.

Messages you send through it stay in your outbox, tagged *queued at* that gateway. RadioPost
offers them again on later calls to other gateways, until one that reaches the Internet confirms
them. They are not offered to the same gateway while it still had no Internet at your last call.

**After.** When the gateway's Internet is back, it reports your session to your post office. Your
next call marks those messages sent.

> **Note.** A message queued for 30 days with no confirmation is tagged *may have been dropped*,
> in red. RadioPost still offers it on each call.

Held attachments cannot be asked for while the gateway has no Internet.

If the gateway is your own and runs on the computer you are at, call it over its local link, with
no radio ([Your own mail at your gateway](#your-own-mail-at-your-gateway)).

### When your post office is down

If you chose **Copy of recent mail** ([section 12](#copy-of-recent-mail)) and your post office does
not answer, a folder **Held at** *the other post office* appears in the left-hand column. It holds
the last seven days of your mail as the other post office last received it, oldest first. Click a
message to read it. RadioPost signs in there with the credential you already have; there is no
other password.

![The Held at folder, three messages kept at hampost.org while the post office does not answer](screens/client-held-folder.png)

*Figure 58. The Held at folder.*

The folder is for reading. Reply with **Write** as usual: what you send waits in the outbox, or
goes through a gateway. RadioPost looks again every five minutes. When your post office answers,
the folder goes away and your mail is where it always was; nothing from the folder is added to it.

## 15. If you run a post office

If your callsign is one of a post office's operators, RadioPost shows a **Post office** button in
the left-hand column. It opens the post office desk: applications, accounts, codes, the server's
health, its jobs, its backups and its settings. [Part 4](#part-4-the-post-office-desk) covers it,
tab by tab.

---

# Part 3. RadioPost Gateway

## 16. What a gateway does

A gateway is a station other amateurs call to send and fetch their mail. It answers each call,
checks who is calling, and passes the session to the caller's post office over the Internet. Any
licensed operator can run one.

![Two users call the gateway by radio; the gateway's computer runs RadioPost Gateway and Aether HF and reaches each caller's post office](fig/gateway.svg)

*Figure 59. A gateway station.*

A gateway is usually left answering with nobody at the radio. It is then under **automatic
control**, and the rules for that apply ([The rules](#36-the-rules)).

When the Internet is down, a gateway keeps answering. It can hold copies of its users' mail, keep
what they send, and pass it to a partner gateway by radio
([section 21](#21-when-the-internet-is-down-at-the-gateway)).

## 17. Before you set up a gateway

The gateway's computer needs:

- **An HF radio and Aether 0.2.0-beta.146 or later** (called Aether HF before 0.3.0), working
  with the radio. An FM radio beside it needs Aether 0.3.0-beta.1 or later
  ([An Aether FM radio beside the HF one](#an-aether-fm-radio-beside-the-hf-one)). A gateway can
  answer on another modem instead, such as Data2G, or on several
  ([A gateway on another modem](#a-gateway-on-another-modem),
  [More than one modem](#more-than-one-modem)).
- **Aether keying the radio itself** (Aether's Setup, step 2: CAT, serial, rigctld, FLRig, CM108
  or VOX, not *External program*). If the same computer runs RMS Trimode with Aether set to *External program*, close
  Trimode and change Aether's keying. An Aether profile for each makes the switch one click.
- **Aether's ports as they are** (8515 for RadioPost; [section 3](#3-what-you-need)).
- **An Internet connection.** The gateway only connects out, so a home router needs no change.
- **RadioPost**, the client, on the same computer, **enrolled as you** with your own code. The
  gateway registers in your name through it. With several callsigns in it, each with its own
  account and post office ([section 11](#11-working-several-callsigns)), you choose which one the
  gateway registers with. You can keep using RadioPost on another computer too, with its own code.
  RadioPost need not stay open: once registered, the gateway answers on its own
  ([The gateway on its own, and beside the client](#the-gateway-on-its-own-and-beside-the-client)).
- **RadioPost Gateway**, from the [releases page](https://github.com/KK4ODA/RadioPost/releases):
  the installer named **RadioPost Gateway** for your computer.

You do not copy the gateway's callsign into Aether. While RadioPost Gateway runs, it tells Aether
which callsign to answer, and Aether's Setup shows it greyed, such as *KK4ODA-1 · RadioPost
Gateway*. When the gateway stops, Aether's own callsign comes back.

## 18. Setting up the gateway

Open RadioPost Gateway. Until it is set up and registered, it says what is missing. For a station
with no Internet, with its own post office, see
[A station with no Internet](#a-station-with-no-internet).

![A new RadioPost Gateway: the notice says it is not set up, with Set up the gateway, Set up a station with no Internet and Restore a station from a backup](screens/gateway-first.png)

*Figure 60. RadioPost Gateway before setup.*

Click **Set up the gateway**. Setup has three steps.

![The gateway's Setup page: the gateway and what its country's rules let it do, its registration with two channels, and post offices](screens/gateway-setup.png)

*Figure 61. Setting up the gateway.*

### Step 1. The gateway

1. **Callsign**: yours with an SSID, such as `KK4ODA-1`. Callers call this.
2. **Modem**: leave `ws://127.0.0.1:8515/v1`, where Aether listens on the same computer. For a
   gateway on another modem, give the modem's own port with its name in front, such as
   `data2g://127.0.0.1:8300` ([A gateway on another modem](#a-gateway-on-another-modem)). For Aether on another computer,
   give its address, such as `ws://barn-pi:8515/v1`, and Aether's token in **Token**, which shows
   under it ([35](#35-radiopost-and-aether-hf)). Left empty, **Token** keeps the one kept.
3. **More modems**: leave it empty, unless the gateway is to answer on other modems too
   ([More than one modem](#more-than-one-modem)).
4. **Country**: where the gateway operates, in two letters, such as `US` or `GB`. As you type,
   the list offers the countries RadioPost has a rules file for. The box **What this gateway may
   do**, under the form, reads that country's file and says whom the gateway may hand mail from
   the Internet to, and in which segments it may answer and forward with nobody at the radio.
   A file not yet checked by a local amateur says *Draft: not yet checked by a local ham*: the
   gateway follows it all the same, so read the regulator's text before you rely on it. A
   country with no file is in safe mode: the gateway hands no mail from the Internet over the
   air and runs nothing on its own. The files are the ones Aether HF checks its transmissions
   against ([36](#36-the-rules)).
5. Leave **The modem does not check the band rules: I do** clear while Aether is the only modem:
   Aether checks them. With more modems, tick it.
6. Keep **Answer calls when the app opens** ticked for a gateway left on its own. **Start with the
   computer** (in the app only) makes the computer start RadioPost Gateway when you sign in; it
   takes effect at once, with no need to save.
7. Keep **Report its status to its post office, for anyone to see** ticked, unless you would
   rather not. Callers then see whether the gateway is on the air (see *Its status* in
   [section 19](#19-running-the-gateway)).
8. Tick **Hold copies of users' mail, for when the Internet is down** if the computer has room to
   spare. Set how many **Users**, how many **Days** a copy is kept, and the **Largest message**
   kept with its text.
9. Click **Save**. The gateway makes its key, shown under the form.

If you change the copies setting later, register again (step 2) so your post office knows.

### Step 2. Registration

The gateway registers with a post office as one of your accounts in the RadioPost client on this
computer. That post office lists the gateway for its users, and the gateway's credential names
that account's address. A gateway is registered with one post office at a time.

1. **RadioPost app's home**: the folder where the client keeps its keys and credentials. Leave it.
2. **Account**: the client's accounts, each callsign and address with its post office in brackets,
   such as *KK4ODA · facundo@radiopost.org (radiopost.org)*. It starts on the one the client has
   chosen. Pick the one the gateway registers with. The line under it says, before you click,
   where the gateway will be registered and as whom, and the button names the post office:
   **Register with radiopost.org**.
3. Under **Channels**, add each dial frequency where callers will find the gateway, in MHz, upper
   sideband, with the **Modem** callers use there and its **Bandwidth** (for Aether, 500 or
   2300 Hz). On an FM radio the frequency is the channel's, and the bandwidth the channel's width:
   **Modem** **Aether FM** for Aether's FM air, with 12.5 or 25 kHz, such as *145.530 MHz, FM,
   Aether FM, 12.5 kHz*. Aether FM is in beta from Aether 0.3.0-beta.1, and an FM channel needs
   its width: callers' programs refuse one without it
   ([An Aether FM radio beside the HF one](#an-aether-fm-radio-beside-the-hf-one)).
   **Add a channel** adds a row. **Station** opens to say how the gateway transmits and receives
   there: **Power, W**, the **Antenna** (vertical, dipole, yagi, j-pole, collinear, loop, nvis,
   whip or other), its **Height, m** above the ground, its **Gain, dBi**, and for a beam where it
   **Points to**, in degrees from true north. Each is optional. Callers' programs use them to work
   out a VHF link budget each way, and say which values they assumed. The button shows what you
   gave, such as *100 W, dipole, 12 m*, and opens the fields in a row under the channel.
4. Tick **Scan these channels** to listen on all of them with one radio. Aether moves the radio
   over them, a while on each, the first being home. It never leaves a channel while a call is
   arriving or a session is up. This needs Aether 0.2.0-beta.162 or later, a radio Aether can tune
   (CAT, rigctld or FLRig), and two to four dials among Aether's channels. FM channels are never
   scanned. Mercury and Data2G on
   the same radio may list the same dials
   ([Scanning with more than one modem](#scanning-with-more-than-one-modem)). The gateway's
   record then says how long a caller's call must keep trying to find it; the gateway adds that,
   registering again from this computer, the first time it scans. Each channel runs at the
   **Bandwidth** listed with it, so a busy 40 m channel can be *7.0990 MHz, Aether HF, 500 Hz*
   beside 2300 Hz channels on 80 and 20 m. Nothing wider than a channel's bandwidth goes out on it,
   answers to 2300 Hz callers included. When the scan ends, Aether goes back to its own bandwidth.
   This needs Aether 0.3.0-beta.47 and RadioPost Gateway 0.1.0-beta.95 or later. An older Aether
   runs every channel at its own bandwidth, and the log says *the channels scanned are registered
   at different bandwidths, and this modem scans every one at its own*. Aether then refuses a
   channel where its own bandwidth breaks the rules, such as 7.0990 MHz at 2300 Hz.

   When you register, the gateway asks Aether's rules about each channel to scan, at the
   bandwidth it will run there, and lists under **Scan these channels**, in a box titled
   **Check these channels**, each one they refuse. A line names the channel and Aether's reason,
   the dials of that band where the bandwidth is allowed, and another bandwidth Aether runs that
   would be allowed on the same dial, such as *7.099 MHz at 2300 Hz: the modem's rules refuse
   it (TX BLOCKED: automatic station using a 2520 Hz emission outside the §97.221(b) segments).
   On this band at 2300 Hz the dial may be from 7.0999 to 7.1021 MHz. At 500 Hz this dial
   is allowed: register its channel at 500 Hz to scan it that way.* The channels are saved and
   registered all the same: correct the channel and register again, or Aether refuses the scan
   when the gateway starts. The gateway must be stopped to register, so it opens a short
   connection to Aether of its own; with Aether not running, the box says the channels were not
   checked. The check needs Aether 0.3.0-beta.50 or later (an older Aether is checked only when
   the scan starts, and the box says so). A modem that checks no rules, such as Mercury alone
   with **The modem does not check the band rules: I do** clear, is judged by the gateway itself: the box names a
   channel outside the segments where an unattended station may answer. The command line's
   `radiopost-gateway scan` prints the same lines as warnings.
5. **Grid** and **Place** help callers choose a gateway near them. **Hours** says when it answers:
   `always`, or in words such as `1800-0200 UTC`. It is the whole gateway's, every channel and
   modem alike: a gateway cannot keep its FM channel open at other hours than its HF ones. **Listening times, UTC** says the same for
   callers' programs, so they can tell whether the gateway listens now: each day's times such as
   `18:00-02:00`, several with commas. Leave it empty if the gateway listens always. Left as
   `always`, **Hours** then says the same times in words.
6. **Site** says where the antennas are, for callers' programs that judge a VHF path over the
   terrain: **Latitude** and **Longitude** in degrees (west is negative), and **Antenna height,
   m** above the ground. Give as many decimal places as you are content to publish: two are about
   a kilometre, four about 11 m. The site must be in the **Grid** square; if it is not, the gateway
   says which square it is in and does not register. Leave it empty to publish only the grid
   square: a caller's program then cannot check the terrain.
7. Click **Register with …**.

List only channels the gateway listens on: the ones it scans, or the one its radio sits on. A
caller on any other channel is never answered.

Your post office lists the gateway for its users and gives it a credential for 90 days. The
gateway renews it by itself in its last month, while it answers, and in the 30 days after it runs
out, should the Internet have been down. If renewing keeps failing, the log says why, and the
**Registration** box turns red two weeks before it runs out: register again the same way.

Once registered, the top of step 2 says where: *KK4ODA-1 is registered with radiopost.org's post
office (https://po.radiopost.org/rp/v1), from KK4ODA · facundo@radiopost.org.* The form keeps the
channels, grid, place and hours you registered, so registering again changes only what you change.

A post office's operator can also issue the gateway's credential by other means. Paste it under
**A credential issued by other means** and click **Keep credential**.

#### Unregistering, or moving to another post office

**Unregister**, beside the line that says where the gateway is registered, takes it off that post
office. Stop the gateway first, then click **Unregister**, and again to confirm. Logged in as the
account it was registered from, the gateway asks its post office to withdraw it:

- the post office takes it off its list of gateways, so its users no longer see it;
- it revokes the gateway's credential, so the gateway can no longer log in there;
- it stops placing copies of users' mail at the gateway, and the gateway drops the copies it
  holds. The mail itself stays in the users' mailboxes.

The form keeps your channels, grid and place, for registering again.

**To move the gateway** to another post office, such as from radiopost.org to your own: click
**Unregister**, pick the other account under **Account**, and click **Register with …**. While
the gateway is registered, registering it with another account's post office is refused: the
line under **Account** turns red and says to unregister first.

The gateway refuses to unregister while sessions it carried with the Internet down still wait to
be reported (**Held**): they hold users' mail. Start it with the Internet up, let it report them,
then unregister. A post office that does not take withdrawals yet keeps the gateway on its list:
the gateway says so and keeps its registration. Ask that post office's operators to remove it
([Gateways registered here](#gateways-registered-here)), then click **Unregister** again.

### Step 3. Post offices (optional)

The gateway finds each user's post office on the Internet by itself. Name one here only while its
records are not published yet: its **Domain** and its **API address** (`https://…/rp/v1`).

### A gateway on another modem

A gateway can answer on a modem other than Aether, such as Data2G, with no Aether at all.
**Modem** names the modem by its own port, with its name in front, such as
`data2g://127.0.0.1:8300`, and the gateway runs the modem's adapter itself
([The modems' addresses](#the-modems-addresses)). These steps set up a gateway on Data2G 1.0 or
later, on Windows. Data2G 0.x does not hear 1.x on the air, so callers need 1.0 or later too.

1. **Install Data2G** from [Data2G's releases](https://github.com/arodland/Data2G/releases)
   (`data2g-…-windows-x64-setup.exe`, which installs to `C:\Program Files\Data2G`). In December
   2026 1.0 is a pre-release, **v1.0.0-beta1**, listed below **v0.6.1**, which GitHub marks
   *Latest*.
2. **Set it up in its window**, `data2g-gui`, from the Start Menu, as
   [Data2G's User's Guide](https://github.com/arodland/Data2G/blob/master/docs/user-guide.md)
   says (its section 4). Under **Settings...**: the gateway's callsign; the radio's sound card for
   **Input** and **Output**; the radio's model under **Rig**, its CAT port under **Device**, and
   **PTT** *CAT*. **Test PTT** keys the radio for half a second. Leave the **Ports** as they are,
   8300 and 8100, unless Aether runs on this computer too. Set the **Output volume** as the guide
   says, save, and close the window.
3. **Start Data2G** without a window, in PowerShell, and leave it open:

   ```
   & 'C:\Program Files\Data2G\data2g-host.exe'
   ```

4. **The gateway's Setup, step 1.** Put `data2g://127.0.0.1:8300` in **Modem**, Data2G's command
   port, and leave **More modems** empty. Tick **The modem does not check the band rules: I do**:
   Data2G checks none, and without the tick the gateway does not use it. Click **Save**.
5. **Step 2.** Under **Channels**, list the dial the radio stays on, with **Modem** set to
   **Data2G** and the **Bandwidth** callers should call at: 500, 1200 or 2300 Hz. Leave **Scan
   these channels** clear: only Aether scans. Click **Register with …**.
6. **Start.** The log says *listening as KK4ODA-1 on data2g://127.0.0.1:8300*.

Keep the radio on a dial where an unattended station may send Data2G's signal, such as 7.101 MHz,
whose 3 kHz above the dial lie inside 40 m's automatic-control segment
([The rules](#36-the-rules)). The gateway cannot tune the radio or scan through Data2G. Data2G
identifies the station by itself, with a short ID burst at the end of each session. A gateway on
Data2G alone carried a user's mail both ways on the bench, two Data2G 1.0.0-beta1 joined by
pipes; not yet on the air.

A gateway on Mercury alone is set up the same way: rigctld and Mercury as in steps 2, 3, 5 and 6
of [Aether and Mercury on one radio](#aether-and-mercury-on-one-radio), and
`mercury://127.0.0.1:8400` in **Modem**.

### More than one modem

A gateway can answer on several modems, one session at a time:

| The gateway answers on | Radios | How |
|---|---|---|
| Aether | One | Steps 1 and 2 above |
| Data2G, or Mercury | One | [A gateway on another modem](#a-gateway-on-another-modem) |
| Aether and Mercury | One | [Aether and Mercury on one radio](#aether-and-mercury-on-one-radio) |
| Aether and Data2G | One | Its steps 1 to 4, then [Data2G as well](#data2g-as-well) |
| Aether, Mercury and Data2G | One | [Aether, Mercury and Data2G on one radio](#aether-mercury-and-data2g-on-one-radio) |
| Aether on HF and packet on VHF | Two | [A modem on a second radio](#a-modem-on-a-second-radio) |

The first modem goes in **Modem**, and the others in **More modems**, one a line, each named as
[The modems' addresses](#the-modems-addresses) says.

- The gateway carries **one session at a time**. While a session runs on one modem, the others do
  not answer. A call another modem answered just before is ended once the session is over.
- Calls to partners ([section 22](#22-partners-forwarding-by-radio)) go on the first modem.
- Only Aether checks the band rules. The gateway uses another modem only with **The modem does
  not check the band rules: I do** ticked, and that modem's transmissions are yours to keep within
  the rules ([The rules](#36-the-rules)).
- Only Aether scans. Mercury and Data2G on its radio answer on whichever dial the scan is on, and
  the gateway holds the scan while one of their calls arrives or is carried
  ([Scanning with more than one modem](#scanning-with-more-than-one-modem)).

The KK4ODA-1 gateway first answered on Aether and Mercury at once, on one radio, on 27 November
2026 (7.101 MHz, 2300 Hz), and carried a mobile's mail over each. A report from your gateway is
welcome.

#### The modems' addresses

The gateway reaches each modem through an adapter, which speaks to the modem in the modem's own
commands. It runs the adapter itself when **Modem** or **More modems** names the modem's own port
with the modem's name in front:

| Address, with each modem's own port | Modem |
|---|---|
| `ws://127.0.0.1:8515/v1` | Aether HF |
| `mercury://127.0.0.1:8300` | Mercury, by its control port; its data port is the next |
| `data2g://127.0.0.1:8300` | Data2G 1.0 or later, by its command port; its data port is the next |
| `vara-hf://127.0.0.1:8300` | VARA HF, by its command port; its data port is the next |
| `vara-fm://127.0.0.1:8300` | VARA FM, as VARA HF |
| `ardop://127.0.0.1:8515` | ARDOP (ardopcf), by its command port |
| `ax25://127.0.0.1:8000` | A packet TNC's AGWPE port, such as Dire Wolf's; `ax25://127.0.0.1:8000/1` for the TNC's second radio port |

An adapter the gateway runs is part of the gateway: it is updated when the gateway is updated, and
there is nothing more to start. This needs RadioPost Gateway 0.1.0-beta.52 or later. Some of these
modems' own ports are Aether's: 8300 and 8301 are Aether's external programs port, 8100 its KISS
port and 8515 its control port. Run such a modem on other ports, and give those.

Each adapter is also a program in the tools archive: `radiopost-mercury`, `radiopost-vara`
(`--fm` for VARA FM, `--data2g` for Data2G), `radiopost-ardop` and `radiopost-packet`. It waits at
`127.0.0.1:8600` unless given `--listen`, and that address goes in **Modem** or **More modems**.
An adapter program is updated only by `.\radiopost.exe update` in its folder
([section 4](#4-installing-radiopost)). Use one when the gateway and the client on one computer
share a Mercury or a Data2G: the program serves one of them at a time, where an adapter inside
each would take the modem from the other.

#### Aether and Mercury on one radio

![The gateway's computer: RadioPost Gateway reaches Aether directly and Mercury through the adapter it runs itself; both modems key the radio through rigctld and share its sound card](fig/two-modems.svg)

*Figure 62. Aether and Mercury on one radio.*

Both modems hear the radio's receive audio all the time, and only one transmits at a time. Only
one program can hold the radio's CAT port, so both key the radio through rigctld, Hamlib's radio
server, which serves several programs at once.

The steps set up an FTDX10 on Windows, its CAT on COM6 at 38400 baud. Use your own radio's model,
port and rate. The commands go in PowerShell. The gateway is off the air from step 1 to step 9.

1. **Free the radio's CAT port.** In RadioPost Gateway, click **Stop** and close it. Close Aether
   too: keyed over CAT, it holds the port.
2. **Get Hamlib.** Download the newest `hamlib-w64-….zip` from
   [Hamlib's releases](https://github.com/Hamlib/Hamlib/releases) and unzip it to `C:\Hamlib`.
   Its programs are in `C:\Hamlib\bin`. Open PowerShell there and find your radio's model number:

   ```
   .\rigctld.exe -l | Select-String FTDX
   ```

   The FTDX10's line starts `1042  Yaesu  FTDX-10`. Aether's Setup, step 2, shows the CAT port and
   rate Aether used.
3. **Start rigctld**, and leave its window open:

   ```
   .\rigctld.exe -m 1042 -r COM6 -s 38400 -T 127.0.0.1
   ```

   `-T 127.0.0.1` keeps rigctld to this computer. To check it, open a second PowerShell window in
   the same folder and ask for the dial:

   ```
   .\rigctl.exe -m 2 -r 127.0.0.1:4532 f
   ```

   It prints the dial in hertz, such as `7101000`. Model 2 is Hamlib's network client: it talks to
   rigctld, not to the radio.
4. **Point Aether at rigctld.** Open Aether. In its Setup, step 2, set **Radio control** to
   **rigctld**, at `127.0.0.1:4532`, and save
   ([Aether's manual](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#step-2-radio-interface)).
   **Dial** then reads *Aether, through rigctld*, and Aether's header shows the dial. On the
   Session tab, under **Keying and drive**, **Key 1 s** keys the radio for one second with no
   audio.
5. **Install Mercury** from [Mercury's releases](https://github.com/Rhizomatica/mercury/releases)
   (`Mercury_HF_Modem_Setup.exe`), the release your callers run: Mercury 1.9.27 connects only to
   1.9.27, and 1.9.25 and 1.9.26 only to each other (RP-4 §9.6). A caller on another release is
   answered and never connected, and its Mercury logs that the versions do not connect. Open
   PowerShell in its folder, `C:\Program Files\MercuryHF`, and run Mercury from there: it reads
   its settings from `mercury.ini` in the folder it starts in.
   Use `mercury.exe`, the program without a window; `mercury-ui.exe` is the one with a window.
   List the sound cards:

   ```
   .\mercury.exe -z
   ```

   Each card has a name and an ID: the playback cards first, then the capture cards. Note the two
   IDs of the radio's card, such as `FTDX10 (USB AUDIO  CODEC)`. The capture ID starts `{0.0.1.`
   and the playback ID `{0.0.0.`. Then test Mercury's keying through rigctld:

   ```
   .\mercury.exe -R 2 -A 127.0.0.1:4532 -Q
   ```

   The radio transmits for one second, with no audio, and Mercury says *PTT OFF. Test complete.*
6. **Start Mercury** on its own ports, keyed through rigctld, on the radio's card. Leave its window
   open:

   ```
   .\mercury.exe -p 8400 -b 8410 -R 2 -A 127.0.0.1:4532 -i 'CAPTURE-ID' -o 'PLAYBACK-ID'
   ```

   - `-p 8400`: Mercury's control port; its data port is 8401. Its own, 8300 and 8301, are
     Aether's external programs port.
   - `-b 8410`: its broadcast port. Its own, 8100, is Aether's KISS port.
   - `-R 2 -A 127.0.0.1:4532`: key the radio through rigctld. Without them Mercury keys nothing,
     and the gateway does not either: Mercury would play its audio with the radio not
     transmitting.
   - `-i` and `-o`: the capture and playback IDs from step 5, such as
     `'{0.0.1.00000000}.{a99eb1c1-90c3-4555-a8b8-416f79b14b47}'`. Keep the single quotes:
     without them PowerShell reads the braces as code.

   Mercury names the card it opened, both ways, and says *Listening on TCP port 8400* and *8401*.
   Its `mercury.ini` also opens a feed for Mercury's own window on port 10000, to any network. If
   Windows Defender Firewall asks about Mercury, click **Cancel**: Mercury's ports take any
   connection without a password, and programs on this computer still reach them.

   Check that Aether's waterfall still moves: the two programs now share the radio's card. If it
   stopped, Mercury took the card for itself; stop Mercury and do not go on.

   Set Mercury's transmit level as its own documentation says. Aether's level does not change it.
7. **The gateway's Setup, step 1.** Open RadioPost Gateway and click **Setup**. Put
   `mercury://127.0.0.1:8400` in **More modems**: Mercury's control port, with its name in front.
   The gateway runs Mercury's adapter itself. Mercury serves one program at a time: while the
   gateway holds it, no other program reaches Mercury. Tick **The modem does not check the band
   rules: I do**: Mercury neither checks them nor says where the radio's dial is, and without the
   tick the gateway leaves it unused (the log says *mercury://127.0.0.1:8400 will not be used:
   …*). Aether still
   checks its own transmissions. Mercury's are yours: keep the radio on a dial where an unattended
   station may send Mercury's signal. On 7.101 MHz it stays within 3 kHz above the dial, inside
   40 m's automatic-control segment, 7.100 to 7.105 MHz. Click **Save**. The gateway says
   *Saved. Register again so the post office knows.*
8. **Step 2, the registration.** Clear **Scan these channels** for now: scan once Mercury answers
   ([Scanning with more than one modem](#scanning-with-more-than-one-modem)). Under **Channels**, keep only the
   dial the radio stays on, with **Modem** set to **Aether HF**, and remove the others: without a scan the
   gateway listens nowhere else. Click **Add a channel** and give the same dial, **Modem**
   set to **Mercury**, and the **Bandwidth** callers should call at: 500, 2300 or 2750 Hz. Click
   **Register with …**.

   A gateway that scanned gives up its other channels for this first test.
9. **Start.** Click **Start**. The log says:

   - *listening as KK4ODA-1 on ws://127.0.0.1:8515/v1 and mercury://127.0.0.1:8400*;
   - *registration updated, since what it listens on changed: …*, when the gateway scanned before;
   - *also listening on mercury://127.0.0.1:8400*: Mercury answers.

   The last line is the check. The **Modem** box names both modems as Setup has them, whether or
   not they answer. *waiting for mercury://127.0.0.1:8400: …* means Mercury is not running. The
   gateway tries again every 5 seconds, so start Mercury and leave the gateway running.

After each Mercury session the gateway's Mercury adapter identifies the station with Mercury's CQ frame, which
carries the callsign in Mercury's own signal. Mercury sends no Morse identifier.

On Linux, a sound card that one program opens directly (Mercury's `plughw:…`) is closed to the
other: put both behind PulseAudio or PipeWire (Mercury's `-x pulse`). This has not been tried with
Aether yet.

#### Starting them with Windows

rigctld starts before Mercury, which needs it when it starts. Aether and RadioPost Gateway can
start in any order. Aether reaches rigctld only when it needs the radio, and the gateway tries
Mercury again every 5 seconds.

A file in Windows' Startup folder starts them at each login: rigctld and Mercury, then Aether and
RadioPost Gateway. Open it in Notepad:

```
notepad "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Startup\gateway-helpers.bat"
```

Let Notepad create it, paste this in with your radio's numbers and Mercury's card IDs, and save:

```bat
@echo off
rem The gateway's programs in order. A program already running is left alone,
rem so running the file again starts only what is missing.

call :running rigctld.exe || start "rigctld" /min C:\Hamlib\bin\rigctld.exe -m 1042 -r COM6 -s 38400 -T 127.0.0.1
timeout /t 3 /nobreak >nul
call :running mercury.exe || start "Mercury" /min /d "C:\Program Files\MercuryHF" "C:\Program Files\MercuryHF\mercury.exe" -p 8400 -b 8410 -R 2 -A 127.0.0.1:4532 -i "CAPTURE-ID" -o "PLAYBACK-ID"
timeout /t 5 /nobreak >nul
call :running aether-hf.exe || start "" "%LOCALAPPDATA%\Aether HF\aether-hf.exe"
timeout /t 10 /nobreak >nul

rem RadioPost Gateway's program is the one in its folder that is not the uninstaller.
set "GATEWAY="
for %%F in ("%LOCALAPPDATA%\RadioPost Gateway\*.exe") do if /i not "%%~nxF"=="uninstall.exe" set "GATEWAY=%%~nxF"
if not defined GATEWAY (
  echo No RadioPost Gateway program found in "%LOCALAPPDATA%\RadioPost Gateway".
  pause
  exit /b 1
)
call :running "%GATEWAY%" || start "" "%LOCALAPPDATA%\RadioPost Gateway\%GATEWAY%"
exit /b 0

rem Whether a program of this name is running.
:running
tasklist /fo csv /nh /fi "imagename eq %~1" | find /i "%~1" >nul
exit /b
```

Here the IDs go in double quotes. `/d` starts Mercury in its own folder, so it reads `mercury.ini`
and writes its log there. Each line first asks Windows whether the program is already running
(`call :running`) and starts it only if not. Keep **Answer calls when the app opens** ticked in the
gateway's Setup, step 1, so that the gateway answers without a click. The file starts RadioPost
Gateway itself: take out any shortcut to it from the Startup folder, or two would start.

To try the file without restarting the computer:

1. Close the two PowerShell windows: rigctld and Mercury. A program started by hand counts as
   running, and the file would leave it in its window.
2. Double-click `gateway-helpers.bat` in the Startup folder. Two minimized windows appear on the
   taskbar. Aether and the gateway, already open, are left alone.
3. The gateway's log says *the adapter of mercury://127.0.0.1:8400 went away …* and *waiting for
   mercury://127.0.0.1:8400: …*, then *also listening on mercury://127.0.0.1:8400* once Mercury is
   back.
4. In Aether, click **Key 1 s** again: the radio keys, so Aether found rigctld again.

Run the file again whenever one of them has stopped: it starts that one and nothing else.

#### Data2G as well

Data2G can answer beside Aether on the same radio, and beside Mercury too, keyed through the same
rigctld. Set up rigctld and Aether first: steps 1 to 4 of
[Aether and Mercury on one radio](#aether-and-mercury-on-one-radio), and steps 5 to 7 as well for
Mercury. The steps go on from there. Data2G 0.x does not hear 1.x on the air, so use Data2G 1.0
or later, and give callers the same.

1. **Install Data2G** from [Data2G's releases](https://github.com/arodland/Data2G/releases)
   (`data2g-…-windows-x64-setup.exe`, which installs to `C:\Program Files\Data2G`). In December
   2026 1.0 is a pre-release, **v1.0.0-beta1**, listed below **v0.6.1**, which GitHub marks
   *Latest*.
2. **Set it up in its window**, `data2g-gui`, from the Start Menu. Under **Settings...**:

   - Station: the gateway's callsign. Under **Ports**, **VARA command port** 8500 and **KISS
     port** 8510. Its own, 8300, 8301 and 8100, are Aether's.
   - Rig: **Radio interface** *Sound card + Hamlib*; **Input** and **Output** the radio's card, as
     for Mercury; **Rig** *Hamlib NET rigctl* (model 2) with **Device** empty, which is rigctld at
     `127.0.0.1:4532`; **PTT** *CAT*. **Test PTT** keys the radio for half a second.

   Save, and check that Aether's waterfall still moves: the programs now share the radio's card.
   Set Data2G's **Output volume** as its User's Guide says. Close the window: the next step runs
   Data2G without one, and only one Data2G runs at a time.
3. **Start Data2G** without a window. In PowerShell:

   ```
   & 'C:\Program Files\Data2G\data2g-host.exe' --command-port 8500 --kiss-port 8510
   ```

   It reads the settings saved in step 2; the two ports given here take the place of the saved
   ones. Without them, a Data2G whose saved ports are still its own, 8300, finds Aether there and
   stops at once. Leave its window open.
4. **The gateway's Setup.** Click **Stop**, then **Setup**. Add `data2g://127.0.0.1:8500` to
   **More modems**, Data2G's command port, on a line of its own (under Mercury's, when the gateway
   has it). The gateway runs Data2G's adapter itself. Tick **The modem does not check the band
   rules: I do**: Data2G checks none. Click **Save**. In step 2, click **Add a channel** and give
   the same dial, **Modem** set to **Data2G**, and the **Bandwidth** callers should call at: 500,
   1200 or 2300 Hz. Click **Register with …**, then **Start**. The log says *also listening on
   data2g://127.0.0.1:8500*.

Data2G identifies the station by itself: a short ID burst at the end of each session, and every
ten minutes of a long one. Its Settings, Station, **CW ID** adds Morse to it. After a session the
gateway's Data2G adapter waits for that burst before it lets Data2G call or beacon, so the two do
not key at once.

To start Data2G with Windows, add this line to `gateway-helpers.bat`
([Starting them with Windows](#starting-them-with-windows)), just before Aether's line. A gateway
without Mercury leaves out Mercury's line and the wait after it.

```bat
call :running data2g-host.exe || start "Data2G" /min "C:\Program Files\Data2G\data2g-host.exe" --command-port 8500 --kiss-port 8510
```

The adapter passed RadioPost's adapter checks on two Data2G 1.0.0-beta1 joined by pipes, and a
gateway answering on three modems carried a user's mail both ways over Data2G, on the bench. Three modems on one radio and one sound card have not
been tried on the air yet. A report from your gateway is welcome.

#### Aether, Mercury and Data2G on one radio

![The gateway's computer: RadioPost Gateway reaches Aether directly, and Mercury and Data2G through the adapters it runs itself; all three modems key the radio through rigctld and share its sound card](fig/three-modems.svg)

*Figure 63. Aether, Mercury and Data2G on one radio.*

These steps put the two sections above together, in order, for a gateway that answers on all three
modems. They set up an FTDX10 on Windows, its CAT on COM6 at 38400 baud: use your own radio's
model, port and rate. The commands go in PowerShell, each program in a window of its own, left
open. The gateway is off the air from step 1 to step 14.
[Aether and Mercury on one radio](#aether-and-mercury-on-one-radio) says more about steps 1 to 6,
and [Data2G as well](#data2g-as-well) about steps 7 to 9.

Each program has ports of its own:

| Program | Its ports |
|---|---|
| Aether | 8515, its control port; 8300 and 8301, its external programs port; 8100, its KISS port |
| rigctld | 4532 |
| Mercury | 8400 and 8401; 8410, its broadcasts |
| Data2G | 8500 and 8501; 8510, its KISS port |

Two things to have first:

- **RadioPost Gateway 0.1.0-beta.52 or later**, which runs Mercury's and Data2G's adapters
  itself. With an older one, run the adapter programs instead
  ([The modems' addresses](#the-modems-addresses)).
- **Data2G 1.0.** In December 2026 it is a pre-release. On
  [Data2G's releases](https://github.com/arodland/Data2G/releases) it is **v1.0.0-beta1**, marked
  *Pre-release*, below **v0.6.1**, which GitHub marks *Latest*. Take 1.0, not 0.6.1: Data2G 0.x
  does not hear 1.x on the air.

1. **Free the radio's CAT port.** In RadioPost Gateway, click **Stop** and close it. Close Aether
   too.
2. **Find the radio's model number** in Hamlib, unzipped to `C:\Hamlib`. In `C:\Hamlib\bin`:

   ```
   .\rigctld.exe -l | Select-String FTDX
   ```

   The FTDX10's line starts `1042`.
3. **Start rigctld:**

   ```
   .\rigctld.exe -m 1042 -r COM6 -s 38400 -T 127.0.0.1
   ```

   In a second window in the same folder, this prints the dial in hertz, such as `7101000`:

   ```
   .\rigctl.exe -m 2 -r 127.0.0.1:4532 f
   ```

4. **Point Aether at rigctld.** Open Aether. In its Setup, step 2, set **Radio control** to
   **rigctld**, at `127.0.0.1:4532`, and save. On the Session tab, under **Keying and drive**,
   **Key 1 s** keys the radio for one second.
5. **Install Mercury**, then, in `C:\Program Files\MercuryHF`, list the sound cards:

   ```
   .\mercury.exe -z
   ```

   Note the radio card's capture ID, which starts `{0.0.1.`, and its playback ID, which starts
   `{0.0.0.`. Then test Mercury's keying: the radio transmits for one second.

   ```
   .\mercury.exe -R 2 -A 127.0.0.1:4532 -Q
   ```

6. **Start Mercury**, the IDs in single quotes:

   ```
   .\mercury.exe -p 8400 -b 8410 -R 2 -A 127.0.0.1:4532 -i 'CAPTURE-ID' -o 'PLAYBACK-ID'
   ```

   If Windows Defender Firewall asks about Mercury, click **Cancel**. Aether's waterfall must
   still move. If it stopped, Mercury took the sound card for itself: stop Mercury and go no
   further.
7. **Install Data2G 1.0**: `data2g-1.0.0-beta1-windows-x64-setup.exe`, or a later 1.x.
8. **Set Data2G up** in `data2g-gui`, under **Settings...**:

   - Station: the gateway's callsign. Under **Ports**, **VARA command port** 8500 and **KISS
     port** 8510.
   - Rig: **Radio interface** *Sound card + Hamlib*; **Input** and **Output** the radio's card;
     **Rig** *Hamlib NET rigctl* with **Device** empty; **PTT** *CAT*. **Test PTT** keys the
     radio for half a second.

   Save. Aether's waterfall must still move. Set the **Output volume** as Data2G's User's Guide
   says, then close the window: only one Data2G runs at a time.
9. **Start Data2G** without a window, on the ports of step 8:

    ```
    & 'C:\Program Files\Data2G\data2g-host.exe' --command-port 8500 --kiss-port 8510
    ```

    Without the two ports, a Data2G that saved its own, 8300, finds Aether there and stops.

10. **The gateway's Setup, step 1.** Open RadioPost Gateway and click **Setup**. Leave **Modem**
    on Aether. In **More modems**, put `mercury://127.0.0.1:8400`, and `data2g://127.0.0.1:8500`
    on the next line: each modem's own port, with its name in front. The gateway runs their
    adapters itself. Tick **The modem does not check the band rules: I do**. Click **Save**.
11. **Step 2.** Clear **Scan these channels** for now: scan once all three answer (below). Under
    **Channels**, keep only the dial the radio stays on, such as 7.101 MHz, with **Modem** set to
    **Aether HF**.
12. Click **Add a channel** twice, both times on the same dial: one with **Modem** set to
    **Mercury** and a **Bandwidth** of 500, 2300 or 2750 Hz, one with **Modem** set to **Data2G**
    and a **Bandwidth** of 500, 1200 or 2300 Hz.
13. Click **Register with …**.
14. **Start.** The log says:

    - *listening as KK4ODA-1 on ws://127.0.0.1:8515/v1 and mercury://127.0.0.1:8400 and
      data2g://127.0.0.1:8500*;
    - *also listening on mercury://127.0.0.1:8400*: Mercury answers;
    - *also listening on data2g://127.0.0.1:8500*: Data2G answers.

    *waiting for data2g://127.0.0.1:8500: …* means that Data2G is not running. Start it and leave
    the gateway running: it tries again every 5 seconds.

To start all five at each login, rigctld, Mercury, Data2G, Aether and RadioPost Gateway, put them
in `gateway-helpers.bat` in Windows' Startup folder
([Starting them with Windows](#starting-them-with-windows)), in this order, with your radio's
numbers and Mercury's card IDs (in double quotes here):

```bat
@echo off
rem The gateway's programs in order. A program already running is left alone,
rem so running the file again starts only what is missing.

call :running rigctld.exe || start "rigctld" /min C:\Hamlib\bin\rigctld.exe -m 1042 -r COM6 -s 38400 -T 127.0.0.1
timeout /t 3 /nobreak >nul
call :running mercury.exe || start "Mercury" /min /d "C:\Program Files\MercuryHF" "C:\Program Files\MercuryHF\mercury.exe" -p 8400 -b 8410 -R 2 -A 127.0.0.1:4532 -i "CAPTURE-ID" -o "PLAYBACK-ID"
timeout /t 5 /nobreak >nul
call :running data2g-host.exe || start "Data2G" /min "C:\Program Files\Data2G\data2g-host.exe" --command-port 8500 --kiss-port 8510
call :running aether-hf.exe || start "" "%LOCALAPPDATA%\Aether HF\aether-hf.exe"
timeout /t 10 /nobreak >nul

rem RadioPost Gateway's program is the one in its folder that is not the uninstaller.
set "GATEWAY="
for %%F in ("%LOCALAPPDATA%\RadioPost Gateway\*.exe") do if /i not "%%~nxF"=="uninstall.exe" set "GATEWAY=%%~nxF"
if not defined GATEWAY (
  echo No RadioPost Gateway program found in "%LOCALAPPDATA%\RadioPost Gateway".
  pause
  exit /b 1
)
call :running "%GATEWAY%" || start "" "%LOCALAPPDATA%\RadioPost Gateway\%GATEWAY%"
exit /b 0

rem Whether a program of this name is running.
:running
tasklist /fo csv /nh /fi "imagename eq %~1" | find /i "%~1" >nul
exit /b
```

A program already running is left alone, so a double-click on the file starts only what is
missing. With **Answer calls when the app opens** ticked, the gateway answers once it opens.

Before the gateway goes on the air:

- **The band rules.** Aether checks its own transmissions. Mercury's and Data2G's are yours. On
  7.101 MHz all three stay within 3 kHz above the dial, inside 40 m's automatic-control segment,
  7.100 to 7.105 MHz ([The rules](#36-the-rules)).
- **The client on the same radio.** Stop the gateway before calling from the RadioPost client on
  this radio. The gateway quiets its other modems during its own sessions only, so Mercury or
  Data2G could answer a call while the client's is under way
  ([The gateway on its own, and beside the client](#the-gateway-on-its-own-and-beside-the-client)).
- **Identification.** Aether identifies the station itself, the gateway's Mercury adapter with
  Mercury's CQ frame after each session, and Data2G with its own ID burst.

KK4ODA-1 listened on all three modems on one radio on 5 December 2026. Aether and Mercury had
carried mail on the air before; Data2G has carried mail on the bench only.

#### Scanning with more than one modem

Aether scans the radio for the gateway, and Mercury and Data2G answer on whichever dial it is on.
Aether hears none of their frames, so the gateway keeps the radio still for them:

- When Mercury or Data2G starts to answer a call, its adapter says so first, and the gateway stops
  the scan with the radio left on that dial and its other modems quiet. The log says *the scan
  holds on 7.101 MHz: a call may be arriving on data2g://127.0.0.1:8500*. A call one of them answers
  without saying so first holds it too: *the scan holds on 7.101 MHz: N1CALL called on
  mercury://127.0.0.1:8400*.
- Data2G says a call is arriving a second or more after it heard it, and the scan may have moved
  the radio meanwhile. When that word comes within a second of a move, the gateway holds the scan
  on the dial the radio just left and puts the radio back there. The log says *the radio goes
  back to 3.590 MHz, where the call was heard: the scan had just moved it to 7.101 MHz*. RadioPost
  Gateway 0.1.0-beta.52 and earlier left the radio on the new dial, and the call was lost.
- When the call comes to nothing, or its session is over, the gateway scans again 15 seconds
  later, so a caller's next try is still heard there. The log says *scanning again: 7.101, 3.590
  MHz*.
- Aether 0.2.0-beta.191 and later also keep the radio where it is while the radio says it is
  transmitting for another program, and for 10 seconds after, when Aether keys the radio by CAT,
  rigctld or FLRig. That covers the moment before the gateway has stopped the scan, and the way
  back to the first dial.

This needs Aether 0.2.0-beta.191 or later, which can stop its scan with the radio left where it
is; an older Aether takes the radio back to the first dial. It also needs RadioPost Gateway
0.1.0-beta.50 or later, and adapter programs of that release or later where the gateway uses them:
an older adapter does not say a call is arriving, and the log then says *127.0.0.1:8601 does not say when a call is arriving (RP-4 §5): the scan holds only
once it has answered one*. Once all three modems answer:

1. **Step 2.** Under **Channels**, give each dial to be scanned once with **Modem** set to
   **Aether HF**, the first the home dial. Give the same dials again for **Mercury** and for
   **Data2G**, with their bandwidths, wherever they should answer. Every dial must be one where an
   unattended station may send all three signals ([The rules](#36-the-rules)).
2. Tick **Scan these channels**. The gateway scans the dials of Aether's channels, each once.
3. Click **Register with …**. The record gives every channel on a scanned dial how long a call
   must keep trying, whatever its modem.
4. **Start.** The log says *scanning 2 channels, 7.101, 3.590 MHz: a call must keep trying 49 s
   to find the gateway*, with your dials and time.

A caller on Aether or Data2G keeps trying that long: Data2G's adapter asks Data2G for more tries,
up to 21. Mercury cannot be asked, and a client calling on it says that the call may end before
the gateway comes round to the channel. A caller on Mercury does best on the home dial.

#### A modem on a second radio

A modem with a radio of its own shares nothing: it has its own keying and its own sound card. For
packet on VHF, run Dire Wolf on the VHF radio, then put `ax25://127.0.0.1:8000`, Dire Wolf's
AGWPE port, in **More modems** and tick **The modem does not check the band rules: I
do**, as for Mercury. In step 2, add its channel with **Modem** set to **Packet**: on FM the frequency is
the channel's, and the bandwidth its width, 12500 or 25000 Hz. While one radio carries a session,
the other does not answer.

#### An Aether FM radio beside the HF one

Aether 0.3.0-beta.1 and later run an FM radio beside the HF one, each with its own modem and
window. Aether's own manual says how to add it
([Radios](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#radios)). Then:

1. **Aether.** Add the FM radio with **+ Add a radio** in Aether's Setup, step 2, and set it up in
   its own window. Its modem listens on port 8525, the first radio added; the next on 8535, and
   so on. Leave its **External programs** and **KISS programs** off.
2. **Step 1.** Leave the HF radio in **Modem** (`ws://127.0.0.1:8515/v1`). Put
   `ws://127.0.0.1:8525/v1` in **More modems**. Leave **The modem does not check the band rules:
   I do** clear: both are Aether, and Aether checks the rules on each. Click **Save**.
3. **Step 2.** Add the FM channel: its frequency, **Modem** **Aether FM**, and **Bandwidth** 12.5 kHz
   (25 kHz for a wide channel), such as *145.530 MHz, Aether FM, 12.5 kHz*. The width is required.
   **Scan these channels** never includes it: the FM radio stays on its channel, and only the HF
   radio scans. Click **Register with …** again.

**Hours** cover both radios. The gateway carries one session at a time: while the FM radio carries
one, the HF radio does not answer, and the other way round.

### Updates

Below the steps, **Updates** says which RadioPost Gateway you are running, when it last asked for
a newer release, and what it found. **Check for updates** asks now.

Below it, **Manual and licences** opens this manual and the licences installed with RadioPost
Gateway, as in the client ([Manual and licences](#manual-and-licences)).

## 19. Running the gateway

Click **Start**, at the top. The gateway claims its callsign at Aether and listens.

![The RadioPost Gateway window with numbered marks on its parts](screens/gateway-window.png)

*Figure 64. The RadioPost Gateway window.*

1. **The gateway's callsign**, and the account it is registered under. To its left, beside
   *RadioPost Gateway*, is the version you are running.
2. **What it is doing** (the table below).
3. **Start** and **Stop**.
4. **Setup**. Settings change only while the gateway is stopped.
5. **Modem**: where it reaches Aether and any more modems, as Setup has them, and since when it
   listens. Whether another modem answers is in the log: *also listening on
   mercury://127.0.0.1:8400*. A gateway
   that scans adds *Scanning 3 channels, now on 7.101 MHz. A caller must keep trying for 40 s to
   reach the gateway.*, or why it is not scanning.
6. **Post offices**: whether each post office let the gateway log in at the last check. It checks
   every ten minutes while it answers. **Check now** checks at once.
7. **Registration**: the gateway's credential and when it runs out (red two weeks ahead). Under
   it, what the gateway last told its post office about being on the air, and when.
8. **Held**: copies placed ahead and sessions waiting to be reported
   ([section 21](#21-when-the-internet-is-down-at-the-gateway)).
9. **Refused**: callers you refuse ([section 20](#20-refusing-a-caller)).
10. **Partners**: gateways this one forwards to by radio
    ([section 22](#22-partners-forwarding-by-radio)).
11. **Sessions**: each session carried, newest first: who called, the account, the radio's
    **Frequency** when the call was heard or placed, the **Modem** that carried it with the link's
    bandwidth (the modem's whole name and version in its tooltip), how long, the messages sent
    and picked up, and how it ended (**Result**, in the table below). A gateway with more than
    one modem, or one that scans, tells its channels apart here. A dash means the modem did not
    say, or the session was kept by a version before 0.1.0-beta.76.
12. **The log**: what the gateway does, with the time.

| The badge says | Means |
|---|---|
| Stopped | Not answering. |
| Waiting for the modem | Aether is not running, is restarting (saving Aether's Setup restarts it), or cannot be reached. The gateway tries every five seconds. |
| Listening | It holds its callsign at Aether and answers calls. |
| Not answering here | The modem does not check the band rules, and the radio is outside the segments where an unattended station may answer. The gateway answers again once the radio is back inside one. With Aether's rules on, you do not see this. |
| TX disabled | In white on red. The radio is outside the segments where an unattended station may answer, so the gateway only receives. **Modem** says *Only receiving: the rules check keeps the modem from transmitting here: …*. Turn the radio to the gateway's channel. |
| Scan refused | In red. Aether's rules check refused a channel of the scan, such as 7.1022 MHz outside the segments. The red line under **Modem** names the channel and why. The gateway still answers where the radio is now. Correct the channel in **Registration** and click **Stop** and **Start**. |
| Session | A user's session is under way. |

**Result** is green for a session that was done, amber for one cut short, red for one that
failed, and plain when you ended it. Point at it to read more: the modem's reason for a lost link,
or the code a refusal carried. Whatever did not cross is offered again on the station's next call.

The border above the log moves, as in the client: drag it up or down, or press **Tab** until its
blue line shows and use the arrow keys (10 pixels a press, 50 with **Shift**). A double click puts
it back. RadioPost Gateway keeps the height for the next time it starts, and the log stops 160
pixels under the top bar.

| Result | Means |
|---|---|
| Completed | The caller hung up with the session done. For a call to a partner, the gateway hung up once its session was over; the tooltip says what it forwarded. |
| Cut short | A station hung up before the session was done, or with a message part sent. |
| Link lost | The modem lost the link, usually a fade: Aether's link timeout. |
| Timed out | Nothing was heard for five minutes, so the gateway hung up. |
| Refused by you | The caller is on your **Refused** list ([section 20](#20-refusing-a-caller)). |
| Refused: … | The gateway refused the caller: its credential, for example, is missing or invalid. |
| Refused: it sent text, not RadioPost | A chat program, or another mail system's, called the gateway's callsign and typed text. The gateway reads no RadioPost in it. |
| Post office unreachable | The caller's post office did not answer. The caller was told. |
| Post office not found | The gateway could not find the caller's post office. |
| Post office refused: … | The caller's post office refused the session: its credential expired, for example. |
| Error from caller: … | The caller ended the session with an error, such as a credential of this gateway it did not accept. |
| Disconnected by you | You clicked **Disconnect**. |
| Aborted by you | You clicked **Abort**. |
| Call stopped by you | You clicked **Stop calling** on a call to a partner. |
| Gateway stopped | You clicked **Stop**, or closed the window, during the session. |
| Modem error | The gateway lost its connection to the modem. |
| No answer | A call to a partner: no link came up. |
| Call failed | A call to a partner: the modem said why it failed. |
| Ended | Kept by RadioPost Gateway 0.1.0-beta.40 or earlier, which did not say whether a session was done. |

While a session runs, a box shows who called, the account, since when, and the messages so far.

![The window during a session, with the Session under way box and its Disconnect button](screens/gateway-session.png)

*Figure 65. A session at the gateway.*

**Ending one session.** The box has a button that ends this session only. The gateway goes on
answering:

- **Disconnect**: Aether sends what it already holds, then ends the link. The caller hears it end.
- **Abort** takes Disconnect's place once you have clicked it. Click it when Disconnect takes too
  long on a weak path: the link ends at once.
- **Stop calling**, while the gateway calls a partner ([section 22](#22-partners-forwarding-by-radio)):
  the call stops at once.

Nothing is lost. What did not cross is offered again on the station's next call, and a message
sent in part goes on from where it stopped. **Sessions** says *Disconnected by you*, *Aborted by
you* or *Call stopped by you*.

**Stopping and closing.** **Stop** ends a session under way and lets Aether go: the gateway stops
answering. Closing the window stops the gateway too. If it is answering, it asks first and says
what closing stops.

**Its status, for anyone to see.** Unless you untick **Report its status to its post office, for
anyone to see** in Setup, the gateway tells its post office whether it is on the air. The post
office publishes it, and radiopost.org's gateway directory shows it beside the gateway. It says:

- what the gateway is doing: **Listening**, in a **Session**, **Waiting for the modem**, or
  **Stopped**;
- which of its registered channels it listens on now;
- what keeps it from working fully: a modem that does not answer, the radio outside the segments
  where it may answer, or settings it cannot run with;
- the hour in which its last session ended, such as *in the hour from 14:00*.

It never says who called or what was carried. The gateway tells its post office when something
changes, and every five minutes otherwise, while the app is open, started or stopped. Closing the
app tells it the gateway stopped. A gateway not heard from for 15 minutes shows as *Not heard
from*. **Registration** says what was last reported, and when. Untick the box and save, and what
the gateway reported is withdrawn: its post office publishes nothing for it.

**Left on its own.** With **Answer calls when the app opens** ticked, the gateway answers as soon
as it opens. To open it when you sign in, tick **Start with the computer** in Setup. RadioPost then
adds itself to what the system starts at sign-in (on Windows the current user's start-up list, on
macOS a launch agent, on Linux your desktop's startup applications); untick it to take it out. For
a computer nobody signs in to, set it to sign in by itself (the off-grid guide says how).

A gateway with Mercury or Data2G on the same radio starts it from `gateway-helpers.bat` instead
([Starting them with Windows](#starting-them-with-windows)), after the programs it needs.

**Arranging the windows.** RadioPost Gateway, the RadioPost client and Aether each open where you
left them. One layout for one screen: the gateway on the left, full height; Aether in **Compact**
at the top right; the RadioPost client under Aether.

**Updates.** A line at the top says when a newer release is out. The gateway asks when it opens and
every six hours; **Check for updates**, at the foot of **Setup**, asks now. **Update and restart** stops the gateway, installs the update and starts it again,
answering as before.

### The gateway on its own, and beside the client

RadioPost Gateway runs on its own. The client is needed on the gateway's computer, enrolled as
you, to register the gateway. After that it need not be open: the gateway answers, renews its
credential, and updates its registration when its scan changes, by itself. It reads the client's
folder for that, so leave the client installed.

The client and the gateway can run together on one computer and one Aether. The gateway answers
calls to its callsign, such as `KK4ODA-1`, and the client to yours, such as `KK4ODA`, while it
listens for P2P ([section 10](#10-station-to-station)). Aether serves both programs, each for its
own callsigns, and carries one session at a time.

- To call this gateway from the client on the same computer, type its callsign and click
  **Call**: the client calls it over the local link, with no radio
  ([Your own mail at your gateway](#your-own-mail-at-your-gateway)).
- To call another gateway from the client, pick its channel and call, as in
  [8.2](#82-tune-and-call). Picking a channel tunes the radio. On a gateway that scans, that ends
  the scan, and the gateway does not start it again by itself (*When a scan stops*, below).
- The gateway keeps its other modems quiet only during its own sessions. With more modems on the
  same radio, such as Mercury or Data2G, stop the gateway before you call from the client, or a
  call another modem answers can key the radio over your session. For the same reason, do not
  listen for P2P on such a radio while the gateway runs.

### When a scan stops

If you tune the radio yourself, in Aether, at the radio or with **Stop** on Aether's scan line, the
scan stops and the radio stays where you put it. Aether also ends a scan when fewer than two of its
channels are left that the radio will take. The gateway says so in its log and on **Modem**, and
does not start the scan again by itself: you moved the radio for a reason. Click **Stop** and
**Start** to scan again.

A radio that answers nothing at all, because rigctld has closed or the radio is off, does not end
the scan from Aether 0.2.0-beta.193 on. Aether keeps the channels and waits, its scan line says
**radio not answering**, and the scan goes on by itself when the radio answers again. The
gateway's log says nothing of it, since what it listens on has not changed; Aether's log does. While
the radio answers nothing, no modem on it can transmit. If rigctld has closed, run
`gateway-helpers.bat` again ([Starting them with Windows](#starting-them-with-windows)): it starts
rigctld and nothing else. An older Aether ended the scan, leaving the gateway on one channel until
**Stop** and **Start**. A call to a partner ([section 22](#22-partners-forwarding-by-radio))
stops the scan for the call and starts it again after.

When a scan ends, the gateway updates its registration to the one channel the radio stays on, so
your post office stops offering callers the others and a call that waits for a scan. Its log says
*listening on 7.101 MHz only, until the scan runs again*, then *registration updated*. When the
scan runs again, it lists all its channels again. If the radio is on none of them, the log asks
you to register the gateway with the channel it listens on. An update keeps the gateway's
credential. A post office older than RadioPost 0.1.0-beta.48 takes no updates, so the gateway
registers again there, and each time the post office issues one more credential. If the post
office no longer lists the gateway (its operators removed it), the log says so, and the gateway
does not register again by itself.

## 20. Refusing a caller

Refuse a station that misuses the gateway, such as one sending mail the rules do not allow on the
air. The operator who learns of it must stop it.

1. In the **Refused** box, click **Show**.
2. In the first box, type the caller:
   - an address, such as `ana@example.org`, refuses that account;
   - a callsign without an SSID, such as `N3CALL`, refuses every SSID of it;
   - a callsign with an SSID, such as `N3CALL-5`, refuses that station only.
3. In the second box, write why, for yourself. The caller never sees it.
4. Click **Refuse**.

It applies from the caller's next call, whether the gateway is answering or not. The caller is
told only that this gateway's operator does not carry its sessions. The Sessions list shows such
a call as *refused*. **Carry again** takes a caller off the list.

## 21. When the Internet is down at the gateway

**Copies placed ahead.** With **Hold copies** ticked (Setup, step 1) and the gateway registered,
the post offices of users who name this gateway as usual copy their waiting mail here as it
arrives. A message up to the size you set is kept with its text; a larger one is only listed. A
copy goes when its user picks the message up, here or anywhere, or after the days you set.

**A session with no Internet.** When a caller's post office cannot be reached, the gateway answers on
its own and tells the caller so:

- it checks the caller itself, with the post office's keys and list of revoked credentials, which
  it keeps while it has the Internet. A caller from a post office it never reached is refused;
- it hands the caller the copies it holds for them;
- it keeps what the caller sends, written to disk before it tells the caller it has it;
- mail between two of its own users is handed over at once, at the other's next call.

**When the Internet is back,** the gateway reports each session to the caller's post office,
oldest first. It tries every minute. A session refused by the post office is dropped, and the log
says why. One not reported in 30 days is dropped too.

A gateway with no Internet has served its users only in automated tests so far
([case 2](#case-2-the-gateway-has-lost-the-internet)).

The **Held** box shows it all. **Show** lists each copy (whose, from whom, until when, never the
text), each session waiting to be reported with its last try, and the last reports.

![The Partners, Callers refused and Copies placed ahead panels, opened](screens/gateway-held.png)

*Figure 66. What the gateway holds, its partners and the callers it refuses.*

### Your own mail at your gateway

Your own mail is held at your gateway like anyone's: only with **Hold copies** ticked, and only if
your account names this gateway among its usual gateways ([section 12](#usual-gateways)). Tick
both before the Internet fails.

You cannot call your own gateway by radio from the same station: the client and the gateway share
one radio, and a radio does not hear itself. So the gateway also listens on a **local link**, a
connection inside this computer with no radio. The RadioPost client on the same computer finds
it by itself.

1. In the client, choose **Gateway**, and type or pick your gateway's callsign, such as
   `KK4ODA-1`.
2. The line under the call box says *KK4ODA-1 runs on this computer: Call reaches it over the local
   link, with no radio*. The channel list goes away, and the radio is not tuned.
3. Click **Call**.

It is an ordinary session, as on the air, so everything in
[section 14](#14-when-the-internet-is-down) holds. The gateway checks your credential. It hands
you the copies it holds and any mail its other users left for you. It keeps what you send. When
the Internet is back, it reports the session, and your post office marks the mail picked up.

The gateway's log says *the RadioPost app on this computer reaches KK4ODA-1 on the local link
(127.0.0.1:8622), with no radio* when it starts answering. It needs:

- the gateway answering, with its modem (Aether) open: the local link opens after it;
- the client and the gateway on the same computer. Port 8622 listens on this computer only, and
  nothing on it goes on the air.

The **Held** box still shows only who each copy is for, from whom and until when. A copy's text
reaches you only through a session, which keeps the record your post office needs.

### A station with no Internet

RadioPost Gateway can run a station's own post office on the same computer, for a place with no
Internet: a field site, a shelter, a club station without the Internet for days. You make your
users' codes and approve their applications in the gateway's window, and mail between them stays
at the station.

A station with no Internet has run only in automated tests, on Linux, with a simulated radio. It
has not yet run on the air, on Windows or on macOS
([case 8](#case-8-a-whole-post-office-on-one-computer)).

Set it up on a gateway that is not set up yet:

1. Open RadioPost Gateway. Beside **Set up the gateway**, click **Set up a station with no
   Internet**.
2. Fill in the four parts:
   - **1. You**: **Your callsign**, **Your name** and **Your address**, the part before the `@`.
   - **2. Your post office**: **Post office's name**, shaped like a domain, such as
     `field.n0call.org`. Users' addresses end in it. With no Internet any such name works; one
     under a domain you own avoids a clash later. **This computer's name** is the name users'
     computers reach this one by, `radiopost-station.local` unless you change it. Users'
     credentials name it, so it cannot change once they have enrolled.
   - **3. The station**: **Gateway's callsign** (yours with an SSID, such as `N0CALL-10`),
     **Country** and **Grid**.
   - **4. The radio**: **Modem**, Aether's address as for any gateway. Tick **The modem does not
     check the band rules: I do** only if that is so.

   As you type your callsign, RadioPost suggests the rest from it; change what you like.
3. Click **Make the station**. RadioPost makes the post office, registers the gateway with it and
   starts answering.
4. *The station is made* shows your own code, once. Enroll your account now, in the RadioPost app
   on this computer: Setup, **Enroll with your post office**, **I have a code**. Type the
   **Address**, **Callsign** and **Code** shown, and the **Post office (if not in DNS)** line in
   the app's box of that name. Check that the app shows the same **Fingerprint**. Then click
   **Done**.

The post office listens on port 8770 of this computer, on every network it is on. With a name
ending in `.local`, the station announces itself on those networks, and a user's computer there
finds it under **A station near me** ([section 5.7](#57-a-station-near-me)), with nothing to set
up. With another name, a user's computer reaches it only once that name is in its hosts file with
this computer's address on the station's network: the off-grid guide
(`docs/user/offline-post-office.md`) gives the steps on Windows, macOS and Linux. Two stations on
one network need different names.

**Mail with no radio, over the station's Wi-Fi.** The gateway's local link also listens on port
8623 of every network this computer is on, while the station runs. A user's laptop on the
station's network, enrolled at its post office, calls the station's gateway there with no radio:
in the RadioPost app the user picks **Gateway** and types the gateway's callsign, and the line
under the call box says *N0CALL-10 is the station on this network: Call reaches it over the
station's Wi-Fi, with no radio*. **Call** then carries an ordinary session, as on the air: the
gateway checks the user's credential, hands over their mail and takes what they send. One laptop
at a time; a second is told the station is busy. The gateway's log says *the local link answers on
the network at port 8623* when it opens. On Windows, when asked whether RadioPost Gateway may use
networks, allow **Private** networks only, as for the post office. Anyone on the Wi-Fi can reach
the link, as anyone in range can call by radio, but mail moves only with a credential this post
office issued: the Wi-Fi's password is what keeps strangers off it.

**The Users box** appears among the gateway's boxes once the station is made, with how many accounts,
codes and applications there are. **Show** opens it:

- **A new user**: type the user's name, callsign and the part of the address before the `@`, and
  click **Make a code**. A card shows the address, callsign, code, the post office's address and its
  fingerprint, with a blank line to write the station's Wi-Fi on. **Print** prints the card alone.
  The code works once, and is shown only on this card.
- **Applications waiting**: users who applied from the app, on the station's network or by radio
  ([section 5.6](#56-by-radio-through-a-station)). **Approve** those you know; **Decline** the rest.
  An approved user's app, left open, takes its credential within a minute
  ([section 5.2](#52-by-applying)).
- **Accounts**: each account and each device enrolled in it, with its credential's end. **Revoke**,
  once you confirm, stops a device at once, for example a lost laptop. The gateway's own credential is listed under
  your account; it has no **Revoke**.
- **Codes not yet used**: whose, and until when. A code's text is not shown again.
- **Backups**: a copy of the whole station, its post office, accounts and mail included, written
  once a day to a folder you choose. Put the folder on a USB stick or a second disk, so the copy
  survives the computer. Type the folder as a whole path (such as `D:\RadioPost backups`), a
  passphrase of 12 characters or more twice, and click **Save**. **Back up now** writes one at
  once. The line above says when the last backup went, its size and where; or, if it failed, why
  (a stick taken out, for example), and it is tried again every hour. The folder keeps the newest
  seven, named `radiopost-station-<callsign>-<date>.rpbackup`; nothing else in it is touched.
  Each backup is sealed with the passphrase: write the passphrase down and keep it with the stick,
  since without it a backup cannot be read. The passphrase stays on this computer for the daily
  backup and is never shown again.

**Restoring a station.** On a new computer, or after the old one's disk failed, install RadioPost
Gateway and open it. Beside **Set up the gateway**, click **Restore a station from a backup**,
choose the `.rpbackup` file and type its passphrase, then click **Restore**. The station comes back
as it was when the backup was made: the same post office and fingerprint, the same accounts and
mail. Users enrolled before then reach it as before, once **This computer's name** points to the
new computer on their computers. Set the **Backups** folder and passphrase again: they are not in
the backup. A gateway that is set up already cannot be restored over.

When you make the station, **Start the station when this computer starts** (in the app only) is
ticked: the computer then starts RadioPost Gateway when you sign in, and it answers, so the station
comes back by itself after a power cut. It is Setup's **Start with the computer**.

**Users reading their mail at the station's computer.** A user with no computer of their own can
read their mail in the RadioPost app on the station's computer. First, in the app's Setup, turn on
**Share this computer**: click **Share this computer…**, type a passcode for each callsign on this
computer, twice (six characters at least), and click **Share this computer**. From then on the app
opens on *Who is using RadioPost?*: each person clicks their own account and types its passcode,
the operator included. Signed in, the app shows that account only, with no list of callsigns at
the top. **Sign out** at the top hands the computer to the next person; ten minutes with nothing
clicked or typed signs out by itself.

To add a user, make a code for them in the **Users** box as for anyone else. Then, at the station's
computer, click **Add a user here** (on *Who is using RadioPost?*, or in Setup's **Share this
computer** box) and type their **Name**, **Callsign**, **Address** and **Code**, and a **Passcode**
of their choosing, twice. The account gets a key of its own, made on this computer and enrolled at
the station's post office, and its own address list. A user added this way calls the station's
gateway over its local link with no radio, as a laptop on the Wi-Fi does; the post office desk,
alerts and backups are the operator's alone.

Each account's key is kept sealed with its passcode, so nobody at the program can read or send as
another account. The passcode does not hide mail from someone who reads this computer's files
directly. Five wrong passcodes in a row make the app wait 30 seconds before it takes another try,
and longer after more. Nobody can recover a forgotten passcode: revoke that user's device in the
**Users** box, make them a new code and add them again. **Stop sharing…** asks every account's
passcode and puts the computer back as it was.

## 22. Partners: forwarding by radio

A partner is another gateway, named by its callsign, that this one can reach by radio. While this
gateway has no Internet, it can hand its waiting sessions to a partner that still has the Internet, so
the mail does not wait for the Internet to come back here.

1. **Stop** the gateway: partners change only while it is stopped.
2. In the **Partners** box, click **Show**, type the other gateway's callsign and click **Add**.
3. Ask the other gateway's operator to do the same with yours. A gateway answers forwarding calls
   from its partners only.
4. **Start** the gateway again.

While the gateway answers, **Forward now** beside a partner calls it between sessions and hands it
every session waiting to be reported. Both gateways must be on the same channel. The partner
reports them to the post offices, or forwards them on if it has no Internet either. In the same call the
partner hands back mail its post office gave it for this gateway's users.

**Windows** are the times a gateway listens for its partners' calls: a channel, and a time that
comes round every hour or every few hours. To set this gateway's own:

1. **Stop** the gateway, and open the **Partners** view.
2. Under **Windows**, type the dial in MHz (upper sideband), choose Aether's bandwidth, how often
   the window opens, when (UTC; for every hour only the minutes count), and for how many minutes.
3. Click **Add**. A window is refused when Aether's signal on it would not lie inside a segment
   where the rules let an unattended station start a data transmission, or would come within
   50 Hz of its edge; the message says why. Aether keeps that 50 Hz clear and, closer, sends only
   its narrower, slower rungs. On 40 m, dials from 7.0999 to 7.1021 MHz fit at 2300 Hz, and from
   7.0990 to 7.1030 MHz at 500 Hz.
4. **Register again** in Setup: partners read your windows from your record at your post office.

While it has no Internet, the gateway calls each partner by itself during that partner's windows. It
tries once, then twice more a minute apart if nobody answers, then waits for the next window. It
never calls while Aether says the channel is busy. When Aether can set the radio's dial, the
gateway tunes the radio to the partner's window and back after the call, and says so in the log.
Otherwise the partner's window must be on the channel your radio is on. The **Next window** column shows when each
partner's next window opens (*None published* until the gateway has read the partner's record).
If one partner reached the Internet at its last call and opens a window within the hour, the
gateway keeps its sessions for that partner, and calls the others only to collect its users'
mail.

On the command line ([section 23](#23-a-gateway-with-no-screen)): `radiopost-gateway window
--dial 7.101 --bandwidth 2300 --every 3600 --at 900 --length 600`, `windows`, and
`window --remove 1`.

Forwarding between gateways has run only in automated tests. Its protocol, RP-7, is still a
draft ([case 3](#case-3-gateways-pass-mail-along-by-radio)).

## 23. A gateway with no screen

On a computer with no screen, run the gateway from the command line with the same folder:

```
radiopost-gateway panel
```

It comes in the tools archive of the same release. It serves the gateway's window at
`http://127.0.0.1:8621/` for a browser on that computer, or through an SSH tunnel:
`ssh -L 8621:127.0.0.1:8621 the-gateway`. It answers calls when the gateway is set to answer at
start. A service manager such as systemd can run it; the
[gateway guide](../user/gateway.md#6-a-gateway-with-no-screen) has an example unit.

Useful commands:

| Command | Does |
|---|---|
| `radiopost-gateway held` | What the gateway holds. |
| `radiopost-gateway accounts` | The client's accounts the gateway can register with, and where it is registered now. |
| `radiopost-gateway register --account facundo@radiopost.org --channel 7101000,USB,aether,2300` | Register with that account's post office. `--account` takes the address, the callsign or the number `accounts` gives, and is needed when the client holds more than one. `--listens 18:00-02:00` gives each day's listening times in UTC; without it the gateway listens always. `--site 33.79,-84.33,12` gives the site (latitude, longitude, antenna height in metres), and `--station 7101000,100,dipole,12,` a channel's station (dial in hertz, watts, antenna, metres, dBi, and where a beam points), any field after the dial left empty. |
| `radiopost-gateway unregister` | Withdraw the registration, as **Unregister** does. Stop the gateway first. `--here` forgets it on this computer only, for a post office that cannot be reached. |
| `radiopost-gateway block --caller N3CALL --note "why"` | Refuse a caller. `unblock --caller N3CALL` carries it again. |
| `radiopost-gateway blocked` | The callers and post offices refused. |
| `radiopost-gateway partner --add N1CALL-10` | Name a partner (`--remove` to drop it). |
| `radiopost-gateway forward --to N1CALL-10` | Call a partner once, when the gateway is not answering. |
| `radiopost-gateway windows` | The forwarding windows, and whether each may be published. |
| `radiopost-gateway scan --dial 3.590 --dial 7.101` | Scan these channels from the next start, the first home (`--off` to stop; `scan` alone lists them). |
| `radiopost-gateway modem --token ws://barn-pi:8515/v1` | Keep the token the Aether there asks for, typed on the next line, so that it is in no command line. An empty line removes it. |
| `radiopost-gateway status --off` | Stop reporting the gateway's status, and withdraw what it reported (`--on` to report again; `status` alone says which). |
| `sudo radiopost-gateway update` | Install the newest release, then restart the service. |

## 24. What the gateway keeps

In the folder `.radiopost-gateway` in your home folder (Setup's last line says where):

| File | Holds |
|---|---|
| `gateway.json` | The settings. |
| `key.hex` | The gateway's key. Back it up: a new key needs a new registration. Never share it. |
| `credential.hex` | The gateway's credential. Gone once the gateway is unregistered. |
| `record.json` | What was last registered, and from which account and post office; after **Unregister**, what was registered alone. |
| `store.json` | Copies placed ahead, sessions waiting to be reported, and what it knows of partners. Keep it. |
| `sessions.json` | The last 200 sessions. |
| `refused.json` | The callers you refuse. |
| `aether-tokens.json` | The token of each Aether on another computer, by its address. Only you can read it. |
| `gateway.log` | The log, with the date and time (UTC). Past 2 MB it becomes `gateway.log.old`. |

---

# Part 4. The post office desk

## 25. The desk at a glance

A post office keeps its users' mailboxes and exchanges their mail with the rest of the world. Its
operators run it from the RadioPost client, on the **post office desk**. This part is for them.
Setting up the server itself (the mail server, the web server, DNS) is in
[the post office guide](../user/post-office.md).

**Who sees it.** The desk goes by callsign. RadioPost shows a **Post office** button in the
left-hand column when the callsign chosen at the top of the window is one of the post office's
operators. The number on the button is how many applications wait. Nobody becomes an operator by
applying: the post office's settings name its operators.

**What it needs.** The Internet. The desk talks to your post office as you, with your credential.

**Opening it.** Click **Post office**. At the top:

- **Post office** and the domain it serves, such as *radiopost.org*.
- A summary line: how many accounts, applications waiting, codes not yet used, sessions open, the
  post office's version, mail waiting to go out by email, and a newer release when there is one.
- **Refresh** asks the post office again.

| Tab | What you do there | Chapter |
|---|---|---|
| **Applications** | Approve, decline or postcard the people asking for an account. | [26](#26-applications) |
| **Accounts** | See every account and its devices; rename; revoke a lost device. | [27](#27-accounts-and-devices) |
| **Gateways** | See the gateways registered here and from which account; unregister one. | [27](#gateways-registered-here) |
| **Lists** | Make a list, name who keeps it, make its mailbox; remove one. | [27](#the-post-offices-lists) |
| **New code** | Make a one-time code for a new account or a new device. | [28](#28-codes) |
| **Mail out** | See mail sent by radio still waiting to go out by email. | [29](#29-mail-out) |
| **Post offices** | Know, forget or block other post offices. | [30](#30-other-post-offices) |
| **Health** | Read the hourly check of the whole post office. | [31](#31-health) |
| **Server** | Run jobs on the server, open a terminal, keep backups, rotate keys. | [32](#32-the-server-jobs-and-a-terminal) and [33](#33-backups-and-dkim-keys) |
| **Settings** | Applications, licence lookups, mailboxes. | [34](#34-settings) |

Every button and box has a tooltip that says what it does.

## 26. Applications

When applications are on ([Settings](#34-settings)), licensees can ask for an account from their
RadioPost client ([section 5.2](#52-by-applying)). You are emailed when one arrives, and it waits
on this tab.

![The Applications tab: one application waiting with its licence check, and the Decided list](screens/desk-applications.png)

*Figure 67. Applications.*

Each application shows the person's name, callsign and when they asked, the **Address** they
want, their **Email now**, and what the post office found of the callsign:

- a **green** bar: an active licence in the applicant's name;
- an **amber** bar: something to check, such as another name, a club callsign or an earlier
  application;
- a **red** bar: no licence, or one no longer valid; a club callsign asked for by someone who is
  neither the club nor its trustee; or an **Email now** at a domain kept for examples, such as
  `example.com`, which no email can reach.

A club callsign is never green. The post office also looks up the club's trustee, and says whether
the applicant gave the club's name or the trustee's. Get the trustee's word before you approve.

That is evidence, not proof: anyone can read who holds a callsign. To decide:

1. Read the evidence. Click **Look up again** to ask the licence databases again.
2. Choose one:
   - **Approve** makes the account and issues its credential. The applicant's RadioPost collects
     it within a minute, while it is open. Tick **Role mailbox** first for a mailbox several
     licensed operators share, such as a club's or a shelter's.
   - **Decline…** opens a box for the reason. Type a sentence the applicant will read (the list
     offers common ones) and click **Send**.
   - **Send a postcard** makes a code good for 30 days, and a card to print and post to the
     address on the licence. Whoever holds the card can read that address, so it shows the
     applicant lives there.

When you approve, the post office can also make the person's mailbox and email them a welcome with
their first password ([Settings](#mailboxes)). For a postcard it does both when the person enrolls
with the card's code, once the licence is proved.

**Decided** lists the applications decided in the last week: the decision, and after it whether
the mailbox was made (*mailbox*, or *no mailbox* in red) and the applicant emailed (*emailed* or
*not emailed*). A postcard shows its code and **Print the card**.

> **Note.** An application naming one of the post office's own operator callsigns can only be
> declined: approved, it would give its holder this desk. The card says so in red. An operator
> adds a device of their own with a code instead ([section 28](#28-codes)).

## 27. Accounts and devices

![The Accounts tab: five accounts with their names, devices and mail waiting](screens/desk-accounts.png)

*Figure 68. Accounts.*

Every account, one a row:

- **Address**, the account.
- **Name**, the name on the email the account sends. **Rename** (or **Name it**) changes it:
  type the name and click **Save**.
  Under it, *Trustees:* names who keeps a role mailbox's volunteers. **Trustees** (or **Change
  trustees**) names them: type their addresses at your post office, commas between, and click
  **Save**. Leave it empty to name none. A trustee gives volunteers codes and removes them
  ([Role mailboxes you keep](#role-mailboxes-you-keep)), but never one whose callsign operates the
  post office.
- **Devices**: each computer enrolled for the account, and each gateway registered from it, one
  line a device key, with its callsign and until when its newest credential runs. *this computer*
  marks the one you are using. A revoked one is crossed out. A key that holds more than one
  credential says how many, such as *3 credentials*: a gateway registered more than once, or a
  computer that renewed its credential. The older ones run until they expire. Point at the date
  to see each credential's serial and end. *added by a device* marks one that another of the
  account's devices added with a grant ([section 5.5](#55-adding-another-of-your-devices));
  revoking the device that added it leaves it working.
- **Waiting**: messages waiting for the account's next call to a gateway.
- **Mailbox**: *Yes* when the mail server has the account's mailbox, with **New password**, and
  *none* in red when it does not. Without one, email from outside is refused for the account.
  Empty when the post office cannot ask the mail server ([Settings](#mailboxes)).

**Find** shows the accounts whose address, name or callsign contains what you type.

**A missing mailbox.** Click **Make mailbox** beside *none*. The post office makes it and shows its
password for mail programs once, with **Copy**. It keeps no copy. Give it to the person off the
air, by email, by phone or in person, never in a message by radio: nothing on the air is
encrypted.

**A forgotten password.** The mail server has no way for people to reset their own password, so
they ask you. Click **New password** beside *Yes*, then again to confirm: the old password stops
working at once. The post office sets a new one and shows it once, with **Copy**. Only the
password changes; the person's app passwords and passkeys stay. Give it to them off the air, as
above. Their RadioPost devices are not affected: they do not use this password.

**A lost or stolen computer.** Click **Revoke** beside its device, then again to confirm. Every
credential of that device key stops working, however many the line counts: it can no longer log
in or call a gateway. Gateways
learn of it from the post office's list of revoked credentials. The account itself stays; give
its owner a code for their new computer ([section 28](#28-codes)), or let them add it from another
of their devices ([section 5.5](#55-adding-another-of-your-devices)). Revoking a device also ends
any grant it made that was not used yet.

Revoking the computer you are using takes the desk away from it: the button says so first.
Revoking a gateway's line stops the gateway until its operator registers it again. To take a
gateway off the air for good, use **Unregister** on the **Gateways** tab instead.

### Gateways registered here

![The Gateways tab: two gateways, the account each was registered from, and Unregister](screens/desk-gateways.png)

*Figure 69. Gateways.*

The **Gateways** tab lists each gateway registered with your post office, one a row:

- **Gateway**: its callsign, and its operator's.
- **Registered from**: the account that registered it. Its credential names that address.
- **Place**, as its record says.
- **Copies**: copies of users' mail placed at the gateway and not yet taken, and when it last
  asked for them.

**Unregister**, clicked twice, takes a gateway off your post office: off the list your users and
other post offices read, its credential revoked so it can no longer log in, and the copies placed
there dropped. The mail itself stays in the mailboxes. Use it for a gateway registered here by
mistake, or one whose operator can no longer reach it. Its operator can register it again. A
gateway's operator can also unregister it from RadioPost Gateway
([section 18](#unregistering-or-moving-to-another-post-office)).

### The post office's lists

![The Lists tab: the county's ARES list and a net control list, each with its owners, senders, members and mailbox at the mail server](screens/desk-lists.png)

*Figure 70. Lists.*

The **Lists** tab makes your post office's lists ([section 13](#lists)). A list is an address here
whose mail goes to its members; only its senders may write to it.

1. Type the list's address, at your post office's domain and no account's; its name; and its first
   owners, with commas between them.
2. Click **Make list**.

Its owners then keep it from their RadioPost, under **Addresses**: its members, senders and
gateways. The table shows each list with its owners, its senders, how many members it has and the
gateways that hold its mail. **Remove**, clicked twice, takes a list away: no more mail goes to it,
and what it delivered stays in the mailboxes. A list's address cannot become an account: the post
office makes no code for it and approves no application for it.

Making a list also makes its mailbox at the mail server, so that email to the list comes in. The
mailbox keeps nothing: the post office delivers the email to the members itself. Nobody signs in
to it, so no password is shown. **Mailbox** says whether the mail server has it. If it says
**none**, email to the list is refused: click **Make mailbox**. A red line says why when it cannot
be made.

## 28. Codes

A code lets someone enroll without applying: for a new account, or for a new device of an account
that exists. Use it for someone you know holds the callsign.

![The New code tab: an address, a callsign and a name filled in, the licence checked, and the code made](screens/desk-code.png)

*Figure 71. Making a code.*

1. Open **New code**.
2. Fill in:
   - **Address**: the account, at your post office's domain.
   - **Callsign**: their callsign, as on the air.
   - **Name**: the name on the email the account sends. Leave it empty to keep an existing
     account's name.
3. Click **Check the licence** to see what the post office finds of that callsign and name.
4. Tick **A role mailbox** for a shared mailbox.
5. Click **Make code**.

The code shows in large letters, with whom it is for and until when. **Copy** copies it. Give it
to the person by email, by phone or on paper. It works once, for a week. They enroll with it in
their RadioPost's Setup ([section 5.1](#51-with-a-code-from-the-operator)).

For a new address, the post office also makes the account's mailbox, and shows its password for
mail programs under the code, once, with its own **Copy**. Give it with the code, off the air,
never in a message by radio. If the mailbox could not be made, a red line says why: make it from
**Accounts** ([section 27](#27-accounts-and-devices)) before mail from outside can arrive. A code
for a new device of an existing account makes no mailbox.

> **Note.** A code naming one of the post office's operator callsigns, for someone else's address,
> would give its holder this desk. The desk stops first with a red box, *This person will be able
> to run the post office*, and makes the code only if you click **Make it anyway**. A code for a
> new device of your own needs no box.

## 29. Mail out

**Mail out** lists mail your users sent by radio that waits to go out as ordinary email: the
message's ID, whom it is for, how long it has waited (the date is in its tooltip), and whether it
is still tried. Normally it is empty: mail leaves within a minute. The summary at the top of the
desk says how many wait, how long the oldest has waited, and how many you hold.

Mail that stays here means the mail server is not taking it. Look at [Health](#31-health), and
run the **mail-log** job on the [Server](#32-the-server-jobs-and-a-terminal) tab to read the mail
server's log. The post office tries every message again every 20 seconds, so mail that waited
through a short outage leaves within a minute of the mail server taking mail again. A message
still refused after three days is given up, and its sender gets a *Not delivered* message.

Each row has two buttons:

- **Hold** stops trying the message, for example while you find out why it is refused. A held
  message is never given up. **Retry** tries it again at once and counts its three days afresh.
- **Drop** takes the message out for good: it never goes, and its sender is not told. Click it
  twice.

A station with no Internet ([section 21](#a-station-with-no-internet)) has no mail server:
mail for its own users is not listed here, since they read it by radio, and mail for other
domains waits until you drop it, or until a radio link carries it.

A recipient at a post office you have a radio link to ([section 34](#radio-links)) is also handed
to your gateway when the message has waited 15 minutes. A second row then says *by radio*, with
your gateway that calls and the other post office's gateway that answers. That row has no
buttons. The first row stays, and the post office goes on trying the Internet: whichever road
delivers the message first takes the recipient off both rows. The message's other recipients
keep their own row.

## 30. Other post offices

Your users' mail reaches every other post office as ordinary email, whether you know it or not. A
post office you **know** is one whose word you take that its users are licensed:

- mail from its users needs no place on your users' accept lists, and goes on the air without the
  third-party flag;
- its gateways log in here, and your users can use them;
- your post office lists its gateways for your users' clients.

Know only post offices whose operators you trust to check callsigns. At first none is known.

![The Post offices tab: two post offices known, one of them by fingerprint, one seen, none blocked](screens/desk-others.png)

*Figure 72. Other post offices.*

- **Known**: the post offices you know, who runs each, when its records were last fetched, and
  whether DNSSEC signed them. They are fetched again every six hours. **Forget** stops knowing one;
  **Block** also hides it. To know a new one, type its domain and click **Know**. **Fetch now**
  fetches them all at once.
- **Seen**: post offices the service met (at the door, in mail your users sent, on a credential,
  or in a known post office's list) and that publish a RadioPost record. **Know** one, or **Block**
  it so it is not shown again.
- **Blocked**: those you blocked. **Unblock** lets one be seen again.

A known post office that cannot be fetched keeps what was last fetched. After a day, Health turns
red, because its list of revoked credentials may be out of date.

**A post office with no Internet.** Two post offices that cannot reach each other's DNS may still
know each other, to pass mail by radio. Ask the other operator for the fingerprint of their post
office's key: 16 letters and digits in four groups, such as `fbbd 5f5c 4b59 770c`, read from their
station card or over a voice net. Type their domain in the first box, the fingerprint in the box
under it, and click **Know by fingerprint**. Several fingerprints go with commas between them.

At first your post office holds no key for it, so its users' mail and its gateways are not taken.
Its key comes on the air when your two stations talk, and is kept only when its fingerprint is the
one you typed. **Fetched** then says *by fingerprint, 1 key heard on the air*. A key with another
fingerprint is refused, and the log says so.

When your post office can reach DNS again it looks the other one up. If DNS lists the same keys,
**Fetched** says *by DNS*, and from then on it is known as any other. If DNS gives other keys,
**Fetched** says *Stopped: its DNS gives other keys*, nothing of it is checked any more, and Health
turns red. Either it changed its key or the fingerprint typed was wrong. Ask its operator, then
type the fingerprint again, or **Forget** it.

On the server, `radiopost-po know --domain DOMAIN --fingerprint "XXXX XXXX XXXX XXXX"` does the
same, and `radiopost-po post-offices` lists how each is known.

## 31. Health

The post office checks itself every hour, from outside and inside, and emails its contact address
when a check turns red, and again when all pass.

![The Health tab: eleven checks passed and one amber line about backups](screens/desk-health.png)

*Figure 73. Health.*

Each line is one check:

| Mark | Means |
|---|---|
| ✓ (green) | Passes. |
| ! (amber) | Worth a look soon. No email is sent for amber. |
| ✗ (red) | Something to fix. The **Health** tab shows how many. |
| • (grey) | For your information, such as a newer release. |

It checks the post office's DNS records, its certificate and its API from outside, the settings
mail programs are given at `autoconfig.` and your domain (a grey line when they are missing: users
then type them by hand), the door where mail comes in, the mail server, free disk space, mail stuck going out, last night's backups,
whether every account has its mailbox at the mail server, when a backup last left the server,
whether the jobs runner is installed, the DKIM keys' age and a key rotation waiting on you, and
each known post office's records.

- **Check now** runs every check at once (a few seconds).
- **DKIM selectors**: give the names of your DKIM keys once, as your mail server names them
  (such as `v1-rsa-20261110, v1-ed25519-20261110`), and click **Save**. The check then looks for
  their records in DNS.

## 32. The server: jobs and a terminal

The **Server** tab lets you look after the server without logging in to it.

![The Server tab: the jobs, one with its output open, and When you need more](screens/desk-server.png)

*Figure 74. Jobs and a terminal.*

**Jobs** are a fixed list of tasks the server's administrator account runs for you:

| Job | Does |
|---|---|
| **update** | Installs the newest RadioPost release, its signature checked, and restarts the post office. |
| **restart**, **restart-mail** | Restarts the post office, or the mail server. |
| **certificate** | Copies the web server's certificate to the mail server now. |
| **services** | Says whether the post office, the mail server and the web server run. |
| **log**, **mail-log** | The last lines of the post office's or the mail server's log. |
| **disk**, **firewall**, **ports**, **logins** | Disk space, the firewall's rules, what listens on which port, who logged in lately. |
| **system-updates** | Installs the operating system's security updates now rather than tonight. |
| **mail-backup** | Backs up the mailboxes now (done each night). |
| **check** | Checks the post office from outside. |

Click **Run** beside a job. **update**, **restart** and **restart-mail** ask for a second click.
The line under the job says it is waiting, running, then done or failed, when and by whom.
**What it said** shows its output.

If every job stays *asked for, waiting for the runner*, the jobs runner is not installed. The tab
says the one command to run on the server, once.

**When you need more.** For what no job does:

- **Open a terminal** opens a terminal on this computer, logged in to the server by SSH, such as
  `root@po.radiopost.org`. It uses this computer's own SSH key: the desk keeps no password and no
  key of the server's. **Setting up the key, once** says how.
- **Copy for Claude** copies the server's state (versions, checks, settings, the jobs' last output;
  no mail, no names, no keys) to paste into a Claude session that helps you.

## 33. Backups and DKIM keys

![The Backups and DKIM keys boxes on the Server tab](screens/desk-backups.png)

*Figure 75. Backups and DKIM keys.*

### Backups

Each night the server keeps a backup of the post office beside itself (the last seven), and one of
the mail server's mailboxes (the last three). The table lists them. A backup that stays on the
server is lost with it, so keep copies on a computer of yours. There are two ways.

**On this computer, by itself** (the better way):

1. Type a name for this computer, such as `shack-pc`, and the folder the backups go to (a drive
   of its own, or a folder another program copies elsewhere). Left empty, the folder is
   `RadioPost backups` in your home folder.
2. Click **Turn on**.

While RadioPost is open, it looks every hour and fetches each new backup, sealed to a key only
this computer holds. **Fetch now** looks at once. The last ten are kept.

> **Note.** The key that opens these backups is a file on this computer (the box names it,
> `backup.key`). Lose the computer and its key, and its backups go with them. Keep a copy of the
> key somewhere else, such as a USB stick in a drawer, or turn this on on a second computer too.

The table under it lists every computer the backups go to. **Forget** one that was lost or given
away: the post office stops sealing backups to it. A standby server is listed there too, as **standby** and its
name ([the server guide, chapter 17](../user/post-office.md#17-a-standby-post-office)): Health fails
when it has not asked for a copy in 26 hours, or when the recent mail of the accounts chosen for it
(the server guide's section 17.4) cannot be read, and **Forget** takes it away.

**By hand, with a passphrase.** Type a passphrase of 12 characters or more, twice, and click
**Download a backup**. The backup, with the newest mailboxes, is sealed with the passphrase and
kept on this computer in `RadioPost backups`. Without the passphrase nobody can open it, you
included.

The line at the bottom says when a copy last left the server. Health turns amber 7 days after the
last one and red after 30. Restoring a backup on a new server is in
[the server guide](../user/post-office.md#11-backups-and-restoring).

### DKIM keys

The mail server signs outgoing mail with DKIM keys, so receivers can tell it came from your
domain. Since you edit DNS yourself, the keys are rotated by hand, one checked step at a time. The
table shows the keys, their algorithm, their stage and when they were made. Health turns amber
when they are older than 180 days.

1. Click **Start a rotation**. The post office makes new keys and gives them to the mail server,
   signing nothing yet.
2. The desk shows a TXT record for each new key. Click **Copy** beside each and publish it at your
   DNS provider (most want the name without the domain, the part ending in `._domainkey`).
3. Click **Switch to the new keys**. The desk checks each record is visible in DNS, then the new
   keys sign.
4. Keep the old records for a week, for mail still on its way. The desk says until when.
5. When the desk asks, remove the old records from DNS and click **End the rotation**. It checks
   they are gone.

**Stop**, before the switch, takes the new keys back.

### Standby

A standby is a second server, at another provider, that keeps an hourly copy of the post office
with its services stopped, ready to take over when this server is lost
([the server guide, chapter 17](../user/post-office.md#17-a-standby-post-office)). The **Standby**
box at the bottom of the Server tab looks after it from here.

![The Standby box on the Server tab, an upgrade waiting for the standby's next check-in](screens/desk-standby.png)

*Figure 76. The Standby box.*

Each standby shows its name and addresses, how old its copy is (the line Health shows too), and
which RadioPost it runs, with when it last checked in. A standby checks in every 5 minutes. One
that has not checked in yet runs a release before 0.1.0-beta.84: update it on its own server once.

**Upgrade** installs the newest RadioPost release on the standby, its signature checked, and
restarts the standby. **Restart** restarts the standby's service; the post office there stays
stopped. Each asks for a second click. The request waits for the standby's next check-in, so it
starts within 5 minutes, and the box says *waiting*, then *running*, then *done* or *failed* with
**What it said**. The standby takes these two jobs and nothing else from this server.

**Recent mail** names the accounts whose recent mail the standby keeps, so a take-over loses none
of it, with the days and megabytes kept for each. Click **Save**; the standby takes the choice at
its next copy.

**Save the take-over checklist** writes the steps of a take-over, with this standby's name and
addresses and your post office's name filled in, to `RadioPost take-over checklist.txt` in
Downloads. Print it or keep it on a computer other than this server: you will need it when the
server is down. There is no take-over button here. A take-over is done on the standby itself.

**Add a standby** registers a new one: its name, the public key that `standby --key` printed on
it, and its addresses. The desk shows its token once, with the commands to run on the standby.
The token is a password: copy it into a file on the standby and nowhere else. **Remove** stops
sending a standby copies, and its token stops working at once.

The project's standby has fetched real copies of radiopost.org since 24 December 2026, but a
take-over has not been drilled yet ([case 5](#case-5-the-post-offices-server-fails)).

## 34. Settings

![The Settings tab: applications, licence lookups, mailboxes, radio links and this post office](screens/desk-settings.png)

*Figure 77. Settings.*

### Applications

**Take applications for accounts** lets licensees apply from their RadioPost client. Each
application then waits on the Applications tab. It saves as soon as you tick it. Untick it to close
applications: only the codes you make then let anyone in, and the client tells applicants *it
takes no applications*.

On a test post office whose `config.json` says `"approval": "automatic"`, the note says each
application is approved as it comes ([the server guide](../user/post-office.md)).

### Devices

**Users add their own devices** lets a device that is enrolled add another of its owner's devices
to the same account with a grant ([section 5.5](#55-adding-another-of-your-devices)), with no code
from you. It is on unless you untick it, and saves at once. Every device still shows under
**Accounts**, with the device that added it, and **Revoke** works on each. Untick it and a new
device needs a code from you; the client tells the user *refused-by-policy*.

### Licence lookups

What the post office finds of each callsign shows beside each application and code.

- **Look US callsigns up in a copy of the FCC's licence database** keeps a copy of the FCC's
  file on the server, fetched each week (about 200 MB to fetch, 170 MB kept). Lookups stay on the
  server: nobody learns whom you look up. **Fetch it now** fetches it at once.
- **QRZ.com**, with your own account, for callsigns of every country: type your QRZ username and
  password and click **Save**. Without an XML subscription QRZ gives only a few fields. **Clear**
  forgets the account.

### Mailboxes

The mail server refuses email for an account with no mailbox, so each account needs one. Under
**Make each mailbox**, choose:

- **By hand, in the mail server**: you make each one yourself.
- **In Stalwart, by its API**: give **Stalwart's address** as the server reaches it (such as
  `http://127.0.0.1:8080`) and an **API key** made in Stalwart's administration. The post office
  makes the mailbox wherever an account begins: when you approve (it emails the new user their
  first password), with a code for a new address (the password shows under the code), and when a
  postcard's code is used (the welcome brings it). **Accounts** and **Health** show any account
  without one.
- **By a program on the server**: name the program; it is given the address and the name.

Click **Save**, then **Check**: it asks the mail server without making anything. The line under
it says whether welcome emails can go out.

### Radio links

A radio link carries mail to another post office by radio when the Internet does not, for
example between two stations with no Internet, each with its own post office. Know the other post
office first, on the **Post offices** tab ([section 30](#30-other-post-offices)): by DNS, or by
the fingerprint on its operator's card.

Fill in the row from the other operator's card:

- the other post office's domain;
- your gateway, registered here, which makes the call;
- the other post office's gateway, the partner, which answers;
- the partner's channel (**Dial, MHz**) and its window: how often it opens (**Every, min**), how
  many minutes into each period it opens, counted from midnight UTC (**At, min**), and how long it
  stays open (**Open, min**).

Click **Save link**. There is one link a post office: saving another for the same domain
replaces it. **Remove** (click twice) takes a link away; mail for that post office then stays in
**Mail out**.

Mail for a linked post office goes by email first. A recipient there still in **Mail out** 15
minutes after the message was queued also goes to your gateway, and **Waiting** counts it. Only
mail your users sent by radio goes this way: it carries their signed proof, which the other post
office checks.
Your gateway calls the partner in every one of its windows, even with nothing to send, since the
partner may hold mail for your users. It tries three times a window, a minute apart, and not on a
busy channel; once a call goes through it waits for the next window. One call carries the mail
both ways. Each post office checks the other's key against the fingerprint its operator typed,
and each message against its sender's signed proof, before it files it. The gateway's **Log**
says how it went, for example *link with camp.n1call.org through N1CALL-10: 1 message passed on,
1 received*. A call cut short is tried again in the same window; a message that already arrived
is not filed twice.

Radio links have run only in automated tests, with networking switched off, and were first
released in 0.1.0-beta.87 ([case 10](#case-10-two-post-offices-with-no-internet-linked-by-radio)).

### This post office

Its domains, its operators' callsigns, its contact address and its API address, as the post office
publishes them.

---

# Part 5. Help

## 35. RadioPost and Aether HF

RadioPost is the mail program. Aether HF is the modem. Each is set up in its own window:

| To do this | Use | Where |
|---|---|---|
| Your account, your mail, whom to call | RadioPost | This manual |
| Sound card, keying, drive level | Aether | [Setup, step 2](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#step-2-radio-interface) |
| Your licence class, control and band rules | Aether | [Setup, step 1](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#step-1-callsign-and-rules) |
| Bandwidth (500 or 2300 Hz) | Aether's own; RadioPost asks for a gateway channel's, and a station call's **Bandwidth** | [Setup, step 4](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#step-4-modem-settings) |
| The frequency | RadioPost's **Channel** or **Dial, MHz**, which tune Aether when it can set the dial; otherwise Aether or the radio | [Radio dial](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#radio-dial) |
| Recording a session's audio | Aether | [Recording](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#recording-the-radios-audio) |
| Sending your logs to the project | Aether | [Send files](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#sending-files) |

**Callsigns.** RadioPost calls and answers as the callsign it was enrolled with. You never copy it
into Aether. Aether's Setup step 1 keeps the **Aether callsign**, for Aether standalone use; while
a RadioPost program holds a callsign, the note after that box names it and the program.

**Aether on another computer.** Aether runs on the computer at the radio: it needs the sound card
and the radio's keying. RadioPost can run on another computer on your network, with the radio in
a barn and RadioPost in the house, say. Aether takes a connection from another computer only with
a token in its settings. On the radio's computer, give the `[control]` section of Aether's
`station.toml` ([where Aether keeps its files](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#4-installing-aether))
every address of the computer and a long random token of your own, then restart Aether:

```toml
[control]
bind = "0.0.0.0:8515"
token = "a long random string"
```

In RadioPost, put the radio computer's name or address in **Modem**, such as
`ws://barn-pi:8515/v1`. A **Token** box shows under it. Type the token and press Enter. RadioPost
keeps it on this computer, in `aether-tokens.json` in its folder, and never shows it again: the
box says *kept*. To remove it, press Enter in the empty box. RadioPost Gateway has its **Token**
under **Modem** in Setup, step 1. On the command line, `radiopost token ws://barn-pi:8515/v1` and
`radiopost-gateway modem --token ws://barn-pi:8515/v1` keep the token typed on the next line.
Without the token, or with another, RadioPost says that Aether asks for its token, and does not
call. The token crosses your network unencrypted. It keeps others on your network from keying
your radio. It is no protection across the Internet: reach Aether there through a VPN or an SSH
tunnel. Aether's own window cannot send the token from a browser on another computer. Open it at
the radio's computer, or through an SSH tunnel (`ssh -N -L 8516:127.0.0.1:8515 barn-pi`, then
`http://127.0.0.1:8516/`; 8516 keeps clear of an Aether on this computer).

**External programs.** Leave Aether's **External programs** (its Setup step 5) unchecked for
RadioPost: they are programs written for VARA, such as Winlink Express, VarAC and RMS Trimode,
and RadioPost is not one. Tick it only when one of them runs on the station too.

**Bandwidth.** A call goes at the bandwidth RadioPost asks for: the gateway channel's, or a
station call's **Bandwidth**. Aether moves the station to it for the call and goes back after.
While RadioPost listens, Aether runs 2300 Hz, which answers 500 Hz calls too,
whatever Aether's own **Bandwidth** (its Setup step 4) says, and goes back to it when RadioPost
stops listening or closes (Aether 0.2.0-beta.174 and RadioPost 0.1.0-beta.36 or later). Aether's
header then says *2300 Hz · listening*. An external program's own bandwidth, VarAC's 500 Hz on its
calling frequency say, comes first: RadioPost's listening line then says *Only 500 Hz calls are
answered*.

**Aether's header.** While RadioPost is open, Aether's header shows *✓ RadioPost client* between
calls, and *✓ RadioPost client · listening* while it listens (Aether 0.2.0-beta.159 and RadioPost
0.1.0-beta.15 or later). RadioPost Gateway shows there too, *listening* while it answers.

**Other programs.** Aether can serve Winlink Express, VarAC or RMS Trimode beside RadioPost, on
its external programs port. One program at a time answers for one callsign: close a program that uses
the same callsign as RadioPost while you test. Aether's manual covers them in
[Part 4](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#part-4-aether-with-other-programs).

## 36. The rules

These notes follow the US rules (Part 97). Check your own country's. RadioPost Gateway and Aether
HF read each country's rules from a file written from the regulator's own text: the United States
and the United Kingdom so far. KK4ODA checked the United States file on 25 December 2026; the
United Kingdom file is a draft not yet checked by a local amateur.
Where there is no file, the gateway is in safe mode (step 1 of [section 18](#18-setting-up-the-gateway)).

- **Control.** At your own station you are at the controls (local control). A gateway left
  answering with nobody at the radio is under **automatic control**. Set Aether's control to
  *Automatic* there: Aether then transmits only in the segments where automatic control is
  allowed, so register the gateway's channels in those segments.
- **Identification.** Aether sends each station's Morse identifier at the end of each session,
  and nothing in Morse during it. The rules ask for your callsign at least every ten minutes, so
  keep each session under ten minutes.
- **No encryption.** RadioPost signs messages to prove who sent them. It never encrypts them.
  Anyone can read every message. An alert's check proves it came from your circle; its text stays
  plain, and the keyword never goes on the air.
- **Alerts and reports answered by themselves.** **Answer by itself** sends *heard* to an alert,
  or to a report sent to you alone, with nobody at the radio: automatic control. Untick it where
  the rules allow that only in some segments.
- **Third-party traffic.** Email between you and someone who is not a licensed amateur is
  third-party traffic. In the United States it may go between US stations and to countries with
  an arrangement. The post office marks such mail, and a gateway hands it over only where its
  country's rules file allows.
- **No business.** Do not send messages for business or pay.

## 37. Troubleshooting

### The client

| You see | Do |
|---|---|
| **Call** and **Listen for P2P** are greyed | This callsign has no credential yet: enroll it ([section 5](#5-getting-an-account)). |
| **Call** is greyed, and **Listening for P2P** is in | The station is listening for P2P calls. Click **Listening for P2P** to stop, then call ([section 10](#10-station-to-station)). |
| RadioPost no longer asks whether to listen for P2P when it starts | **Ask each time RadioPost starts** was unticked. In **Setup**, **When RadioPost starts**, tick **Ask whether to listen for P2P** ([section 12](#12-setup-box-by-box)). It never asks for a callsign with no credential. |
| **Listening for P2P** is in, its lamp amber; the state reads *Waiting for the modem* | RadioPost cannot reach Aether. Start Aether, or check the **Modem** box. RadioPost tries again every 5 seconds and listens as soon as Aether answers. Point at the state to see why. |
| *Aether HF not answering* at the top, **Call** greyed | Aether is not running, is restarting, or has stopped answering. Start it, or check the **Radio** box in Setup. Point at the mark to see why and since when. RadioPost tries again every 5 seconds, and every half second for the first 10 seconds after Aether restarts. |
| *cannot reach the modem's adapter at ws://127.0.0.1:8515/v1* | Start Aether. Check the **Modem** box. |
| *the modem at ws://barn-pi:8515/v1 cannot be reached: Aether asks for the token in its settings …* | Aether runs on another computer, with a token in its `station.toml`. Type that token in the **Token** box under **Modem** and press Enter ([35](#35-radiopost-and-aether-hf)). |
| *… Aether refused the token kept here for barn-pi:8515 …* | The token kept is not the one in Aether's `station.toml`. Type it again in **Token** and press Enter. |
| *the modem at ws://barn-pi:8515/v1 cannot be reached: is it running?* | Aether on that computer is not running, its `[control] bind` is still `127.0.0.1:8515`, or a firewall there keeps port 8515 closed ([35](#35-radiopost-and-aether-hf)). |
| The call goes out but nothing answers | Check the dial against the gateway's channel, and the log's *calling … at … Hz* against its bandwidth. Check the gateway's hours. Try another gateway. |
| *Your last 4 calls failed on 2 gateways that usually answer* | Your calls are probably not getting out. Check the radio, the antenna, the cable to the radio and Aether's levels before trying more gateways. Those calls count less against the gateways until it clears ([8.1](#81-choose-a-gateway)). |
| Aether refuses RadioPost's calls | Aether is keyed by an external program. In Aether's Setup, step 2, choose CAT, serial, rigctld, FLRig, CM108 or VOX. |
| Aether stops at start: *127.0.0.1:8515 is already in use* | Aether's external programs port was set to 8515. Put it back to 8300 ([Aether's ports](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#20-the-programs-and-their-ports)). |
| *a session is under way: try again when it ends* | Wait for the session to end, or click **Disconnect** on the session card ([8.3](#83-during-the-session)). |
| *the modem did not say the link had ended: the session is ended here* | Aether did not answer **Abort** within ten seconds. RadioPost ended the session on its side; nothing is lost. Check that Aether is running and that its panel shows no session. |
| *the station is listening for P2P calls: click Listening for P2P to stop it first* | A call, tuning, the tuner tone, refreshing the gateway list, an update and most of Setup wait while the station listens. Click **Listening for P2P** to stop, then try again. Writing, changing and deleting messages go on while it listens. |
| *renewing the credential: try again in a moment* | Wait a few seconds. |
| *this message cannot be changed while a session is under way* | It may be going out. Edit it when the session ends. |
| *it is queued at …, which will pass it on as it is, so it can no longer be changed* | That gateway holds it. Write a new message to correct it. |
| Setup says the credential ran out | Ask your operator for a new code, then **Enroll again with a new code**. |
| *Your settings could not be read* | Usual gateways need the Internet. Try **Read** again when you have it. |
| A mail program refuses your password | It needs the mailbox's password, from the welcome email or the operator. RadioPost holds no copy. If it is lost, ask your operator for a new one ([section 9.2](#92-in-a-mail-program)). |
| Mail you read in a mail program still comes by radio | Tick **Skip mail I have read in a mail program** in Setup, **Usual gateways**, and click **Save** ([section 9.2](#92-in-a-mail-program)). |
| *No gateway list yet* | Open **Choose a gateway** and **Refresh over the Internet** while you have the Internet. |
| A message tagged *queued at …* | A gateway took it while it had no Internet. It is offered again until a gateway that reaches the Internet confirms it. |
| A message tagged *may have been dropped* | Queued for 30 days with no word. It is still offered on each call. |
| *the other station sent ERROR …* | The other station refused something. The text says what. |
| *Set the radio to … MHz USB by hand: your modem cannot change the frequency* | Aether keys this radio without CAT and cannot set its dial. Turn the radio to that dial. To let Aether set it, key the radio by CAT in Aether's Setup, step 2. |
| *Set the radio to … MHz FM by hand: your modem cannot change the frequency* | The same, on an FM channel (Aether FM, VARA FM). |
| *refused the other station: unknown-post-office (this computer trusts no key for its post office; …)* | The station you called, or that called you, has a credential from a post office this computer has no key for, usually because its DNS lookups fail. For your own post office RadioPost fetches the key from the post office's address you enrolled at, when you enroll and every hour while it runs; the log says *…'s key trusted from its info document*. When your post office takes a new key, RadioPost learns it at its next renewal check and drops a key the post office no longer lists; the log says *…'s keys updated from DNS and its info document*. For another post office, or if that fails, run `radiopost trust DOMAIN KEY` with the key the post office's DNS record gives, then call again. A key added that way stays until you remove it. |
| *Could not tune the radio to … MHz: … busy …* | A session is up on the station, yours or another program's. Pick the channel again when it has ended. |
| **Tuner tone** refused | Aether keys no tone while the channel is in use, or while its rules forbid it there. Wait, or check the dial. |
| *… is a gateway: it takes gateway calls, not P2P calls. For P2P, call the station's own callsign, …* | You chose **P2P (another client's station)** and typed a listed gateway's callsign. Click the message's **Call** button, or type the operator's own callsign ([section 10](#10-station-to-station)). |
| *… is a gateway: for P2P, call the other operator's own callsign while their client listens* | You called a gateway's callsign as **P2P (another client's station)**. Call its operator's own callsign, and ask them to click **Listen for P2P** ([section 10](#10-station-to-station)). |
| An application refused | See [section 5.3](#53-if-the-post-office-refuses). |
| An alert stays *not heard* | The other station's RadioPost was closed, its circle's check differs from yours, its clock is more than ten minutes off, or the path failed. Read your checks to each other. |
| An alert is *not sent* | The station was in a session for five minutes, or the **Modem** is not Aether. |
| *an alert is going out: try again in a moment* | Wait for the alert to go out: about 16 seconds once the channel is clear. |
| No sound | Click anywhere in the window once after it opens: windows play nothing before. Check **Play sounds**, the volume, **Play them on** and quiet hours. |
| A sound keyed the radio | The sounds play on the radio's sound card. Choose your speakers in **Play them on**, or set the computer's default output to them. |
| The radio stays in transmit after a call, a beacon or the tuner tone, and calls stop going out | RF in the radio's CAT cable can garble the command that releases it. Aether 0.2.0-beta.185 and later ask the radio after every release whether it left transmit and send the release again; one still transmitting after three shows in Aether's Fault banner and gets the release every 2 seconds ([Aether's manual, step 2](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#step-2-radio-interface)). Turn the power down for data (Aether's **Power** banner says when the radio is set above Setup's), and put ferrites on the cables. If the radio does not stop, take it out of transmit at the radio. |

### The gateway

| You see | Do |
|---|---|
| *Waiting for the modem: cannot reach the modem* | Start Aether. Check the **Modem** address in Setup. |
| *Waiting for the modem: the modem refused* | Another program holds the callsign at Aether, or Aether refused it: Aether's log says why. |
| *Waiting for the modem: the modem refused: no-modem Aether asks for the token …*, or *… Aether refused the token …* | Aether runs on another computer and wants the token in its `station.toml`. Type it in Setup, step 1, **Token**, and click **Save** ([35](#35-radiopost-and-aether-hf)). |
| **Start** is greyed | The gateway is not set up or not registered: follow the notice. |
| Register: *… holds no device key* | The RadioPost client on this computer is not enrolled. Enroll it first, with its own code. |
| Register: *… is registered with radiopost.org's post office now* | You picked an account at another post office. **Unregister** first, then register with the account you want ([section 18](#unregistering-or-moving-to-another-post-office)). |
| Unregister: *… still wait to be reported* | Sessions carried with the Internet down hold users' mail. **Start** the gateway with the Internet up, let it report them, then unregister. |
| Unregister: *… keeps KK4ODA-1 on its gateway list* | That post office does not take withdrawals yet. Ask its operators to remove the gateway, then click **Unregister** again. |
| *This modem neither checks the band rules nor says where the radio's dial is* | Aether's rules are off, as they are when an external program keys the radio, and it cannot read the dial. Set Aether's keying and rules (its Setup, steps 1 and 2). |
| *mercury://127.0.0.1:8400 will not be used: this modem neither checks the band rules …* | A modem in **More modems**, such as Mercury, checks no rules. Tick **The modem does not check the band rules: I do** in Setup, step 1, and keep its transmissions within the rules yourself ([More than one modem](#more-than-one-modem)). |
| *waiting for mercury://127.0.0.1:8400: … could not be reached* | That modem is not running, or not on that port. Start it. The gateway tries again every 5 seconds. With an adapter program, such as *waiting for 127.0.0.1:8601: cannot reach the modem*, the adapter is not running: start it, and its modem before it. |
| *the adapter of mercury://127.0.0.1:8400 went away … opening it again* | The modem stopped, its window closed, or the computer is starting. Start it again, or run `gateway-helpers.bat` ([Starting them with Windows](#starting-them-with-windows)). |
| *mercury://… : RadioPost runs no adapter for …*, or *give the modem's port as host:port* | **Modem** or **More modems** names a modem RadioPost runs no adapter for, or no port. Write it as [The modems' addresses](#the-modems-addresses) says. |
| Explorer says `radiopost-tools-windows-x64.zip` is empty | 0.1.0-beta.40's tools archive is a tar archive. Open it with Windows' own `tar` ([section 4](#4-installing-radiopost)). |
| Aether's waterfall stops when Mercury starts | Mercury took the radio's sound card for itself. Stop Mercury; Aether hears again. |
| *The radio is at … MHz, outside the segments …*, badge **Not answering here** or **TX disabled** | Aether's rules are off, so the gateway judges the dial itself. Turn the radio to the gateway's channel. |
| *could not tune the radio back* | The radio stayed on the partner's or gateway's channel after a call. Tune it back in Aether. |
| The radio stays in transmit after a session | RF in the CAT cable can garble the release. Aether 0.2.0-beta.185 and later send it again until the radio receives, and say so in Aether's Fault banner ([Aether's manual, step 2](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md#step-2-radio-interface)). Turn the power down and put ferrites on the cables. |
| *listening on … MHz only, until the scan runs again* | The scan ended ([When a scan stops](#when-a-scan-stops)); the gateway's registration now lists that channel alone. Click **Stop** and **Start** to scan again. |
| *… sent ERROR not-authorized: called for station-to-station mail, and a gateway answered* | A RadioPost client called the gateway's callsign for station-to-station mail. Nothing to do. To work you station to station, it calls your own callsign while your client listens. |
| A post office *not found* | Its records are not published: name it in Setup, step 3. |
| A post office *refused the gateway* | The credential ran out or was revoked: register again (Setup, step 2). |
| A session ended *nothing heard for 300 seconds* | The path faded or the caller left. The caller's mail resumes on its next call. |
| *polling … for copies: post-office-unreachable* | The Internet or the post office is down. The gateway answers from what it holds. |
| Held: sessions waiting, last try *not reached* | They are reported when the post office can be reached. |

### The post office desk

| You see | Do |
|---|---|
| No **Post office** button | The callsign chosen at the top is not one of the post office's operators: choose yours. The desk also needs the Internet. |
| Applicants are told *it takes no applications* | Tick **Take applications for accounts** in **Settings**. |
| *no mailbox* beside an approved account, or *none* under **Mailbox** in **Accounts** | The mail server has no mailbox for it, so email from outside is refused (the sender gets *Mailbox does not exist*). Click **Make mailbox** in **Accounts**; if it fails, check **Settings**, **Mailboxes**, with **Check**, or make it in the mail server by hand. |
| Someone cannot sign in to their mail: they forgot the password | **New password** beside their mailbox in **Accounts**. Give them the new one off the air. |
| *not emailed* beside a decision | The email to the applicant did not go. **Settings**, **Mailboxes** says whether the post office can send email. |
| A red line in **Health** | Fix what it says. You are emailed when a line turns red, and again when all pass. |
| Mail waits in **Mail out** | The mail server is not taking it: run the **mail-log** job and read it. |
| Jobs stay *asked for, waiting for the runner* | The jobs runner is not installed. Run the command the **Server** tab gives, once, on the server. |
| *The last copy off the server* is old | Open RadioPost on the computer that fetches backups, or **Download a backup**. |

## 38. Reporting a problem

The quickest way is from RadioPost itself. In the client, **Setup**, *Problems and ideas*, click
**Report a problem…** (or **Suggest a feature…** for an idea). On a phone, **Settings**, *App*,
tap **Report a problem** or **Suggest a feature**.

![The Report a problem window: the lines that go with the report, and the client's last log lines](screens/client-problem.png)

*Figure 78. Report a problem.*

The window shows what goes with the report: RadioPost's version, the computer's system, the
modem, your callsign and your post office's name, in the box *This station*. Change or delete any line. For a problem the
client also offers its last 40 log lines, with email addresses and your user folder's name taken
out; untick *Add the session log's last lines* to leave them out. **Open on GitHub** opens the bug report
or feature request form in your browser with those lines filled in. Nothing is sent until you
submit the form there. You need a GitHub account, and what you submit is public: leave out
anything you would not post.

You can also open an issue on [RadioPost's repository](https://github.com/KK4ODA/RadioPost/issues)
yourself, and choose **Bug report** or **Feature request**. Say:

- the date and time (UTC), the band, frequency and bandwidth, and your grid square;
- what you did, what you expected, and what happened;
- which versions of RadioPost and Aether you run.

Attach the log:

- the client's `radiopost.log`, in the `.radiopost` folder (it keeps no addresses or subjects of
  your mail). When the window was slow to answer a click, it names what took over a second:
  *panel: POST /api/tune took 6.2 s*, or *page: the page's own work waited 4.0 s*;
- for a call that failed, the client's call records, the folder `selection/attempts` in the same
  folder (they say where you were, to about a metre);
- the gateway's `gateway.log`, in the `.radiopost-gateway` folder.

For a session that failed or was slow, turn on Aether's **Record** before you try again, then use
Aether's **Send files…** on its Log tab. It sends Aether's recording with both RadioPost logs.

## 39. Glossary

| Word | Means |
|---|---|
| Accept list | The addresses and domains allowed to email you. Writing to someone adds them. |
| Alert | One line that sounds an alarm at another station in your circle until its operator answers. |
| Account | Your mailbox at a post office, with one address. |
| Aether HF | The open-source HF modem RadioPost uses. It has its own program and manual. |
| Automatic control | Operating with nobody at the radio, as a gateway left answering does. |
| Bandwidth | How wide Aether's signal is: 500 or 2300 Hz. Both stations of a session use the same. |
| Beacon | Your callsign on the air once, addressed to nobody: stations listening list you, with how well they heard you, whether you answer calls, and where you are if you let it say. |
| Channel | A gateway's dial frequency, with the bandwidth it uses there: a call there goes at it. Picking one tunes the radio. |
| Check (of a circle) | Eight characters made from a circle's keyword. The same check means the same keyword. |
| Circle | The stations whose operators typed the same keyword, and so can alert each other. |
| Copy of recent mail | The last seven days of your mail, kept at another post office and sealed to your devices, for when your own does not answer. You read it in the **Held at** folder. |
| Client | RadioPost, the program you send and read mail with. |
| Credential | A signed file that proves your address and callsign belong together. Lasts 90 days and renews itself. |
| Cut off | The screen's words for a gateway that cannot reach the Internet. It goes on answering. |
| Desk | The post office desk: the client's **Post office** view, for a post office's operators. |
| DKIM key | A key the mail server signs outgoing mail with, so receivers can tell it came from your domain. |
| Device key | This computer's own key. It never leaves the computer. |
| Enroll | Get a credential for this computer with a one-time code. |
| Fetch | What a call to a gateway brings back of the mail waiting for you. |
| Fingerprint | Sixteen characters, such as `3F2A 9C41 07BE D5E8`, that identify a post office's key. Compare it with the card or the operator's voice before you trust a key. |
| Fresnel zone | The space round the straight line between two antennas that a VHF signal needs. Ground inside 60 % of the first one costs signal. |
| Gateway | A station that passes sessions between radio and post offices. |
| Held attachment | A file too large for the radio, kept at your post office until you ask for it. |
| Job | A task on the post office's server that the desk asks for, from a fixed list. |
| Level | How something arrives: Silent, Normal, Important or Time-sensitive. |
| List | An address at your post office whose mail goes to all its members. Only its senders may write to it; its owners change it. |
| Known post office | Another post office whose word your post office takes that its users are licensed. |
| Link budget | What reaches a radio: the power, less the losses on the way, plus the antennas' gains. The margin is what is left over what the modem needs. |
| Listen for P2P | A switch. While it is in, reading **Listening for P2P**, other clients can call you directly, station to station; after each session RadioPost listens again, until you click it again. Meanwhile you write, change and delete messages as usual. A gateway on your station goes on answering its own callsign. When RadioPost starts, it asks whether to switch it on. |
| Operator (of a post office) | Someone who runs a post office: approves accounts and gives codes. |
| Partner | Another gateway this one forwards mail to by radio when it has no Internet. |
| Post office | The server that keeps your mailbox and exchanges email with the world. |
| Queued | Sent through a gateway with no Internet and not yet confirmed by your post office. |
| Radio link | A link a post office's operators set so that mail for another post office goes by radio, through both gateways, when the Internet does not deliver it. |
| Role mailbox | An account several licensed operators share, such as a club's. |
| Session | One radio contact between two stations. |
| SSID | A suffix after a callsign, such as `-2` in `KK4ODA-2`. A computer can answer P2P calls at SSIDs of its callsigns. |
| Standby | A second server that keeps an hourly copy of a post office and can take over when the main server is lost. |
| Station with no Internet | A RadioPost Gateway that runs its own post office on the same computer, for a place with no Internet. |
| Station to station | Mail sent directly between two RadioPost stations, with no gateway. Also called P2P. |
| Terrain | The elevation of the ground, fetched in tiles of a degree square, for judging VHF paths. |
| Tuner tone | Ten seconds of steady carrier, for setting an antenna tuner on the channel picked. |
| Trustee | A user the post office's operator names to make codes for a role mailbox's volunteers. |
| Usual gateway | A gateway you named in Setup, which gets copies of your mail ahead of time. |
| Waiting | What waited at your post office at your last call to a gateway. |

## 40. Quick reference

**Send and fetch mail**

1. **Write**, fill in **To**, **Subject** and **Text**, **Put in outbox**.
2. **Choose a gateway**, **Choose** one. Or keep the last one you called, shown in **Call**, or
   pick another you called under **▾**.
3. Pick its **Channel**: the radio is tuned there at once if Aether can, and the call goes at its
   bandwidth. **Tuner tone** if needed.
4. Set **Fetch**. Listen that the frequency is clear.
5. **Call**. Watch the card at the bottom right.
6. Read your new mail in the **Inbox**.

**Station to station**

1. Agree on a frequency. The one who answers types it in **Dial, MHz** and clicks
   **Listen for P2P**, which tunes there and answers 500 and 2300 Hz calls, or answers
   **Listen for P2P** when RadioPost asks at start. It stays on until clicked again.
2. The other chooses **P2P (another client's station)**, types the callsign, the **Dial, MHz** and the
   **Bandwidth**, or picks a station heard or called before under **▾**, then **Call**.
3. With a station that runs a gateway, call its operator's own callsign, not the gateway's.
4. Later, with the Internet: **Send session reports**.
5. To be listed by the stations listening: **Beacon**, which repeats while you listen, or **▾**
   beside it and **Send a beacon now**.

**Alert a station**

1. Once: **Alerts and reports**, add a circle with the keyword you agreed, and read your checks
   to each other.
2. **Send an alert**: the **Circle**, the callsign in **To** (empty for everyone), one line,
   **Send alert**.
3. Watch it become *heard*, *seen* and *answered*.

**Add a callsign**

1. **Setup**, **Add another callsign**.
2. **I have a code** and **Enroll**, or **Apply for an account** and **Apply**.
3. Keep RadioPost open with that callsign chosen until it says *Approved*.
4. Choose the callsign at the top before each session.

**Approve an applicant** (post office operators)

1. Choose your own callsign at the top. Click **Post office**.
2. **Applications**: read the licence check.
3. **Approve** (tick **Role mailbox** first for a shared one), or **Decline…** with a reason.

**Start a gateway**

1. Aether running and keying the radio itself.
2. The RadioPost client on the same computer enrolled as you.
3. RadioPost Gateway: **Setup**, steps 1 and 2: pick the **Account**, then **Register with …**.
4. **Start**. The badge says *Listening*.
5. On another modem, such as Data2G: the modem's port with its name in front in **Modem**, such
   as `data2g://127.0.0.1:8300`, and **The modem does not check the band rules: I do** ticked.

---

# Appendix

## Where to read more

| Subject | Document |
|---|---|
| Aether HF, the modem | [The Aether operator's manual](https://github.com/KK4ODA/aether-hf/blob/master/docs/manual/manual.md) |
| Running a gateway, in more depth | [The gateway guide](../user/gateway.md) |
| Running a post office | [The post office guide](../user/post-office.md) |
| On-air tests through a gateway | [Email through a gateway](../user/on-air-gateway.md) |
| On-air tests between two stations | [Station to station](../user/on-air-tests.md) |
| How RadioPost works | [The concept](../concept/00-concept.md) |
| The protocols | [The specifications](../../spec/README.md) |
| Releases | [github.com/KK4ODA/RadioPost/releases](https://github.com/KK4ODA/RadioPost/releases) |
| Bugs and ideas | [github.com/KK4ODA/RadioPost/issues](https://github.com/KK4ODA/RadioPost/issues) |

## Keeping this manual current

This manual is part of the programs. A change to anything a user or a gateway operator sees or
sets (a window, a box, a button, a setting or its default, a message, a file kept) updates the
manual in the same commit. The rule is in `CONTRIBUTING.md`.

- **Versions.** The manual's **Version** goes up with each change, by the same rule as the
  specifications: the last number for a correction, the middle one for something added or
  changed, the first one for a reorganisation. Each change adds a row to the change log below,
  and the header's **Version** and **Updated** match its last row. `tools/check_docs.py` (CI)
  holds them to that. **Describes** is the release version: `tools/release.py bump` moves it with
  every other version in the repository, and `tools/release.py check` (CI) holds it.
- **The contents** are made from the headings: `python tools/manual/build.py toc` rewrites them,
  and `python tools/manual/build.py check` (CI) fails when they are stale, when a figure number is
  out of order, or when a picture is missing.
- **The schematics** are drawn by `tools/figures/manual.py`, with the same drawing kit as the
  concept's figures. Edit the script and run it; CI checks the SVGs match it.
- **The screenshots** are taken of the real windows with made-up data by
  `node tools/manual/screens.mjs`. Run it after changing what a window shows, look at each
  picture, and commit them with the manual.
- **The PDF** is built by `python tools/manual/build.py pdf` and attached to every release.

## Change log

| Version | Date | Changes |
|---|---|---|
| 1.0.0 | 2026-11-15 | First edition: the client, RadioPost Gateway, and how they work with Aether HF. |
| 1.1.0 | 2026-11-15 | §22: a gateway's own windows set in the Partners view, calls by itself in a partner's windows, the Next window column, and which partner gets the sessions. |
| 1.2.0 | 2026-11-15 | §13: groups of addresses, and contact files imported. |
| 1.3.0 | 2026-11-15 | §11.2, §12: **Listen** answers calls to any of your callsigns. |
| 1.4.0 | 2026-11-15 | Part 4, the post office desk: one chapter for each tab (applications, accounts, codes, mail out, other post offices, health, the server's jobs, backups and DKIM keys, settings), with screenshots. §15 points to it; Help becomes Part 5 (§35–§40), with the desk's troubleshooting, glossary words and an approval card. Figure 16 says **Listen** answers any of your callsigns. |
| 1.4.1 | 2026-11-15 | §33: restoring a backup points to the server guide's chapter 11, rewritten. |
| 1.4.2 | 2026-11-15 | Links to Aether's manual go to its new home, `docs/manual/manual.md`, and its chapters there. |
| 1.5.0 | 2026-11-15 | §8: the call box's **Channel**, and **Call** tuning the radio there and back when Aether can set the dial. §19: the badge **Not answering here**. §22: a gateway tunes to its partner's window and back. §39: three new messages. §40: the quick reference tunes by **Channel**. |
| 1.6.0 | 2026-11-15 | §18: **More modems**, and *More than one modem*: a gateway answering on several modems, one session at a time. §18 step 2: each channel's **Modem**. §19: **Modem** names them all. |
| 1.7.0 | 2026-11-15 | §7: **Form**, and sending an ICS-213 as its values alone; a form message reads as the form. |
| 1.8.0 | 2026-11-17 | Gateways that scan (W50): §8 a *scanned* channel and the call that keeps trying; §18 **Scan these channels**, and listing only channels the gateway listens on; §19 the scan on **Modem** and *When a scan stops*; §23 `scan`. |
| 1.9.0 | 2026-11-17 | From the 40 m RadioPost mail of 2026-11-17. §6, §8: **Call** is green; a channel is tuned as it is picked, the line under it says where the radio is or which dial to set by hand, **Tuner tone**, and the radio stays on the channel after the call (new Figure 13). §10: a station call's **Dial, MHz** and **Bandwidth** (new Figure 18), and P2P with a station that also runs a gateway. §19: a gateway whose scan ends registers again with the channel it stays on. §35, §37, §39, §40 to match. |
| 1.10.0 | 2026-11-17 | P2P named plainly in the call box: **Listen** is **Listen for P2P**, whose tooltip names the callsigns it answers as, and **Another client's station** is **P2P (another client's station)** (§6, §10, §11.2, §37, §39, §40; the client's screenshots retaken). |
| 1.11.0 | 2026-11-18 | Alerts and sounds (wishlist W51, W52; RP-8). §10.1 to §10.4: alerts between stations that share a keyword, circles and their checks, sending one and what it becomes, the alarm and its answers (new Figures 19 and 20). §12: *Sounds and notifications*, the levels, quiet hours, and the radio's sound card (new Figure 23). §13: **Notify** for addresses and groups. §36, §37, §39, §40 to match; the client's screenshots retaken with **Alerts** in the left-hand column. |
| 1.12.0 | 2026-11-18 | Every account gets its mailbox. §26: a postcard's mailbox and welcome come when its code is used. §27: the **Mailbox** column and **Make mailbox**, its password shown once and given off the air. §28: a code for a new address makes the mailbox and shows its password under the code. §31: Health checks that every account has its mailbox. §34, §37 to match; the desk's Accounts and New code screenshots retaken. |
| 1.13.0 | 2026-11-18 | From the 40 m sessions of 2026-11-18. §7 *Changing a message*: a message in the outbox is changed with its pencil or **Edit**, and saved in the old one's place with **Save in outbox**; what cannot be changed, and why (Figure 11 retaken with a row's pencil and trash can). §9 **Edit**; §37 its two refusals. |
| 1.14.0 | 2026-11-18 | §26: what turns an application red: a club callsign asked for by someone who is neither the club nor its trustee (the trustee is looked up too), and an **Email now** at a domain kept for examples. |
| 1.15.0 | 2026-11-18 | From the 40 m sessions of 2026-11-18. §9: a form received, by gateway or P2P, shows as the form, each label beside its value, the sender's note below it; it had shown as its text. §7 to match. |
| 1.16.0 | 2026-11-18 | From the 40 m sessions of 2026-11-18, when a second P2P call found the house's client no longer listening. **Listen for P2P** is a switch that stays on: it reads **Listening for P2P**, its lamp lit, and RadioPost listens again after every session and when Aether comes back, until it is clicked again; the **Stop** button is gone (§6, §10, new Figure 18; §37, §39, §40). The state *Waiting for the modem*. The client's screenshots retaken. |
| 1.17.0 | 2026-11-18 | From the 40 m sessions of 2026-11-18. §6: in a narrow window the parts stack in one column, the folders side by side. §7.1: there **Write**, **Reply**, **Reply all**, **Forward**, **Edit** and writing to an address open the message in a window of its own, beside the RadioPost window, or a pop-up in a browser (new Figure 12; later figures renumbered). |
| 1.18.0 | 2026-11-18 | §9: **Forward** carries a form as its text, the labels with the values and the sender's note below; it had carried the note alone, and the form's values were lost. **Reply** shows a form's text under your own; it had shown the note. |
| 1.19.0 | 2026-11-18 | From the 40 m sessions of 2026-11-18: a house station listens for days. While **Listening for P2P** is on and no station has called, messages are written, changed and deleted as usual, and a station that calls takes what is in the outbox then; **Call** and **Tuner tone** stay greyed (§7, §10, §39). The credential is renewed while the station listens (§5.4). §37: *the station is listening for P2P calls*, and an edit is refused only during a session. |
| 1.20.0 | 2026-11-18 | §9: **Print**, and a PDF by the system's print dialog; an ICS-213 prints as FEMA's ICS 213. **Save** beside each file a message carries, in the Downloads folder, never over another file (Figure 16 retaken with a file and **Print**). |
| 1.21.0 | 2026-11-18 | A tester's gateway registered with radiopost.org under his first account while he was trying his own post office, and nothing could take it off. §17, §18 step 2: **Account**, the client's account the gateway registers with, and the line that says where before **Register with …**; the form keeps what was registered. §18 *Unregistering, or moving to another post office*: **Unregister**, what it does, one post office at a time, and what keeps it from unregistering. §23: `accounts`, `register --account`, `unregister`. §24: `record.json`. §25, §27 *Gateways registered here*: the desk's **Gateways** tab and its **Unregister** (new Figure 35; later figures renumbered). §37, §40 to match. The gateway's Setup and the desk's screenshots retaken. |
| 1.22.0 | 2026-11-18 | §27: **New password** beside an account's mailbox, for someone who forgot theirs (the mail server has no reset of its own): a new password, shown once, only the password changed. §37 to match. |
| 1.23.0 | 2026-11-19 | Each program's version beside its name at the top of its window (§1, §6, §19). §12 and §18: **Updates** in **Setup**, with **Check for updates**, which asks for a newer release now instead of at the next six-hourly check. §4 and §19 to match. Figures 7 and 30, and the windows that show the top bar, retaken. |
| 1.23.1 | 2026-11-19 | §27: the desk's **Accounts** tab keeps a callsign, a date and an address whole (an address breaks only after its @), and a password shown under **Mailbox** wraps; it had squeezed the other columns until callsigns read one letter a line. Figure 34 retaken. |
| 1.24.0 | 2026-11-20 | §4: the client keeps a record of every call it places (`selection/attempts`): what was called, how the call ended and why, on this computer only. §38: attach them for a call that failed. |
| 1.25.0 | 2026-11-21 | §12 *Places and GPS* (new Figure 25; later figures renumbered): saved places by grid square or latitude and longitude, the default, the GPS read over a serial port, TCP, UDP or gpsd, and the position in use and why. §8.1: the gateways are listed by distance from that position, said beside **Places**, in place of **Your grid** (a grid square typed there becomes the place *Home*). §4, §38: the call records say where you were. Figure 13 retaken. |
| 1.26.0 | 2026-11-21 | §8.1: the Gateways page's views (*Recommended*, *Favourites*, *Recent*, *Worked from here*; new Figure 14, later figures renumbered), favourites and blocks by gateway or by channel, the last call to each gateway, the record's and the list's age, and gateways of your own; **Hours** shown under **Where**. §4: `selection/gateways.json`. Figure 13 retaken. |
| 1.27.0 | 2026-11-21 | RP-5 1.4.0's `listens` and `seen`. §8.1: under **Where**, whether a gateway listens now by its listening times, and when its post office last saw it; one not seen for two days faded. §18 step 5: **Listening times, UTC**, and **Hours** filled from them. §23: `register --listens`. Figures 13 and 31 retaken. |
| 1.28.0 | 2026-11-21 | §12 *Station profiles* (new Figure 27; later figures renumbered): power, antennas, feed line and noise at HF and VHF, every value set or assumed, the profile in use; *Places and GPS*: each place's **Station**. Figure 26 retaken. |
| 1.29.0 | 2026-11-21 | §8.1 *The map* (new Figure 15; later figures renumbered): the gateways of the view on a map of the world with you, the night side and the Maidenhead grid; a gateway picked in the list or on the map, its great circle, distance and bearing; zoom, pan, **Fit** and **World**; **Save a place from the map**. *Places and GPS*: **Add from the map**. Figures 13 and 27 retaken. |
| 1.30.0 | 2026-11-21 | RP-5 1.5.0's `site` and a channel's `station`. §18 step 2: each channel's **Station** (power, antenna, height, gain, where a beam points) and the gateway's **Site** (latitude, longitude, antenna height), which must be in its grid square. §23: `register --site` and `--station`. Figure 33 retaken. |
| 1.31.0 | 2026-11-21 | VHF paths over the terrain. §8.1: a gateway's distance is to its site when its record gives one; FM channels; *The terrain of a VHF path*: the line under a VHF channel, **Terrain**, the profile, the budget each way, **Your antenna**, fetching the tiles (new Figure 16). §12: **Terrain** (new Figure 30), **Prepare this area**; Station profiles' VHF side is what a path is worked out with. §39: Fresnel zone, Link budget, Terrain. Later figures renumbered. |
| 1.32.0 | 2026-11-21 | §8.1: *The terrain map*, the VHF gateways of the view over a hillshade of the terrain held, each path in the colour of its chance and marked where it is obstructed, picking shared with the list and the world map, and the data's notice under it (new Figure 17; later figures renumbered). |
| 1.33.0 | 2026-11-21 | §8.1: a VHF path with ground close to an antenna is *less certain*, says where, and has its chance read against a 14 dB spread. |
| 1.34.0 | 2026-11-21 | §8.1: *The chance on an HF channel*, VOACAP both ways at this hour read through Aether's measured ladder, with the rate each way, what is assumed and why a channel is not predicted; Figure 13 retaken with them. |
| 1.35.0 | 2026-11-21 | §8.1: *Another time*, the **At** picker: the gateways judged for an evening, a morning or any date and hour, and what is assumed then; Figure 13 retaken with it. |
| 1.36.0 | 2026-11-21 | §8.1: *What your own receiver heard*, hf-predict's FT8 of the last hour toward each gateway under its HF channel, raising the band's chance when three stations or more were heard; Figure 13 retaken with it. |
| 1.37.0 | 2026-11-21 | §8.1: the VOACAP engine comes with the installers, with NTIA's notice; where the command-line panel looks for it. |
| 1.38.0 | 2026-11-21 | §8.1 *What your calls teach*: an HF channel's line worked out with what your calls taught once you have called the gateway on that band, a VHF channel's line under its terrain, what each kind of call teaches; **Details** beside each gateway, the model, what was learned and what was measured side by side (new Figure 16; later figures renumbered); the warning when your own station looks at fault; forgetting, by gateway, place, day or everything, with **Undo** and **Show forgotten calls** (Figure 14 retaken). §4: `selection/learned.json` and `selection/forgotten.json`. §37: the station's warning. Figure 13 retaken with **Details**. |
| 1.39.0 | 2026-11-21 | RadioPost Gateway reports its status to its post office (RP-5 1.6.0): Setup's **Report its status to its post office, for anyone to see** (section 18), what it says and when under *Its status, for anyone to see*, the line under **Registration** (section 19), and `status --off` (section 23). Figures 37 and 38 retaken. |
| 1.40.0 | 2026-11-21 | §10: an alert goes on a **Dial** (the other station's gateway channel predicted best, the circle's watch dial, or where the radio is), the radio tuned there; copies sent while the other station's gateway scans round; a circle's **Watch dial, MHz**, and the red line when the radio or the gateway's scan is not on it; answers go on the dial the alert was heard on, shown in the alarm, and **Call back** fills **Dial, MHz** with it (RP-8 0.2.0). |
| 1.40.1 | 2026-11-21 | From the session of 2026-11-21. §6: in a narrow window **Call** and **Listen for P2P** are as wide as their words, as **Write** and **Setup** are; they had stretched across the window. Figure 12 retaken. |
| 1.40.2 | 2026-11-21 | **Call** is as wide as its word in the left column too, under **Fetch**; **Listen for P2P** still spans the column. §6 reworded. Figures 5, 6, 7, 9, 10, 11, 13, 19, 20, 21, 22, 24, 25 and 27 retaken. |
| 1.41.0 | 2026-11-21 | §8.3: the session card's colours. The arc that spins while calling is amber and blue once in session, no longer the colour of transmitting; the ring of the way not moving is faded; at the end both rings are green, amber or red by how the session went. Figure 20 retaken. |
| 1.42.0 | 2026-11-23 | **Call** remembers each kind of call. §6, §8.2: choosing **A gateway** brings back the last gateway called, on the channel it was called on, or the one you had put there before switching; **▾** lists the gateways called before, newest first, and picking one tunes its channel. §10: choosing **P2P** brings back the last station called with that call's dial and bandwidth, and **▾** lists the others (new Figure 26; later figures renumbered). §40 to match. Figures 19 and 25 retaken. |
| 1.43.0 | 2026-11-23 | §8.3: the session card's **Stop calling**, **Disconnect** and **Abort**; nothing is lost, the state reads *Stopped* and the card ends amber; closing the window aborts a call or a session before RadioPost closes. §10: **Disconnect** ends a session you answered, and the station listens on. §37: two rows. Figure 20 retaken. |
| 1.44.0 | 2026-11-23 | Section 19: RadioPost Gateway's *Session under way* box has **Disconnect**, then **Abort**, and **Stop calling** for a call to a partner: each ends that session only, and the gateway goes on answering; what **Sessions** says of it. Figure 40 retaken. |
| 1.45.0 | 2026-11-23 | Section 10, station to station: a call to a station whose gateway scans the frequency called keeps trying as long as the gateway's scan. A 500 Hz call on 7.101 MHz to a station scanning three channels made its tries while the radio was on the others (Aether's report of 2026-11-23). |
| 1.46.0 | 2026-11-23 | Aether's names, as Aether 0.2.0-beta.173 says them: its *Host programs* are **External programs**, to leave unchecked for RadioPost, its radio control *Host* is *External program*, and its Setup step 1 shows the **Aether callsign** (for Aether standalone use). Section 3 and section 35 say so, and that a listening station runs Aether's own **Bandwidth**. |
| 1.47.0 | 2026-11-24 | From the portable's sessions of 2026-11-23. Section 10: **Listen for P2P** tunes the radio to **Dial, MHz** first (unless the station scans its gateway's channels), Aether runs 2300 Hz while it listens and answers 500 Hz calls too, and the line under the switch says where and how the station answers (Figure 24 retaken); a station call shows the band predicted from the station's gateway's site, amber when unlikely to work (Figure 25 retaken); a P2P call to a listed gateway's callsign is not placed, its message offering the station's own callsign. Section 35: the bandwidth while listening. Troubleshooting and the short guide to match. A 2300 Hz call to a home station a profile had left at 500 Hz went unanswered, and three calls on 40 m after dark were heard by nobody. |
| 1.48.0 | 2026-11-24 | Sections 6 and 9: a paperclip marks a message with files in the folders, faded when its files are held at the post office; in **Waiting** it marks one whose files are held. Rest the mouse on it to see how many and how large. Figures 7, 11, 20, 22 and 28 retaken. |
| 1.49.0 | 2026-11-24 | Addresses are written in lowercase everywhere (RP-0 1.5.0 §6.2). Section 5: the address applied for or enrolled with is written in lowercase, and the refusal table no longer blames capitals. Section 7: To and Cc are written in lowercase. Section 13: the address list keeps one entry an address, and an older list holding `Ana@…` and `ana@…` reads as one. The client had kept them as two addresses. |
| 1.50.0 | 2026-11-24 | A gateway call goes at its channel's bandwidth. Section 8: the call asks Aether for the bandwidth listed with the channel picked, whatever Aether's own **Bandwidth** says, and the log says it; the step that told you to set Aether's bandwidth is gone; on a long call to a scanned channel, Aether may move a 2300 Hz call to 500 Hz, and the log says so. Section 35, troubleshooting, the glossary and the quick reference to match. A call picked on *7.101 MHz, 2300 Hz* had gone at the 500 Hz Aether was set to. |
| 1.51.0 | 2026-11-24 | Forms for most jobs, step 2 (RP-2 1.4.0). §7: the forms RadioPost holds, FEMA's ICS 202, 204, 205, 205A, 206, 208, 210, 211, 213, 213 RR and 214 and its own Check-In, Check-Out, Communications Log, Damage Report, Position Report, Situation Report and Storm Report; a position filled from the station's and what goes; dates and times in UTC; check boxes; numbers with units; tables (new Figure 11; later figures renumbered; Figures 9, 10 and 13 retaken with the longer **Form** list). §9: every ICS form prints as FEMA's paper form; a form's headings and tables in the reader. |
| 1.52.0 | 2026-11-24 | Forms for most jobs, step 3. §9.1 *Reports*: the forms with positions on a map and in a list, by form and age, coloured by one of the form's choices, opened on OpenStreetMap, and saved as CSV or GeoJSON in the Downloads folder (new Figure 24; later figures renumbered). §6: **Alerts** and **Reports** among the folders. §7: an emailed form has a map link for each position (RP-6 1.3.0). The client's screenshots retaken with **Reports** in the left-hand column. |
| 1.53.0 | 2026-11-24 | Forms for most jobs, step 4 (RP-2 1.5.0, RP-5 1.8.0). §7: a group's own forms, held like RadioPost's and handed to your post office. §9: **Get the form**, for a form this computer does not hold, from your post office or the sender's. §12 *Forms kept here*: **Import a form…**, **Export** and **Remove**, and the forms handed to the post office (new Figure 37; later figures renumbered). |
| 1.54.0 | 2026-11-24 | Forms for most jobs, step 5 (RP-8 0.3.0). §10.5 *Send a report*: a form with a position sent by broadcast to a circle, once or again every 10 to 60 minutes while the window is open, its position brought up to date, for four hours at most; nobody answers it (new Figure 31; later figures renumbered; Figure 29 retaken with the card folded). §9.1: reports sent and heard by broadcast in **Reports**. |
| 1.55.0 | 2026-11-26 | §9.2 *In a mail program*: reading the RadioPost mailbox on the Internet in Thunderbird, Outlook or a phone's mail app, with the mailbox's password from the welcome email or the operator, IMAP on 993 and SMTP on 465; what the mail program and the radio share (read marks, the Sent folder, **Skip mail I have read in a mail program**, the accept list); mail written there to another RadioPost user goes on the air as third-party traffic. §12 *Usual gateways* links to it, and §37 has two rows for it. The client fetches mail only by radio, and the manual had never said how to read it on the Internet. |
| 1.56.0 | 2026-11-26 | §9.2: the settings are Thunderbird's manual configuration, field by field (**Protocol**, **Hostname**, **Port**, **Connection security**, **Authentication method**, **Username**) for the incoming and the outgoing server; a user setting up Thunderbird was asked for a hostname the table had called the server. |
| 1.57.0 | 2026-11-26 | §9.2 *Mail to another RadioPost user*: mail written in a mail program to a user of the same post office is refused when it is encrypted or has a program attached (RP-6 1.4.0 §2.6), the mail program shows the refusal's words, and nobody on the message gets it. The post office had taken such mail and put it on the air. |
| 1.58.0 | 2026-11-26 | §18 *More than one modem* becomes a section of its own, after step 3: the adapters and their ports; Aether and Mercury on one radio step by step (rigctld for both, Mercury on ports 8400, 8401 and 8410 and keyed through rigctld, its adapter, **More modems**, **The modem does not check the band rules: I do** ticked, a second channel on Aether's dial, no scan; new Figure 43; later figures renumbered); a modem on a second radio. Step 1: tick that box with more modems. §37: the gateway's two lines about a modem in **More modems**. |
| 1.59.0 | 2026-11-26 | From setting up Aether and Mercury on KK4ODA-1's FTDX10. §18 *Aether and Mercury on one radio* walks it through on Windows: freeing the CAT port, Hamlib and the radio's model number, rigctld and its check with `rigctl`, Aether's **Radio control** and **Key 1 s**, Mercury's card IDs from `-z` (single quotes in PowerShell), its keying test with `-Q`, its `mercury.ini`, the firewall and port 10000, Aether's waterfall as the check that the card is shared, the gateway's messages at each step, and *also listening on …* as the proof that Mercury answers. *Starting them with Windows*: a startup file for rigctld, Mercury and the adapter, in that order, and how to try it. §4: opening 0.1.0-beta.40's Windows tools archive, which is a tar archive. §8.4 *Calling with Mercury*: Mercury keyed by the radio's interface, its adapter, **Modem**, and that **Channel** does not name a channel's modem. §19: **Modem** repeats Setup. §37: three more rows. |
| 1.60.0 | 2026-11-27 | A channel names its modem, and **Channel** offers the modem's own. §6: **Modem** for another modem. §8.1: a channel's words name the modem the gateway answers on there (a gateway with two modems can list one dial twice), and **Channel** offers only the channels of the modem in **Modem**, which RadioPost asks its name, or all of them, with a line saying so, when the gateway lists none for it. §8.4: Mercury's channels only. Figures 14 and 20 retaken. |
| 1.61.0 | 2026-11-27 | §8.4 and §18 *More than one modem*: Mercury has carried RadioPost on the air, and KK4ODA-1 answered on Aether and Mercury at once (27 November 2026, 7.101 MHz, 2300 Hz); they had said only Aether had. |
| 1.62.0 | 2026-11-27 | Section 19: the **Sessions** table's **Result** says how each session ended in words of its own (*Completed*, *Cut short*, *Link lost*, *Timed out*, the refusals, what you ended, a partner call's failures), in colour, with more in its tooltip; it had said *over* for a session done and for a link lost alike. Figure 44 retaken. |
| 1.63.0 | 2026-11-28 | The stations your modem heard (RP-4 1.7.0, wishlist W59). §10: in P2P, **▾** beside **Call** carries how many stations were heard in the last half hour and lists them by where they were heard, with strength, age, what was heard, whether a beacon's station answers calls, its distance and bearing, and *P2P worked*; the stations called before follow; typing narrows the list. §40 to match. Figure 28 retaken. |
| 1.64.0 | 2026-11-28 | Beacons (wishlist W59). §10: **Beacon** beside **Call** in P2P, its menu's **Send a beacon now** and **Position in the beacon**, the line under **Listen for P2P**, and what a beacon says (new Figure 29; later figures renumbered). §39 *Beacon*, §40 step 5 of *Station to station*. Figure 27 retaken taller, with **Beacon**. |
| 1.65.0 | 2026-11-28 | Repeating beacons (wishlist W59). §10: **Beacon** is a switch that repeats the beacon every 10, 15, 30 or 60 minutes for four hours at most, counted from when your callsign was last on the air; its menu's **Repeat**, **Only while listening for P2P**, **Next**, **Last** and **Repeats until**; what it waits for and when it stops. Figure 29 retaken. §40 step 5. |
| 1.66.0 | 2026-11-28 | Positions and favourites (wishlist W59). §10: a station's details from a right click or Shift+F10 on the list, **Pin to the top** and its star, **Show on the map** (new Figures 30 and 31; later figures renumbered); a station call predicted where the station's beacon said it is when no gateway is listed. §8.1: a gateway your modem heard says when. §12: *A favourite station heard again after three hours* among the sounds, none at first. Figure 28 retaken with a favourite, Figure 40 with the new sound. |
| 1.66.1 | 2026-11-28 | Section 12, *Terrain*: the card follows the position in use. It had kept *Where you are is not known* and **Prepare this area** greyed after a place was saved, until Setup was opened again. |
| 1.67.0 | 2026-11-28 | Section 6: the border above the log and the border to the right of the left column move. Drag them, or use the arrow keys; a double click puts them back, and RadioPost keeps both sizes. The window's screenshots do not change: the borders look the same until the mouse is on them. |
| 1.68.0 | 2026-11-28 | Section 10.2: each circle's keyword is kept, hidden; **Show** and **Hide** in the circle's new **Keyword** column, *Not kept* for a circle added before, and its keyword typed again to keep it. **Delete** in a circle's row (it was a trash can that showed only under the pointer) and what it stops. Figure 32 retaken with Family's keyword shown. |
| 1.69.0 | 2026-11-28 | The manual and the licences installed with the programs. §1, *Which version this is*: releases after 0.1.0-beta.41 install this manual as a PDF with the client, RadioPost Gateway and the tools archive. §12: **Setup**'s **Manual and licences** (**Open the manual**, **Licences**), and §18 the same in the gateway's Setup. |
| 1.70.0 | 2026-11-28 | Section 19, RadioPost Gateway's window: the border above the log moves, as in the client (1.67.0). Drag it, or use the arrow keys; a double click puts it back, and the gateway keeps the height. The window's screenshots do not change. |
| 1.70.1 | 2026-11-28 | Section 10, *The stations your modem heard*: a station shows in **▾**'s list and its number within about a second of the modem hearing it. They had waited up to 15 seconds, while Aether's own list showed the station at once. A new station in the open list joins the end of its group, as this section said; it had gone to the list's end, below **Show on the map**, whose count now moves too. |
| 1.71.0 | 2026-11-28 | Section 10: *Beacon sent · rung 0 · 400 Hz* beside **Beacon** for 15 seconds after a beacon goes; a heard beacon reads *beacon (rung 0, 400 Hz)* and the bandwidth its station runs *runs 2300 Hz*; the line under **Listen for P2P** says *for calls at 2300 and 500 Hz* (Figures 26, 28, 29 and 30 retaken). On the air the day 0.1.0-beta.41 came out, the listening station's 2300 Hz was read as the width of its beacon, which is 400 Hz at either bandwidth (RP-4 1.9.0). |
| 1.71.1 | 2026-11-29 | Section 37, *Troubleshooting*: the radio that stays in transmit after a call, a beacon, the tuner tone or a session. RF in the CAT cable can garble the release; Aether 0.2.0-beta.185 checks every release and sends it again, and warns when the radio is set above Setup's power (on the air from the mobile, 2026-11-28, at 200 W). |
| 1.72.0 | 2026-11-29 | The client's lines read as sentences, each saying what to do when something is missing. Section 10, the P2P call's line: *40 m: unlikely to work. A call connects on about 12 % of days at 00Z. This assumes KK4ODA is where KK4ODA-1 is, 95 km away. 80 m (3.590 MHz) does better: 86 % of days.* When nothing can be predicted it says only why; it had begun *This dial to KK4ODA, predicted at KK4ODA-1's site* and then said nothing was predicted. Section 8: each HF channel *connects on about 98 % of days at 20Z*, *nearly every day* at 100 %, a line worked out from your calls ends *adjusted by your past calls*, *No HF prediction* in place of *HF not predicted*, and what your receiver heard begins *Your receiver decoded FT8* or *Your receiver heard no FT8*; a VHF path's line *No terrain check* or *Terrain not downloaded yet*; the line under **Channel** *N2CALL-5 lists only Aether HF channels. It will not answer a call from Mercury.* Section 8.2: *Set the radio to … MHz USB by hand: your modem cannot change the frequency*, and *Could not tune the radio to … MHz: …*. Section 10: *Listening for calls to KK4ODA on 7.103 MHz, at 2300 or 500 Hz.*, *Only 500 Hz calls are answered*. Figures 14, 26, 27 and 29 retaken. |
| 1.72.1 | 2026-11-29 | Section 10, *The stations your modem heard*: a station using one of your own callsigns is listed. It had been left out, so the home station beaconing as KK4ODA never showed at a mobile that also has KK4ODA, though Aether heard every beacon. Gateways are still left out. |
| 1.73.0 | 2026-11-29 | RadioPost Gateway's window reads as sentences too (section 19). **Modem**: *Listening for calls to KK4ODA-1 since …*, *Scanning 3 channels, now on 7.101 MHz. A caller must keep trying for 40 s to reach the gateway.*, and the reason the gateway does not answer outside the segments, with a capital. **Post offices**: *the gateway can log in*; *Checked once the gateway is started.* **Registration**: *Registered with radiopost.org's post office as …. Credential 1187 is valid until …*, and *Last status sent to radiopost.org: Listening, …* in place of *Status: reported to …*. **Held**: *This gateway does not hold copies placed ahead (Setup).* The first window says what it needs: *This gateway needs a callsign and a modem before it can start.* A window's channel names its modem as *Aether HF*, not *aether*. Section 8, the client's **Gateways** page: *Nearest first. Each channel shows what your past calls there taught; a later version will sort by it.* Figures 18, 44, 47, 48 and 49 retaken. |
| 1.74.0 | 2026-11-29 | Section 10, *The station that calls*: a station takes only mail addressed to its own RadioPost address, and the log now says which messages stay in the **Outbox** and why: *"Test" does not go to KK4ODA: it is addressed to kk4oda@gmail.com.* A message to a Gmail address had sat through a P2P session with nothing said. |
| 1.74.1 | 2026-11-30 | Section 8.3, the session card: its lines name the message crossing, *Sending 1 of 1*; they had counted the messages already across and read *Sending 0 of 1* while the only message went. Once the session ends they say *Sent* and *Received* with how many crossed whole. Figure 21 and the README's picture of a session retaken. |
| 1.74.2 | 2026-11-30 | Section 10.5, *Send a report*: the position is filled with where your station is each time you open the card, and when you come back to **Alerts** with it open; a position you typed stays, and an empty box is filled again. It had been asked once, when **Alerts** was first shown, so a GPS with no fix then left the box empty until another form was chosen. |
| 1.75.0 | 2026-11-30 | Three names in the client change. The folder **Alerts** is **Alerts and reports**, since it also sends reports to a circle (§6, §10.2, §10.5, Figure 32). **Reports** is the **Reports map** (§6; §9.1, now *Reports map*; §10.5). **Send reports**, under the Station box, is **Send session reports**, since the window now has two kinds of report (§10, Figure 25, the short guide). §6: the left column is never narrower than 220 pixels, so each folder's name and count stay on one line. Figures 5, 6, 7, 9, 10, 11, 12, 13, 14, 21, 22, 23, 24, 32 and 33 retaken with the new names. |
| 1.76.0 | 2026-11-30 | Section 9.1, *Reports map*: **Fit** shows at least 10 degrees of longitude across (about 925 km at Atlanta's latitude), where coasts and the named Maidenhead squares show. It had zoomed in to about 5 km, where the map was one flat grey with often no grid line. **+** and the mouse wheel still zoom in to about 2 km. A square or subsquare cut by the map's edge is named at the edge, so the one in the middle is always named. Section 10: the map of the stations heard has **Fit**, **+** and **−**; it fits to 10 degrees at the least (it had stopped at 20) and zooms in to about 2 km (it had stopped at about 370 km). A station's details have **Show on the map** when its beacon gave a position: the map opens on that station, 2 degrees across, its dot picked. Figures 24, 30 and 31 retaken. |
| 1.77.0 | 2026-11-30 | A report to one station is answered (RP-8 0.5.0, the author's decision). Section 10.5, *Send a report*: the station named in **To** says *heard* by itself as soon as the report arrives, as for an alert, unless **Answer by itself** is unticked there; RadioPost then says *N3CALL has heard your report*. A report to everyone in the circle is still not answered. Section 9.1: a report you sent by broadcast reads *To* and the station, and one sent to one station says *heard* and the time, *not heard yet*, *waiting for the modem* or *not sent*, in the list and under the map. Sections 10.2 and 36: **Answer by itself** answers such a report too. Figure 24 retaken. |
| 1.77.1 | 2026-11-30 | Figure 25, *Station to station*: station B's box says **Listen for P2P** answers every call until switched off. It still said the switch answered one call and then stopped, as it did before 2026-11-18; section 10's steps were already right. |
| 1.78.0 | 2026-11-30 | Lists (RP-5 1.9.0 §6.9; wishlist W60): §13 *Lists*, an address at the post office whose mail goes to its members, written to by its senders and kept by its owners; **Refresh**, writing to one from **To**, an owner's changes, its gateways, **Who has it** under Addresses and above a message sent to it, **Reply all** leaving a list out, and **Notify** for mail to a list (new Figure 42). §25, §27 *The post office's lists*: the desk's **Lists** tab, **Make list** and **Remove** (new Figure 54; later figures renumbered). §39: *List*. |
| 1.79.0 | 2026-11-30 | Email to a list (RP-6 1.5.0 §2.7): §13 *Lists*, a sender writing from an ordinary mail program, what the post office asks of the email, the refusal's words, and the list's copy a member reads by email. §25, §27 *The post office's lists*: a list's mailbox at the mail server, the **Mailbox** column and **Make mailbox** (Figure 54 retaken). |
| 1.80.0 | 2026-11-30 | From the on-air sessions of 2026-11-30. Section 8.2: when RadioPost starts, it tunes the radio to the channel in **Call**, as if you had picked it, once Aether answers, trying again every 5 seconds while Aether is not running; a station whose gateway scans keeps its scan. The client had opened with KK4ODA-1 on 7.101 MHz in **Call** and the radio on 7.268 MHz, and **Tuner tone** went out on 7.268 MHz. Section 10: the same for P2P's **Dial, MHz**. **Beacon**: a click shows at once, and the log says *beacon: repeating …* and *beacon: repeating stopped*; the switch had seemed stuck in. A tune or a tuner tone gives up after 20 seconds of silence from the modem. |
| 1.81.0 | 2026-12-02 | Section 27: **Devices** shows one line a device key, with how many credentials it holds, and **Revoke** takes them all; a gateway's line, and what revoking it does. Sections 18, 19 and 37: when a scan changes, the gateway updates its registration and keeps its credential (RP-5 1.10.0), and registers again only at a post office that takes no updates; its log says *registration updated*. The desk had listed KK4ODA-1's sixteen credentials at radiopost.org as sixteen lines, read as so many accounts. |
| 1.82.0 | 2026-12-05 | Section 18, *Data2G as well*: Data2G 1.0 as a third modem beside Aether and Mercury on one radio, keyed through the same rigctld, reached by `radiopost-vara --data2g`; the adapters table names it; **Modem** in a channel offers **Data2G**, at 500, 1200 or 2300 Hz. Section 8.5, calling a gateway with Data2G. Sections 10 and 11: Data2G hears Data2G's CQ frames, sends beacons, and carries no alerts. The adapter passed the adapter checks on two Data2G 1.0.0-beta1 joined by pipes (RP-4 1.10.0 §9.7). |
| 1.83.0 | 2026-12-05 | Section 18: *A gateway on another modem*, a gateway on Data2G alone, step by step, and on Mercury alone; *More than one modem* opens with a table of the setups (Aether alone, Data2G or Mercury alone, Aether with Mercury, with Data2G, with both, HF and VHF on two radios); *Data2G as well* no longer needs Mercury first. Section 19: *The gateway on its own, and beside the client*: the client registers the gateway and need not stay open; both on one Aether; a client call ends a gateway's scan; with more modems on one radio, stop the gateway before calling from the client. Sections 3 and 17 and the quick reference name the other modems. |
| 1.84.0 | 2026-12-05 | Section 18: *Aether, Mercury and Data2G on one radio*, the whole set-up in order, with each program's ports, the gateway's Setup for three modems, the log's lines and one `gateway-helpers.bat` that starts all five helpers (new Figure 48; later figures renumbered); *More than one modem*'s table points to it. Sections 8.5 and 18: Data2G 1.0 is a pre-release, v1.0.0-beta1, listed below v0.6.1, which GitHub marks *Latest*; an adapter that prints only its usage, ending `[--fm]`, is from before 0.1.0-beta.49. Section 4: `radiopost update` brings the tools folder up to date. |
| 1.85.0 | 2026-12-05 | Section 18: *Scanning with more than one modem*, a gateway that scans with Mercury and Data2G on Aether's radio: the scan holds on the dial where one of their calls arrives and starts again 15 s after it ends, with the log's lines; Aether 0.2.0-beta.191 and later keep the radio still while it transmits for another program; how to list the channels, and how long each modem's callers keep trying (Data2G's adapter asks for more tries; Mercury cannot be asked). **Scan these channels** takes the dials of Aether's channels, and other modems may list the same dials; *Aether and Mercury on one radio* and the three-modem set-up clear it only for the first test. |
| 1.86.0 | 2026-12-05 | §31: Health checks the settings mail programs are given at `autoconfig.` and the post office's domain, IMAP on 993 and SMTP on 465, and says so in a grey line when they are missing (the server guide 1.9.0, chapter 10). |
| 1.87.0 | 2026-12-05 | §4, §6, §18 and §35: Aether on another computer. Its address in **Modem**, its token in the new **Token** box (the client's under **Modem**, the gateway's in Setup, step 1), kept in `aether-tokens.json` and never shown again; Aether's `[control]` settings for it; what RadioPost says without the token; and `radiopost token` for the command line. §23: `radiopost-gateway modem --token`. §24: `aether-tokens.json`. |
| 1.88.0 | 2026-12-05 | §37: what the client and the gateway say when Aether on another computer wants its token, refuses the one kept, or cannot be reached. §35: the SSH tunnel to Aether's window on port 8516, as in Aether's manual. |
| 1.88.1 | 2026-12-05 | §18: install the Mercury release the callers run, since 1.9.27 connects only to 1.9.27, and 1.9.25 and 1.9.26 only to each other (RP-4 1.11.2 §9.6). A caller on Mercury 1.9.27 could not reach a gateway on an older one. |
| 1.89.0 | 2026-12-06 | Section 18: `gateway-helpers.bat` also starts Aether and RadioPost Gateway, and starts only what is not already running, so a double-click restarts what stopped; `data2g-host` is given its ports, 8500 and 8510, on its command line, since a Data2G still on its own 8300 finds Aether there and stops; scanning with Mercury and Data2G needs Aether 0.2.0-beta.191 or later. Section 19: a gateway with other modems on its radio starts from that file, not a shortcut. |
| 1.90.0 | 2026-12-06 | Sections 8.4, 8.5, 17 and 18: RadioPost and RadioPost Gateway 0.1.0-beta.52 run Mercury's, Data2G's, VARA's, ARDOP's and packet's adapters themselves, named in **Modem** or **More modems** by the modem's own port with its name in front (`mercury://127.0.0.1:8400`, `data2g://127.0.0.1:8500`), so they update with the program and there is no adapter to start; *The adapters* becomes *The modems' addresses*, which says when an adapter program from the tools is still the one to use; the set-up steps, ports table, `gateway-helpers.bat`, log lines and Figures 47 and 48 lose the adapter programs. Messages: the new log lines, and an address RadioPost runs no adapter for. |
| 1.91.0 | 2026-12-06 | Section 19, *When a scan stops*: a radio that answers nothing, because rigctld has closed or the radio is off, no longer ends the scan from Aether 0.2.0-beta.193 on; Aether waits and goes on when the radio answers again. |
| 1.92.0 | 2026-12-06 | Section 4, *Installing RadioPost*: on macOS, the app is opened the first time from **System Settings**, **Privacy & Security**, **Open Anyway**; the macOS apps now carry an ad-hoc signature. RadioPost 0.1.0-beta.51 and earlier, which carried none, are said to be damaged on a Mac with Apple Silicon, and the section gives the Terminal command that opens them. Control-click, **Open** had been the advice: it does not open an app macOS calls damaged, and macOS 15 dropped it. |
| 1.93.0 | 2026-12-07 | When RadioPost starts, it asks whether to listen for P2P: **Listen for P2P** or **Not now**, and **Ask each time RadioPost starts** (§6, §10, new Figure 27; later figures renumbered). §12: *When RadioPost starts*, whose **Ask whether to listen for P2P** turns the question off and on. §37, §39, §40 to match. |
| 1.94.0 | 2026-12-08 | Section 18, *Scanning with more than one modem*: when Data2G's word of a call comes within a second of a scan's move, the gateway holds the scan on the dial the radio just left and puts the radio back there, and the log says so. From KK4ODA-1's sessions of 2026-12-07, where 8 of 145 holds left the radio on the dial the scan had just moved to. |
| 1.95.0 | 2026-12-13 | Section 18, **Channels**: RadioPost Gateway offers **Aether FM** as a channel's modem, with 12.5 or 25 kHz, for trials of Aether's FM air; FM channels are never scanned. |
| 1.96.0 | 2026-12-14 | Section 8.2 and the message table: on an FM channel the client says *Set the radio to … MHz FM by hand*, not *USB*, and a call on Aether FM or VARA FM, a station call included, names no bandwidth (Aether FM had refused the P2P call of 2026-12-14 as *unsupported*). The message table explains *unknown-post-office* and how to add the key. |
| 1.97.0 | 2026-12-14 | The message table: when DNS gives no key for your own post office, RadioPost fetches it from the post office's address you enrolled at, when you enroll and every hour while it runs. |
| 1.98.0 | 2026-12-14 | Section 5.5: a device adds another of the owner's devices with a grant (Setup's **Add a device**, **Another of my devices**; `radiopost grant`, `enroll --grant`), RP-5 1.11.0 §6.10. Section 27: *added by a device*, and revoking a device ends its unused grants. Section 34: **Devices** (**Users add their own devices**), and the note of a test post office that approves applications by itself. |
| 1.99.0 | 2026-12-14 | Section 5.2: on a test post office that approves applications as they arrive, RadioPost takes the credential at once. |
| 1.100.0 | 2026-12-16 | Section 5: **Getting started**, which RadioPost shows the first time it opens: the address (the post office read first, only the name before the `@` typed), the modem (Aether found on this computer and its settings checked line by line, **Download Aether**), where you are, and the first call; **Set up later**, and the **Getting started** button in Setup (section 12). Section 3: Aether is named Aether, 0.2.0-beta.146 or later, 0.3.0-beta.1 or later for FM. Section 4: the first start opens on **Getting started**. New Figures 4 and 5; the later figures renumbered; Figure 39 (Setup) retaken. |
| 1.101.0 | 2026-12-16 | Section 18: *An Aether FM radio beside the HF one*, a gateway with Aether's HF radio in **Modem** and an FM radio added in Aether in **More modems** (`ws://127.0.0.1:8525/v1`), its channel's width required, never scanned, one session at a time; **Hours** are the whole gateway's. Step 2 says Aether FM is in beta from 0.3.0-beta.1 (it said a test build). Section 17: Aether is named Aether. |
| 1.102.0 | 2026-12-16 | [Section 3](#3-what-you-need): Aether's RPMI port (8600, from Aether 0.3.0-beta.6), where RadioPost talks to the modem with nothing between when Aether is on the same computer, and the log line that says so. |
| 1.103.0 | 2026-12-16 | [Section 8](#8-calling-a-gateway): with an HF and an FM Aether radio on one computer, the channels of both are offered whatever **Modem** names, and a channel of the other air is tuned, keyed and called through the radio that runs it: *Worked through Aether HF at ws://127.0.0.1:8515/v1.* An Aether's air is read from its status, so an FM radio in **Modem** is Aether FM (it had been taken for Aether HF, and an HF channel's tune and tuner tone went to it). |
| 1.104.0 | 2026-12-16 | [Section 6](#6-the-radiopost-window), [section 8](#8-calling-a-gateway): **Radio** lists the Aether radios on this computer by name and air, with **Other modem…** for the **Modem** box, in place of the **Modem** box alone; picking a gateway's channel picks the radio that runs it. Figure 9 and the Station box retaken. |
| 1.105.0 | 2026-12-17 | [Section 14](#14-when-the-internet-is-down), [section 19](#the-gateway-on-its-own-and-beside-the-client), [section 21](#your-own-mail-at-your-gateway): the gateway listens on a local link (127.0.0.1:8622) and the client on the same computer calls it there with no radio, so its operator collects the mail held for them while the Internet is down. |
| 1.106.0 | 2026-12-18 | [Section 4.1](#41-running-from-a-usb-stick), [section 12](#updates): RadioPost runs from a USB stick: a file named `portable` beside the program keeps everything in a `data` folder beside it, and updates are off there. |
| 1.107.0 | 2026-12-18 | [Section 9](#9-reading-your-mail): a held attachment too large for radio even alone says *too large to send by radio: read it by email* in place of **Ask on the next call**; what a gateway says during a call shows on screen as *The gateway says: …*. |
| 1.108.0 | 2026-12-18 | [Section 8.1](#81-choose-a-gateway): a running bar while the terrain map is drawn (*Drawing the terrain…*) and while a path is worked out (*Working out the path…*). |
| 1.109.0 | 2026-12-18 | Section 5.5: **Add a device** shows the grant as a QR code too, for RadioPost for Android to scan. |
| 1.110.0 | 2026-12-18 | [Section 4.2](#42-a-stick-of-your-ham-programs-radiopost-flash): RadioPost Flash, one program file that copies RadioPost, Aether, Winlink Express, VARA HF, VARA FM and VarAC to a USB stick, set up, and starts them on another Windows laptop without administrator rights, with the radio interface's COM port and sound card written in. |
| 1.111.0 | 2026-12-19 | [Section 4.2](#42-a-stick-of-your-ham-programs-radiopost-flash): a program started from the stick shows *Starting* on its tile for a minute, since a program read from a USB stick opens slowly; a VARA window that would open off the laptop's screen is put back on it. |
| 1.112.0 | 2026-12-19 | [Section 4.2](#42-a-stick-of-your-ham-programs-radiopost-flash): Flash copies JS8Call, fldigi, flrig (one copy for each radio its shortcuts name), flmsg, CHIRP and Graywolf too, with the settings they keep outside their folders; JS8Call's settings are put in the laptop's folder while it runs and taken back after; its program file on the stick is `Start here - RadioPost Flash.exe`; a refresh says what changed for each program. |
| 1.113.0 | 2026-12-19 | [Section 8.3](#83-during-the-session): the session card says *Waiting for the gateway's reply…* and counts the seconds once your mail is across and nothing is coming in, and estimates the time left from your recent sessions before the modem gives a rate. [Section 9](#9-reading-your-mail): the Waiting folder's **Time** column, about how long each message takes to come. |
| 1.114.0 | 2026-12-19 | [Section 4.2](#42-a-stick-of-your-ham-programs-radiopost-flash): Flash shows what it is looking for and what it has found while it looks; JS8Call is no longer copied (security software stopped it from a stick) and a refresh takes it off; Graywolf's empty window, and Flash opening its page. |
| 1.115.0 | 2026-12-19 | [Section 4.2](#42-a-stick-of-your-ham-programs-radiopost-flash): Graywolf's window from the stick shows what it hears, as at home (0.1.0-beta.75 left it empty). |
| 1.116.0 | 2026-12-19 | [Section 19](#19-running-the-gateway): the gateway's **Sessions** list shows each session's **Frequency** and **Modem** (with the link's bandwidth). |
| 1.117.0 | 2026-12-21 | [Section 38](#38-reporting-a-problem): **Report a problem…** and **Suggest a feature…** in Setup (*Problems and ideas*) and in the Android app's *App* settings open RadioPost's GitHub forms filled in with what the window shows, the log lines optional (new Figure 65). |
| 1.118.0 | 2026-12-21 | [Section 19](#19-running-the-gateway): a caller that typed text to the gateway (a chat program, or another mail system's) is shown as *Refused: it sent text, not RadioPost*, not *too-large*. |
| 1.119.0 | 2026-12-23 | Section 5: the welcome email after an approval says that no code is needed and nothing is typed, that RadioPost takes the account by itself on the computer that applied, and that its password is for a mail program only. A new user had looked for a code to type. |
| 1.120.0 | 2026-12-24 | Section 33, *Backups*: a standby server shows in the list of computers the backups go to, Health fails when it has not asked for a copy in 26 hours, and **Forget** takes it away (the server guide's chapter 17). |
| 1.121.0 | 2026-12-24 | Section 5.6: an account by radio, through a station: **By radio, through a station** in Getting started, the fingerprint to compare, **Accept without comparing**, and what RadioPost says when it fails. Setup marks a post office whose key was accepted unchecked. |
| 1.122.0 | 2026-12-24 | Section 21, *A station with no Internet*: RadioPost Gateway runs the station's own post office (**Set up a station with no Internet**, *The station is made*, the **Users** box with codes and their printed card, applications, accounts and revocation). Figure 48 retaken. |
| 1.123.0 | 2026-12-24 | Section 21: the **Backups** box of the station's Users page, **Restore a station from a backup**, and **Start the station when this computer starts**. Section 18 and section 19, *Left on its own*: Setup's **Start with the computer**. Figure 48 retaken. |
| 1.124.0 | 2026-12-24 | Section 5.7: **A station near me** in Getting started. Section 21: a station is named `radiopost-station.local` unless the operator types another, and announces itself on its networks. Figure 4 retaken. |
| 1.125.0 | 2026-12-24 | Section 21: a station's gateway answers its local link on the station's Wi-Fi (port 8623), and a laptop there calls it with no radio. Section 5.7 points to it. |
| 1.126.0 | 2026-12-24 | Section 21, *Users reading their mail at the station's computer*: Setup's **Share this computer**, *Who is using RadioPost?* with a passcode for each account, **Sign out**, **Add a user here**, and what a passcode protects. |
| 1.127.0 | 2026-12-25 | Section 37, *unknown-post-office*: RadioPost learns its post office's new key by itself and drops one no longer listed; a key added with `radiopost trust` stays. |
| 1.128.0 | 2026-12-25 | §29: Mail out shows how long each message has waited and whether it is held; **Hold**, **Retry** and **Drop**; a station with no Internet lists no mail for its own users. |
| 1.129.0 | 2026-12-25 | Section 5.4: after the post office revokes a stolen key, RadioPost renews the credential within the hour with no code. |
| 1.130.0 | 2026-12-25 | Section 5.4 and section 19: a credential that ran out while the Internet was down still renews, with no code, for 30 days. |
| 1.131.0 | 2026-12-25 | Section 33, *Backups*: Health also fails when a standby's recent mail for chosen accounts cannot be read (the server guide's section 17.4). |
| 1.132.0 | 2026-12-25 | Section 33, *Standby* (new Figure 64; Settings and Report a problem are now Figures 65 and 66): the Server tab's **Standby** box shows each standby's copy, version and check-in, asks it to **Upgrade** or **Restart** at its next check-in, chooses its recent mail, adds and removes standbys, and saves a take-over checklist to Downloads. |
| 1.133.0 | 2026-12-25 | Section 11.3 (new; Take one off is now 11.4) and section 12, *SSIDs*: a computer answers P2P calls at SSIDs of its callsigns, such as `KK4ODA-2`, set in Setup's **SSIDs** box or with `radiopost callsigns ssids`. |
| 1.134.0 | 2026-12-25 | Section 30, *A post office with no Internet*: the **Post offices** tab knows a post office by the fingerprint of its key (**Know by fingerprint**); its key is kept only when it comes on the air with that fingerprint, and **Fetched** says whether DNS confirmed it or stopped it. Figure 60 retaken. |
| 1.135.0 | 2026-12-25 | Section 12, *Copy of recent mail* (new Figure 40): a user chooses to have another post office keep their last seven days of mail, sealed to their devices. Section 14, *When your post office is down* (new Figure 48; later figures renumbered): the **Held at** folder, read with the existing credential, gone when the post office answers again. |
| 1.136.0 | 2026-12-25 | Section 7: a photo attached is made a JPEG 640 pixels on its long side (**Send photos full size** keeps it as it is), and the composer and the outbox say how long they take on the air (wishlist W3). |
| 1.137.0 | 2026-12-25 | Section 9: a reply the post office trimmed shows the message it answers, when this computer holds it (wishlist W4). |
| 1.138.0 | 2026-12-25 | Setup, Mail as files, and the reader's Save as email: mail written as and read from `.eml` files (wishlist W5). |
| 1.139.0 | 2026-12-25 | Section 13, *Role mailboxes you keep* (new), and section 27, *Accounts*: the post office's operator names trustees of a role mailbox, and a trustee makes codes for its volunteers and removes them (wishlist W11). |
| 1.140.0 | 2026-12-25 | Section 34, *Radio links* (new): a post office carries mail to another post office by radio when the Internet does not; the link is set from the other operator's card, and mail still waiting after 15 minutes also goes to your gateway, while email goes on trying. Section 29: such a recipient gets a second row, *by radio*. Figure 65 retaken. |
| 1.141.0 | 2026-12-25 | Section 34, *Radio links*: the gateway now calls the partner in its window, three tries a minute apart, and one call carries the mail both ways; the Log line that says how it went; a call cut short is tried again, and nothing is filed twice. |
| 1.142.0 | 2026-12-25 | Section 18, Step 1: **Country** offers the countries with a rules file, and the box **What this gateway may do** says what the gateway may do there; a country with no file is in safe mode. |
| 1.143.0 | 2026-12-25 | The United States rules file is checked: Setup's *What this gateway may do* says *Checked by KK4ODA* for the US; the United Kingdom file stays a draft ([Section 18](#18-setting-up-the-gateway); [Section 36](#36-the-rules)). |
| 1.144.0 | 2026-12-25 | [Section 14](#14-when-the-internet-is-down): ten cases of mail with the Internet down, each with a picture (new Figures 47 to 56; later figures renumbered), what someone does first, and how far it has been tested; the gateway's case is now *At a gateway with no Internet*. Section 2 points to it. Sections 5.6, 12, 21, 22, 33 and 34 say which features have run only in automated tests. The Internet is named plainly where the text said *cut off* or *online*. Section 2: RadioPost for Android can work Winlink. Five new words in the [glossary](#39-glossary). Sections 5.6 and 5.7 are in Part 1, as their numbers say. |
| 1.145.0 | 2026-12-29 | [Section 5](#5-getting-an-account), Getting started's modem step: the air follows the Aether in the **Modem** box until you choose one, so an FM Aether is no longer marked wrong for HF. |
| 1.146.0 | 2026-12-29 | [Section 6](#6-the-radiopost-window): a mark beside the station's state says when the modem does not answer or the channel is busy, and **Call** is greyed while the modem does not answer; a listening station whose modem stops answering now says *Waiting for the modem* within 40 seconds. A row in the troubleshooting table. |
| 1.147.0 | 2026-12-29 | [Section 10](#10-station-to-station): the line under **Listening for P2P** follows a bandwidth or profile picked in Aether's own window at once (RP-4 1.13.0). |
| 1.148.0 | 2026-12-30 | [Section 6](#6-the-radiopost-window) and [section 37](#37-troubleshooting): after Aether restarts (a profile loaded in its window), RadioPost tries it again every half second for 10 seconds, not every 5 seconds. [Section 38](#38-reporting-a-problem): `radiopost.log` names a click that waited over a second, and what it waited for. The window no longer waits for one slow request before answering the next (KK4ODA's switch from FM to HF of 2026-12-30). |
| 1.149.0 | 2026-12-30 | [Section 6](#6-the-radiopost-window): smaller type, **Setup** kept at the foot of the left column, the log wrapping long lines. [Section 8.1](#81-choose-a-gateway): the gateway list redrawn: each gateway in one block (callsign, distance, post office, place, a line of facts), each channel with its chance under it, **Details** and **Block** as links under **Choose**; the client's screenshots retaken. |
| 1.150.0 | 2026-12-31 | [Section 2](#2-what-radiopost-is): Winlink's servers refuse RadioPost for Android until Winlink lists it as a client program, and the app says so in plain words; **Use Winlink's test server (cms-z)** sends checks to Winlink's test server. |
| 1.151.0 | 2026-12-31 | [Section 22](#22-partners-forwarding-by-radio): the 40 m dials for a forwarding window corrected to 7.0999–7.1021 MHz at 2300 Hz (they read 7.0998–7.1022, which leaves Aether no room for its 50 Hz edge margin), and 7.0990–7.1030 MHz at 500 Hz added. |
| 1.152.0 | 2026-12-31 | [Section 22](#22-partners-forwarding-by-radio): **Add** refuses a window whose signal comes within 50 Hz of its segment's edge (RP-7 0.16.0), so 7.0998 and 7.1022 MHz at 2300 Hz are refused now. |
| 1.153.0 | 2026-12-31 | [Section 8.1](#81-choose-a-gateway): the window fetches the gateway list by itself when it has none, and every six hours. A call to a gateway the kept list does not hold, or holds on other channels, keeps trying 57 seconds (seven tries, about 103 seconds if nobody answers), in case it scans, and says so; with no bandwidth known it goes at the modem's own and says so. ND1J's calls to a scanning gateway had stopped after Aether's own two tries (43 s), with no list kept. |
| 1.154.0 | 2027-01-01 | [Section 19](#19-running-the-gateway): the badges **TX disabled** (the radio outside the segments: the gateway only receives, and **Modem** says so in red) and **Scan refused** (Aether's rules check refused a channel of the scan: a red line under **Modem** names it). The **Registration** card's last status names a problem sent with it, such as *Listening (not answering: outside the segments)*. |
| 1.155.0 | 2027-01-01 | [Section 18](#18-setting-up-the-gateway): a scan runs each channel at the **Bandwidth** listed with it (Aether 0.3.0-beta.47 and RadioPost Gateway 0.1.0-beta.95), the log's line for an older Aether. |
| 1.156.0 | 2027-01-02 | [Section 8](#8-calling-a-gateway): a channel of the other air is not tuned, keyed or called through the radio picked when no radio of its air answers on this computer; the line under **Channel** says which radio it needs (a 145.530 MHz Aether FM channel had been tuned through the Aether HF radio, whose FTDX10 refused it). |
| 1.157.0 | 2027-01-02 | [Section 18](#18-setting-up-the-gateway): registering checks each channel to scan with Aether's rules at its bandwidth (RP-4 1.15.0 §4.5, Aether 0.3.0-beta.50 and later), and the **Check these channels** box lists each one refused, with the dials of its band that take it and another bandwidth that would go; the channels are saved all the same. A gateway operator's channels at 7.1022 and 7.099 MHz, 2300 Hz, had been refused only when the scan started, and the gateway went minutes without scanning. |
