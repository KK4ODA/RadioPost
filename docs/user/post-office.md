# Running a post office: the server guide

**Setting up and looking after a RadioPost post office on a server of your own.**

| | |
|---|---|
| **Status** | Current |
| **Version** | 1.29.0 |
| **Updated** | 2026-12-25 |
| **Describes** | RadioPost 0.1.0-beta.87 |
| **Licence** | CC BY 4.0 |

This guide shows a club or a group how to run its own RadioPost post office: rent a server, set it
up with one program that does most of the work, test it, and look after it. It follows the steps
that set up the project's own post office, `radiopost.org`. You type commands, but you do not need
to know how mail servers work.

Once it runs, the post office is looked after from the RadioPost client's **post office desk**,
which [the user's manual](../manual/manual.md#part-4-the-post-office-desk) covers tab by tab. This
guide covers the server: setting it up, and what the desk cannot do.

## Contents

<!-- toc -->

**[Part 1. Before you start](#part-1-before-you-start)**

- [1. About this guide](#1-about-this-guide)
- [2. What a post office is](#2-what-a-post-office-is)
- [3. What you need](#3-what-you-need)

**[Part 2. Setting up](#part-2-setting-up)**

- [4. Rent the server and log in](#4-rent-the-server-and-log-in)
- [5. Run the installer](#5-run-the-installer)
- [6. Your own RadioPost and the desk](#6-your-own-radiopost-and-the-desk)
- [7. Test before going live](#7-test-before-going-live)

**[Part 3. Looking after it](#part-3-looking-after-it)**

- [8. Every day: the desk](#8-every-day-the-desk)
- [9. Users](#9-users)
- [10. Updating](#10-updating)
- [11. Backups and restoring](#11-backups-and-restoring)
- [12. Rotating the keys](#12-rotating-the-keys)
- [13. Other post offices](#13-other-post-offices)
- [14. Routes for a cut-off area](#14-routes-for-a-cut-off-area)
- [15. One mailbox: radio and mail programs](#15-one-mailbox-radio-and-mail-programs)
- [16. A backup mail server](#16-a-backup-mail-server)
- [17. A standby post office](#17-a-standby-post-office)

**[Part 4. Reference](#part-4-reference)**

- [18. Programs and ports](#18-programs-and-ports)
- [19. The setup by hand](#19-the-setup-by-hand)
- [20. The post office's settings](#20-the-post-offices-settings)
- [21. Commands](#21-commands)
- [22. Troubleshooting](#22-troubleshooting)
- [23. What is not built yet](#23-what-is-not-built-yet)
- [24. Glossary](#24-glossary)

**[Appendix](#appendix)**

- [Where to read more](#where-to-read-more)
- [Keeping this guide current](#keeping-this-guide-current)
- [Change log](#change-log)

<!-- /toc -->

---

# Part 1. Before you start

## 1. About this guide

### Which version this is

- **Version** is this guide's own version. It goes up each time the guide changes. The
  [change log](#change-log) at the end says what changed.
- **Describes** is the RadioPost release the guide is written for. It moves with every release.

The copy in the repository follows the programs as they are being built. Releases after
0.1.0-beta.21 carry their own copy as a PDF, `RadioPost-Server-Guide-<release>.pdf`, beside the
installers. To make it yourself: `python tools/manual/build.py pdf server` (it needs Chrome or
Chromium), or `html server` for a page any browser prints.

### How the guide is written

- Grey boxes hold commands. Type them on the server, as **root**, unless the step says otherwise.
  Copy them whole: most are one line.
- The examples use the project's names. Put your own in their place:

  | In the examples | Put your own |
  |---|---|
  | `radiopost.org` | Your post office's domain. |
  | `po.radiopost.org` | `po.` and your domain: the server's name. |
  | `KK4ODA` | Your callsign: the post office's operator. |
  | `postmaster@radiopost.org` | Where people write to you about the post office. |

- **Bold** is something on a screen you click or read. *Italics* is what a program says.
- A box like this one is a note you should not skip:

> **Note.** Some steps you do by hand, at your DNS host, at your server's provider, or on the mail
> server's setup page. The installer stops at each one, says exactly what to type, and waits.

## 2. What a post office is

A post office keeps its users' mailboxes and exchanges their mail with the rest of the world. It is
three programs on one server:

![The server holds Caddy, radiopost-po, Stalwart and the jobs and backups; RadioPost programs reach it over HTTPS, mail programs over 465 and 993, the world's email over 25](fig/overview.svg)

*Figure 1. What runs on a post office's server.*

- **Caddy**, the web server. It gets the server's certificate and keeps it renewed, and passes
  the post office's traffic on.
- **Stalwart**, the mail server. It sends and receives ordinary email, and keeps a mailbox for
  each user that they can also read in a mail program such as Outlook or Thunderbird.
- **radiopost-po**, the post office. It keeps the accounts, issues the credentials, takes the
  sessions gateways pass on, decides which email may come in (*the door*), and sends out as email
  what users write by radio.

Email comes in and goes out like this:

![Coming in: an email reaches Stalwart, the door decides, the post office keeps it for the radio and the mailbox. Going out: a user's session reaches the post office, which makes the email; Stalwart signs and sends it](fig/mail.svg)

*Figure 2. How email comes in and goes out.*

There is no administration page on the Internet and no administrator password. You run the post
office from the RadioPost client on your own computer: your credential is your login.

When part of the Internet is gone, RadioPost keeps mail moving in ten ways, from a user with no
Internet to two post offices linked by radio. [RadioPost when the Internet is missing](../offline/offline-cases.md)
draws each case and says how far it has been tested. Those a post office's operator sets up are
here: a standby server that takes over (case 5, chapter 17), recent mail held at another post
office (case 6, 13.2), mail that waits while the Internet comes and goes (case 7, chapter 8), and a
radio link to a post office with no Internet (case 10, 13.3). A whole post office on one computer
with no Internet (case 8) has a guide of its own, [the off-grid station](offline-post-office.md).

## 3. What you need

**A domain.** One you control at a DNS host where you can add records, such as `radiopost.org`.
Users' addresses will be `name@` that domain.

**A server.** A small virtual server is enough for a club. The pilot runs on a Hostinger KVM 1 (one
core, 4 GB) with Debian 13. Before you rent one, check these with the provider:

- [ ] **Port 25 open both ways.** Many providers block outgoing port 25 for new accounts. Some lift
  it on request, some never. Ask before you pay. Hostinger does not block it, but limits each
  server to 5 emails a minute: the setup keeps under that.
- [ ] **Reverse DNS you can set.** Each of the server's addresses must name the mail host
  (`po.radiopost.org`). Gmail is strict about it, over IPv6 too.
- [ ] **A fixed IPv4 address with a clean name.** Look it up on Spamhaus and MXToolbox as soon as
  you have it. A provider cannot get an address off someone else's block list.
- [ ] **Debian 13** (or another Linux with systemd), on an x86-64 or a 64-bit ARM machine.

**A computer of your own instead.** The post office can run at home, on a machine of your own
such as a Proxmox host. It needs the same things a rented server gives, and a home connection
seldom has them:

- [ ] **A fixed public IPv4 address**, not one that changes. Most home plans give a changing one;
  a business plan may give a fixed one.
- [ ] **Port 25 open both ways.** Most home providers block it. Without it the post office can
  neither send nor receive email.
- [ ] **Reverse DNS for that address**, naming the mail host. Only the provider can set it. A home
  address without it, or listed as a home address on Spamhaus, has its mail refused by Gmail and
  others.
- [ ] **The router passing 25, 80, 443, 465 and 993** to the post office's machine. Caddy needs
  80 and 443 from the Internet to get its certificate, and RadioPost's users reach the post office
  on 443.
- [ ] **A virtual machine with Debian 13** on the host, set up as chapter 4 sets up a rented server.
  The installer turns on a firewall (`ufw`) and runs services under systemd: a full virtual
  machine gives it both. A Proxmox container (LXC) has not been tried; its firewall may not start
  there.

A **Raspberry Pi** with 64-bit Raspberry Pi OS or Debian 13 can be that machine, with the same
connection. Take the tools archive named `linux-arm64` in place of `linux-x64` in chapter 5. The
whole setup has not yet been tried on a Pi.

If the provider gives no fixed address, keeps port 25 shut or cannot set reverse DNS, rent a
server instead, checked against the list above.

**No Internet at all.** A post office can also run on the computer at the radio, beside the
gateway, with no domain in DNS, no mail server and no Internet: its users' mail moves by radio
only. [The off-grid station](offline-post-office.md) is that setup's own guide.

**Your own computer**, with RadioPost installed ([the user's manual](../manual/manual.md#4-installing-radiopost))
and an SSH client: Windows, macOS and Linux all have one.

**Your callsign.** The post office's settings name it as the operator: whoever enrolls with that
callsign gets the desk.

**Outside the United States, the regulator's answers.** RadioPost and Aether HF read each
country's radio rules from a file written from the regulator's own text
([the files](https://github.com/KK4ODA/aether-hf/tree/master/core/aetherd/data/regulatory)). There
are two so far: the United States, and the United Kingdom as a draft that no UK amateur has checked
yet. A gateway in a country with no file is in safe mode: it hands no mail from the Internet over
the air and runs nothing unattended. Before your post office passes Internet mail to radio, settle
these with your national regulator or society, and with the operators of the gateways that will
carry its mail:

- [ ] **Third-party traffic.** May a station pass messages for people who are not licensed
  amateurs, and to stations in which countries? The file's `third_party` block holds the answer.
- [ ] **A gateway to the Internet.** Does the licence allow a station to pass messages between
  amateur radio and the Internet, and on what terms (power, who may use it, closing it down on the
  regulator's request)? The file's `automatic` block lists the conditions it found.
- [ ] **Unattended stations.** May a station answer with nobody at the radio, and in which
  segments? The file's `automatic` block gives the segments, or says nowhere.
- [ ] **Identification.** How often must a station give its callsign, and in what form? Aether HF
  identifies at the end of every session. The file does not answer this.
- [ ] **Signed, not encrypted.** RadioPost signs every message and encrypts none. Ask whether a
  signature is allowed on the air. The file does not answer this.
- [ ] **Records.** Must the station keep a log of what it passed, and for how long? The file does
  not answer this.

If your country has no file, or its file is a draft, a correction or a check by a local amateur or
your society is welcome: open an issue on
[Aether HF's repository](https://github.com/KK4ODA/aether-hf/issues) with the rule cited.

**In the European Union or the United Kingdom, personal data.** A post office holds its users'
names, callsigns, email addresses and mail, and its logs name the addresses of the email it takes
in and sends out. The General Data Protection Regulation applies to that (the UK GDPR in the United
Kingdom), and to a club as much as to a company. Before you open the post office to others, have:

- [ ] **A lawful basis** for each kind of data you keep, such as the service the user asked for.
- [ ] **A privacy notice** that says what you keep, why, for how long, and who to ask.
- [ ] **A retention rule**: how long mail, logs and backups stay, and a way to delete them. A
  standby post office and gateways that hold copies of mail keep data too.
- [ ] **A way to answer a person** who asks for their data, or asks you to delete it.

Your national data protection authority publishes guidance for small organisations (the ICO in the
United Kingdom). This note is a reminder, not legal advice.

**About two hours**, plus waiting for DNS changes to reach the world (minutes to an hour).

---

# Part 2. Setting up

## 4. Rent the server and log in

1. **Make an SSH key on your own computer**, once. In a terminal (on Windows, PowerShell):

   ```
   ssh-keygen -t ed25519
   ```

   Press **Enter** to keep the usual file. A passphrase is a good idea. The public half is the file
   ending in `.pub`, such as `C:\Users\you\.ssh\id_ed25519.pub`.
2. **Rent the server** with Debian 13. When the provider asks for an SSH key, paste the line in
   the `.pub` file. Note the server's IPv4 address.
3. **Log in** from your computer, with the address the provider gave:

   ```
   ssh root@203.0.113.10
   ```

4. **Check that outgoing port 25 is open.** On the server:

   ```
   timeout 10 bash -c '</dev/tcp/gmail-smtp-in.l.google.com/25' && echo open
   ```

   It should say `open`. If not, ask the provider to open it before you go on.
5. **Check the address's reputation** on Spamhaus and MXToolbox's blacklist check. If it is
   listed, ask the provider for another address now.

## 5. Run the installer

The installer, `radiopost-po install`, does the setup in eight steps. Each step says what it does
and why, checks whether it is done already, and does only what is left. Three steps need you for a
moment; it says so and waits.

![The eight steps: updates and firewall, the server's name, SSH by key, Caddy, Stalwart, the post office, DNS, the check; steps 2, 5 and 7 marked as partly by hand](fig/roadmap.svg)

*Figure 3. Setting up a post office.*

1. **Download the RadioPost tools** onto the server:

   ```
   curl -LO https://github.com/KK4ODA/RadioPost/releases/download/v0.1.0-beta.87/radiopost-tools-linux-x64.zip
   apt-get install -y unzip
   unzip radiopost-tools-linux-x64.zip
   ```

   On a Raspberry Pi or another 64-bit ARM machine, write `linux-arm64` for `linux-x64` here and
   in the next two steps.

2. **See what it would do**, without doing anything:

   ```
   ./radiopost-tools-linux-x64/radiopost-po install --domain radiopost.org --operator KK4ODA --contact postmaster@radiopost.org --dry-run
   ```

3. **Run it** for real: the same line without `--dry-run`.

   ```
   ./radiopost-tools-linux-x64/radiopost-po install --domain radiopost.org --operator KK4ODA --contact postmaster@radiopost.org
   ```

Each step starts with its number and name, such as `[4/8] The web server and its certificate
(Caddy)`, then the line saying why, then each command it runs (after `$`). A step already done says
*already done*. When a step needs you, it prints **By hand:** with what to do, then asks:

```
    Done? Type y and Enter to go on (anything else stops here):
```

Do what it says, then type `y` and **Enter**. Anything else stops the installer; run it again later
and it carries on where it stopped.

> **Note.** The installer makes two secrets: the door's token and the password the post office uses
> at the mail server. It keeps them in `/root/radiopost-install.json`, and shows them only where you
> must type them. Do not share that file.

If a command fails, the installer stops and names it. Put it right and run the installer again:
what is done stays done.

The sections below are the three steps you help with, and the last one.

### 5.1 Step 2: the server's name

The installer names the server `po.radiopost.org`. Mail servers check that a server's name and
address agree, so:

1. **At your DNS host**, add an **A** record: name `po`, value the server's IPv4 address
   (`hostname -I` on the server shows it first). If the server has an IPv6 address, add an
   **AAAA** record too.
2. **At your DNS host** as well, add a **CNAME** record: name `autoconfig`, value
   `po.radiopost.org`. Thunderbird and other mail programs ask `autoconfig.radiopost.org` for a
   user's settings, so that a user types only an address and a password.
3. **At your server's provider**, set the **reverse DNS** (PTR) of each address to
   `po.radiopost.org`. At Hostinger: hPanel, **VPS**, **Settings**, **IP address**, **Set PTR
   record**.

Caddy needs both names to get their certificates in step 4. Type `y` and **Enter** once all three
are in.

### 5.2 Step 5: the mail server's setup page

The installer installs Stalwart. Its first setup is a page in a web browser, which the firewall
keeps closed to the Internet. You reach it through your SSH connection:

1. **On your own computer**, in a second terminal, open a tunnel:

   ```
   ssh -L 8080:127.0.0.1:8080 root@po.radiopost.org
   ```

2. **Open** `http://localhost:8080/admin` in your browser. Sign in as `admin` with the temporary
   password Stalwart printed. To see it again, on the server:

   ```
   journalctl -u stalwart -n 200 | grep -A8 'bootstrap mode'
   ```

3. **The setup wizard**, screen by screen:

   | Screen | Set |
   |---|---|
   | 1 | **Server Hostname** `po.radiopost.org`. **Default Email Domain** `radiopost.org`. **Untick** *Automatically Obtain TLS Certificate*: Caddy has the certificate. Keep *Generate Email Signing Keys*. |
   | 2, Storage | As offered (RocksDB in `/var/lib/stalwart/`). |
   | 3, Account directory | The internal directory. |
   | 4, Logging | As offered (a log file in `/var/log/stalwart/`). |
   | 5, DNS | **Manual** DNS server management. |

   Keep the `admin@radiopost.org` password the last screen shows: it is Stalwart's administrator
   from now on.

4. **In Stalwart's administration**, make nine settings. The search box at the top finds each page
   by its name. The installer printed these with your own values; the table says why each matters.

   | # | Page | Set | Why |
   |---|---|---|---|
   | 1 | **Certificates** | A new one, both parts of type *File*: certificate `/etc/stalwart/tls/po.radiopost.org.crt`, private key `/etc/stalwart/tls/po.radiopost.org.key`. | The mail ports use Caddy's certificate, which a daily job copies there. |
   | 2 | **Listeners** | Delete `https`. Set `http` to bind `127.0.0.1:8080`. | Caddy holds 443; only Caddy reaches Stalwart's web page. |
   | 3 | **HTTP, General** | Client IP source *X-Forwarded-For*, 1 hop. | Without it every visitor seems to come from Caddy, and one person guessing passwords gets everyone banned. |
   | 4 | **Sender Authentication** | DMARC verify *strict* on port 25. | Mail that fails DMARC for a domain that says `p=reject` is refused. |
   | 5 | **Rates & Quotas, Outbound Rate Limits** | Only if your provider limits mail (Hostinger does): a new limit, no key, rate 4 per 60000 ms. | Mail over the limit waits in the queue instead of being refused. |
   | 6 | **Directory, Accounts** | An account `radiopost`, with the password the installer printed. | The post office sends users' mail out through it. |
   | 7 | **AUTH Stage, Must Match Sender** | `false` if `authenticated_as == 'radiopost' \|\| authenticated_as == 'radiopost@radiopost.org'`, otherwise `true`. | Lets the post office send as each user's address. Name both forms: Stalwart may give either. |
   | 8 | **MTA Hooks** | URL `http://127.0.0.1:8772/`; stages *rcpt* and *data*; Bearer, with the token the installer printed; timeout 30000 ms; keep *temporary failure on error*; enabled for every session (`true`). | This is the door: Stalwart asks the post office before it takes each email. |
   | 9 | **Directory, API keys** | A key with the right to create and change accounts. Keep it: you give it to the desk in [chapter 6](#6-your-own-radiopost-and-the-desk). | Each new account's mailbox is made by the post office, and a lost password replaced; it fills Sent folders and marks mail read. |

   > **Note.** The API key of setting 9 needs these rights. A key whose permissions are *Same as
   > account* (Stalwart's *Inherit*), made under the administrator's account, has them all. A key
   > given a list of its own (*Replace*) needs `authenticate`,
   > `impersonate`, `sysDomainGet`, `sysAccountCreate`, `sysAccountUpdate`, `sysAccountGet`,
   > `sysAccountQuery`, `jmapEmailQuery` and `jmapEmailGet` (to make mailboxes, give a new
   > password, check that each account has one, and see what users read), `jmapEmailUpdate`, `jmapEmailImport`, `jmapMailboxQuery`,
   > `jmapMailboxGet` and `jmapBlobUpload` (for Sent folders and read marks), and
   > `sysDkimSignatureGet`, `sysDkimSignatureQuery`, `sysDkimSignatureCreate`,
   > `sysDkimSignatureUpdate` and `sysDkimSignatureDestroy` (for rotating the DKIM keys), and
   > `jmapBlobGet` (for recent mail at a standby, section 17.4). The post office never keeps a
   > user's password.

5. **Restart Stalwart**, on the server, so it reads the new settings:

   ```
   systemctl restart stalwart
   ```

6. Close the tunnel. Back in the installer, type `y` and **Enter**.

> **Note.** From now on, Stalwart's administration is at `https://po.radiopost.org/admin`, signed
> in as `admin@radiopost.org`. You need it rarely: the desk does the daily work.

### 5.3 Step 7: the DNS records

The world finds your post office, and trusts its mail, by its DNS records. The installer prints the
RadioPost records for your domain; publish them with the others below.

![A table of the records: A and AAAA, the autoconfig CNAME, MX, two SPF records, two DKIM records, DMARC, the _radiopost record and the PTR, each with who reads it](fig/dns.svg)

*Figure 4. The DNS records and who reads them.*

1. **At your DNS host**, publish:

   ```
   po.radiopost.org.             A     (the server's address: already done in step 2)
   autoconfig.radiopost.org.     CNAME po.radiopost.org.   (already done in step 2)
   radiopost.org.                MX    10 po.radiopost.org.
   radiopost.org.                TXT   "v=spf1 mx -all"
   po.radiopost.org.             TXT   "v=spf1 a -all"
   _dmarc.radiopost.org.         TXT   "v=DMARC1; p=quarantine; rua=mailto:postmaster@radiopost.org"
   _radiopost.radiopost.org.     TXT   (what the installer printed)
   ```

   If the domain had placeholder records saying it sends no mail (a null MX, `v=spf1 -all`,
   DMARC `p=reject`), replace them with these.
2. **The two DKIM records.** In Stalwart's administration: **Management**, **Domains**, the menu
   beside your domain, **View Zone File**. Copy the two `_domainkey` TXT records (`v1-rsa-…` and
   `v1-ed25519-…`) to your DNS host. Note their names, the *selectors*: you give them to the desk
   later.
3. Leave out the zone file's **TLSA** records unless your domain is signed with DNSSEC, and its
   CalDAV, CardDAV, JMAP and `ua-auto-config` records: RadioPost does not use them. Leave out its
   `autodiscover` name too: Caddy does not answer for it. The `autoconfig` name is in the list
   above. The `_imaps` and `_submissions` SRV records help a few more mail programs find their
   settings: add them if you like.
4. Type `y` and **Enter**.

> **Note.** Start DMARC at `p=quarantine`. After a few weeks of clean reports to
> `postmaster@`, change it to `p=reject`.

### 5.4 Step 8: the check

The installer ends with the check: the post office seen from outside, as the world sees it. It
looks at the `_radiopost` records, MX, SPF, DMARC and the DKIM keys, the reverse DNS, the settings
mail programs are given at `autoconfig.radiopost.org`, the post office's signed information over
HTTPS, the door, and the mail server's submission port (it signs in and asks to send, then stops:
no mail is sent).

Each line says `ok`, `FAIL` with what to change, or `note`. The last line says `ready` when nothing
failed. DNS changes take time to reach the world: if a record you just published fails, wait a few
minutes and run the check again:

```
radiopost-po --dir /var/lib/radiopost check --dkim v1-rsa-20261110,v1-ed25519-20261110
```

Use your own DKIM selectors. They are kept, so later checks use them.

When the installer finishes it says *The post office is set up*, and prints the line that makes
your own enrollment code. Keep it for the next chapter.

## 6. Your own RadioPost and the desk

You run the post office from the RadioPost client on your own computer, enrolled as the
operator's callsign.

1. **Make your code**, on the server: the line the installer printed, with your address.

   ```
   radiopost-po --dir /var/lib/radiopost code --address facundo@radiopost.org --operator KK4ODA --name Facundo
   ```

   It prints a one-time code such as `7Q4F-AZ9K`, good for a week.
2. **Enroll**, on your computer: open RadioPost, **Setup**, **I have a code**, fill in your
   address, callsign and the code, and click **Enroll**.

   ![RadioPost's enrollment box, filled in with an address, a callsign and a code](../manual/screens/client-enroll.png)

   *Figure 5. Enrolling as the operator.*

3. A **Post office** button appears in RadioPost's left-hand column: the desk. Open it.
4. **Health**: open **DKIM selectors**, type your two selectors with a comma between them, and
   click **Save**. Every check should now pass.

   ![The desk's Health tab, every check listed](../manual/screens/desk-health.png)

   *Figure 6. The desk's Health tab.*

5. **Settings, Mailboxes**: choose **In Stalwart, by its API**. **Stalwart's address** is
   `http://127.0.0.1:8080`; **API key** is the key you made in step 9 of section 5.2. Click
   **Save**, then **Check**: it asks Stalwart without making anything.

   ![The desk's Settings tab: applications, licence lookups, mailboxes](../manual/screens/desk-settings.png)

   *Figure 7. The desk's Settings tab.*

6. **Settings, Licence lookups**: tick **Look US callsigns up in a copy of the FCC's licence
   database**, and give your QRZ account if you have one.
7. **Server, Backups**: under **On this computer, by itself**, name this computer and click
   **Turn on** ([chapter 11](#11-backups-and-restoring)).
8. **Settings, Applications**: tick **Take applications for accounts** when you are ready for
   people to apply from their RadioPost. Until then, only codes you make let anyone in.

## 7. Test before going live

Make a test account for a second callsign of yours, or a friend's, and go through these with a
RadioPost station and an ordinary email account elsewhere.

1. **An email from outside is refused** until its sender is on the user's accept list. From an
   outside address, write to the user. It is refused, saying the sender is not on the accept list.
2. **Accepted once listed.** The user adds that address to their accept list (in RadioPost's Setup,
   or by writing to it first). Send again: it is taken, and the desk's **Accounts** shows one more
   message waiting.
3. **It comes down by radio.** The user calls a gateway: the message is in the list, and comes
   down.
4. **An answer by radio goes out.** The user answers. Within a minute the answer reaches the
   outside address, with a `Radio-Path:` line in its header. The receiver's "show original" says
   `dkim=pass`, `spf=pass` and `dmarc=pass`.
5. **Large attachments wait.** Send an email with two photos of about 40 kB each: together over
   64 kB, so it comes down with both listed as held. The user clicks **Ask on the next call** on
   one and calls twice: the second call brings it, from `postmaster@`.
6. **Encrypted mail is refused.** Send a PGP-encrypted email from outside: it is refused. Send
   one from the user's own mail program to another user here: it is refused too.
7. **`postmaster@` works.** Write to it from outside: it arrives in Stalwart's mailbox for it.

When all seven pass, the post office is live. Tell your users where to apply, or give them codes.

---

# Part 3. Looking after it

## 8. Every day: the desk

The desk in your RadioPost does the daily work. [The user's manual](../manual/manual.md#part-4-the-post-office-desk)
covers it tab by tab. What to watch:

- **Your email.** The post office checks itself every hour and emails `postmaster@` when a check
  turns red, and again when all pass. It also emails you when someone applies.
- **Applications**: decide each one ([manual, chapter 26](../manual/manual.md#26-applications)).
- **Health**: anything amber or red ([manual, chapter 31](../manual/manual.md#31-health)).
- **Backups**: that a copy left the server in the last week
  ([chapter 11](#11-backups-and-restoring)).

**When the Internet goes down.** The post office hands its email to Stalwart on the same
server, so a cut of the server's Internet leaves the post office's **Mail out** empty: Stalwart
keeps the mail in its own queue and sends it when the Internet comes back. **Mail out** fills
only when Stalwart itself does not take mail. The post office tries again every 20 seconds and
gives a message up after three days. Hold a message there to keep it while you find out why it is
refused; drop it if it should never go ([manual, chapter 29](../manual/manual.md#29-mail-out)).

## 9. Users

**Applications.** With applications on, a licensee applies from their RadioPost: the address they
want, their callsign, the name on their licence and an email address. Each waits on the desk with
what the post office found of the callsign. **Approve** makes the account and its mailbox, and
emails the new user their first password and where mail programs connect. The email says that no
code is needed: the user's RadioPost, on the computer that applied, takes the account by itself the
next time it is open. The password is for a mail program only. A user whose computer no longer
holds the application needs a code (the desk's **New code**), which works for an account that
already exists. **Decline…** sends a
reason. **Send a postcard** makes a code for 30 days and a card to post to the address on the
licence: the FCC's public data has no email addresses, so the post is the address that can be
checked. When the applicant enrolls with the card's code, the post office makes the mailbox and
emails the welcome with its password, as for an approval.

**Codes.** For someone you know holds the callsign: the desk's **New code**, or on the server:

```
radiopost-po --dir /var/lib/radiopost code --address ana@radiopost.org --operator N0CALL --name "Ana Lopez"
```

A code for a new address makes the account's mailbox too, and shows its password once, beside the
code. The post office keeps no copy. Give both to the user together, off the air: by email, by
phone or in person, never in a message by radio, since nothing on the air is encrypted. A code
for an account that already exists (a new device) makes no mailbox.

**Credentials** last 90 days, and a user's RadioPost renews its own in the last 30, over the
Internet or by radio through a gateway. One that ran out during a cut, with no Internet and no
gateway call in that month, still renews for 30 days after its end, over the Internet; it logs in
for nothing else. Past that, or for a revoked device, the user needs a new code.

**Mailboxes.** Each account needs a mailbox at Stalwart, or Stalwart refuses email from outside
for it before the post office is asked: the sender gets *550 5.1.1 Mailbox does not exist*. With
**Mailboxes** set to Stalwart (chapter 6), the post office makes it whenever an account begins:
at an approval, with a code for a new address, and at a postcard's enrollment. Health checks every
account each hour and turns red for one that has none. The desk's **Accounts** tab shows each
account's mailbox; **Make mailbox** makes a missing one and shows its password once. On the
server: `radiopost-po --dir /var/lib/radiopost mailbox --address ana@radiopost.org`. Without
**Mailboxes** set, make each one in Stalwart's administration (**Directory**, **Accounts**) with
the same address.

**Lost passwords.** Stalwart has no way for users to reset a password they forgot, so they ask
you. On the desk's **Accounts** tab, **New password** beside the account's mailbox sets a new one
in Stalwart and shows it once; click it twice, since the old password stops working at once.
Only the password changes: the user's app passwords, passkeys and second factor stay. Give it on
as you give a code, off the air. On the server:
`radiopost-po --dir /var/lib/radiopost password --address ana@radiopost.org`. The user's
RadioPost devices are not affected: they sign in with their credentials, not this password.
Without **Mailboxes** set to Stalwart, set it in Stalwart's administration (**Directory**,
**Accounts**, the account).

**Who runs the post office.** The desk goes by callsign: whoever holds a credential naming one of
the post office's operator callsigns can use it. Nobody becomes an operator by applying: an
application naming an operator's callsign is refused. A code naming an operator's callsign for
someone else's address shows a red warning first.

**Gateways.** A user registers a gateway they operate from RadioPost Gateway, as one of their
accounts; the post office lists it for its users and other post offices, and issues it a
credential. The desk's **Gateways** tab lists each one with the account that registered it
([manual, Gateways registered here](../manual/manual.md#gateways-registered-here)). **Unregister**
takes one off: off the list, its credential revoked, the copies placed there dropped (the mail
stays in the mailboxes). Use it for a gateway registered here by mistake, or one whose operator
can no longer reach it; its operator can also unregister it from the gateway. On the server:

```
radiopost-po --dir /var/lib/radiopost gateways
radiopost-po --dir /var/lib/radiopost unregister --callsign N3CALL-1
```

A radio route naming the gateway (chapter 14) stays until you change it.

**A gateway's credentials.** Each registration issues the gateway a credential for its key, good
for 90 days, and the earlier ones stay good until they run out. The **Accounts** tab shows them as
one line under the account that registered the gateway, with how many there are. From
0.1.0-beta.48 a gateway whose scan changes updates its record (RP-5 1.10.0 §6.4) and gets no new
credential. A gateway of an earlier release, or one talking to a post office of an earlier
release, registers again at each change: KK4ODA-1 gathered sixteen in two weeks. They do no harm,
since they all name the same key, and they run out by themselves. Do not revoke them to tidy up:
**Revoke** on that line revokes every one, the one in use too, and the gateway stops until its
operator registers it again.

**From releases before 0.1.0-beta.28** neither the desk nor `radiopost-po` can unregister a
gateway. By hand: on the desk's **Accounts** tab, find the account that registered it; beside the
device whose callsign is the gateway's, click **Revoke**, and again. Its credential no longer logs
in. Then take its record out of the post office's state, with the post office stopped (it writes
`state.json` whole after every request), a copy kept first:

```
sudo systemctl stop radiopost-po
sudo cp /var/lib/radiopost/state.json /root/state.json.before
sudo python3 - N3CALL-1 <<'END'
import json, sys
call, path = sys.argv[1], "/var/lib/radiopost/state.json"
s = json.load(open(path))
s["gateways"].pop(call, None)
for k in ("copies", "last_poll", "acked", "forwarded"):
    s.get(k, {}).pop(call, None)
s["cut"] = [c for c in s.get("cut", []) if c != call]
json.dump(s, open(path, "w"), indent=2)
END
sudo systemctl start radiopost-po
sudo -u radiopost radiopost-po --dir /var/lib/radiopost status
```

`status` lists the gateways still registered. Writing over the file keeps its owner.

**Lists.** A list is an address whose mail goes to its members, for a group whose coordinators
send instructions to everyone during an event, as an ARES group's emergency coordinator does. Only
the list's **senders** may write to it; a message from anyone else is refused, and the sender is
told at once. Its **owners** keep it from their RadioPost: its name, owners, senders, members and
gateways ([manual, Lists](../manual/manual.md#lists)). You make it, at an address of the post
office that is no account, and name its first owners: on the desk's **Lists** tab, or on the
server:

```
radiopost-po --dir /var/lib/radiopost list --make ares@radiopost.org --name "County ARES" --owner ec@radiopost.org
radiopost-po --dir /var/lib/radiopost lists
radiopost-po --dir /var/lib/radiopost list --remove ares@radiopost.org
```

Members may be accounts here or any other address: those elsewhere get the mail as email, or
through their own post office. A member here gets it by radio as any mail, its copy placed at their
usual gateways and at every gateway the list names, so a member who reaches any of them while it
is cut off finds it there. The post office tells those gateways who is on the list, so a gateway
cut off from the Internet hands a sender's new message to the members who call it. A list's
senders and owners see who has picked up each message, for 30 days. A list's address cannot become
an account: no code or application is made for it.

**Email to a list** (RP-6 §2.7). A list's senders may write to it by email too, from the Internet
or from a mail program signed in here. Stalwart refuses an address it has no mailbox for, so making
a list makes its mailbox, as approving an account does, and `list --make` says so. Nobody signs in
to it, and nothing is kept in it: when the door takes a message for a list, it tells Stalwart to
leave the list out of the delivery (`deleteRecipient` in its answer to the MTA hook, or `discard`
when the list was the only recipient), and the post office delivers it. If the mailbox could not
be made, the desk's **Lists** tab shows **none** with **Make mailbox**, Health fails, and
`radiopost-po mailbox --address ares@radiopost.org` makes it.

The door takes an email for a list only from one of its senders, and only when the email shows it:
DMARC passes for the `From:` domain, or a DKIM signature passes for that domain; or the sender
signed in to Stalwart as that address. Each member here gets it by radio as any list mail. Members
who did not have the email itself get the list's copy by email: the email as it came, from the
list's address (`From: Maria Alvarez via DeKalb ARES <ares@radiopost.org>`), the sender in
`Reply-To:`, with a `List-Id:`. It leaves through the submission port from
`postmaster@radiopost.org`, so failure reports for dead member addresses come to the postmaster
mailbox. Members here get the copy in their Stalwart mailbox the same way. Section 5.2's setting 7 (**Must
Match Sender**) already lets the `radiopost` account send it.

**Trustees of a role mailbox** (RP-5 §6.13). A role mailbox, such as a shelter's, is shared by
several volunteers, each enrolled under their own callsign. Name one or more of its regular users
its **trustees**, and they add and remove its volunteers from their RadioPost without asking you
([manual, Role mailboxes you keep](../manual/manual.md#role-mailboxes-you-keep)): a trustee makes a
volunteer's code and revokes a volunteer's credentials. A trustee is an account at one of this post
office's domains, never the mailbox itself, and at most 20 a mailbox. A trustee cannot make a code
for a callsign that operates the post office, nor revoke one. On the desk's **Accounts** tab click
**Trustees** under the mailbox's name, or on the server:

```
radiopost-po --dir /var/lib/radiopost trustees shelter3@radiopost.org --set jose@radiopost.org
radiopost-po --dir /var/lib/radiopost trustees shelter3@radiopost.org
radiopost-po --dir /var/lib/radiopost trustees shelter3@radiopost.org --set ""
```

The second says who keeps it; the third names none.

**From the server**, the same: `applications --open` or `--close`, `applications`, `approve ID`,
`decline ID --text TEXT`, `postcard ID`, `licences --on`, `qrz --username U --password P`,
`lookup CALL --name NAME`, `mailboxes --stalwart URL --key KEY --check`, `mailbox --address A`,
`gateways`, `unregister --callsign CALL`, `lists`, `list --make`, `list --remove`, `trustees`
([chapter 21](#21-commands)).

## 10. Updating

The post office says when a newer release is out: on the desk, in its log, and in the check.

**From the desk:** **Server**, the job **update**, **Run**, and again to confirm. It installs the new
release, its signature checked, and restarts the post office.

![The desk's Server tab: the jobs, with update first](../manual/screens/desk-server.png)

*Figure 8. Jobs on the desk's Server tab.*

**From the server:**

```
sudo radiopost-po update
sudo systemctl restart radiopost-po
```

`update` fetches the newest release for this machine, checks that the project's key signed it, and
replaces the program. It changes nothing if the signature does not match. The post office's folder,
its key and its state are not touched.

**From releases before 0.1.0-beta.14:** in Stalwart's **MTA Hooks**, set the hook's enabled
condition to `true` for every session (section 5.2, setting 8), save, and restart Stalwart. Until
then, mail users send each other from mail programs does not reach the radio.

**From releases before 0.1.0-beta.17:** Sent folders, read marks and the DKIM rotation use the
mailboxes key (chapter 6). A key in *Replace* mode needs the rights in section 5.2's note.

**Set up before 0.1.0-beta.35:** updating leaves Caddy's settings alone, and radiopost.org's gateway
directory cannot read your gateways' status from a visitor's browser until Caddy allows it. Add this
line to `/etc/caddy/Caddyfile`, just above `handle /rp/v1/*` (section 19.2), then
`sudo systemctl reload caddy`:

```
    header /rp/v1/gateways/status Access-Control-Allow-Origin "*"
```

It applies to the status list only, which anyone can read already; the rest of the API is
unchanged.

**Set up before 0.1.0-beta.51:** mail programs cannot find their settings by themselves, so users
type them by hand, and a mail program left to guess may send through port 993, which is for
reading. The check says so in a `note` about `autoconfig.radiopost.org`. Updating leaves Caddy's
settings alone, so add the name yourself:

1. **At your DNS host**, add a **CNAME** record: name `autoconfig`, value `po.radiopost.org`.
   Wait until it answers: `getent hosts autoconfig.radiopost.org` on the server prints the
   server's address.
2. **Add the site to Caddy**, as root on the server. Keep a copy of the file, then add this
   block at its end:

   ```
   cp /etc/caddy/Caddyfile /root/Caddyfile.before
   cat >> /etc/caddy/Caddyfile <<'END'

   autoconfig.radiopost.org {
       tls {
           issuer acme
       }
       handle /mail/config-v1.1.xml {
           reverse_proxy 127.0.0.1:8080 {
               header_up Host po.radiopost.org
           }
       }
       handle {
           respond 404
       }
   }
   END
   ```

3. **Check it and load it.** The first command's last line says `Valid configuration`:

   ```
   caddy validate --config /etc/caddy/Caddyfile
   systemctl reload caddy
   ```

   If it reports an error instead, put the copy back (`cp /root/Caddyfile.before
   /etc/caddy/Caddyfile`); Caddy goes on serving its old settings meanwhile.
4. **See the certificate come.** Within a minute `journalctl -u caddy -n 30 --no-pager` shows
   `certificate obtained successfully` for `autoconfig.radiopost.org`, and the check's line
   about it says `ok`.

The new site passes one file to Stalwart, the settings, and answers `404` to anything else, so
Stalwart's web page stays at `po.radiopost.org` alone. Its certificate is a second one, so the
certificate Stalwart's mail ports use is unchanged.

## 11. Backups and restoring

![Each night the server makes two backups; your computer fetches each one by itself, or you download one by hand; either restores on a new server](fig/backups.svg)

*Figure 9. Backups: made on the server, kept off it.*

**What the server keeps.** Each night it makes a backup of the post office (its key, accounts and
state; the last seven kept) and of the mail server's mailboxes, with Stalwart stopped for a moment
(the last three kept). Senders retry for days, so that moment loses no mail. A backup that stays on
the server is lost with it.

**On your computer, by itself.** On the desk: **Server**, **Backups**, **On this computer, by
itself**, a name and a folder, **Turn on**. While RadioPost is open, it fetches each new backup,
sealed to a key only that computer holds. A folder that Dropbox, OneDrive or another program copies
elsewhere puts a second copy off that computer too, for example `C:\Users\you\Dropbox\RadioPost
backups`. To change the folder, **Turn off**, type the new one, **Turn on**.

![The Backups and DKIM keys boxes on the desk's Server tab](../manual/screens/desk-backups.png)

*Figure 10. Backups on the desk.*

> **Note.** The file `backup.key`, in RadioPost's folder on that computer, is what opens those
> backups. Lose the computer and its key, and its backups go with them. Keep a copy of the key on a
> USB stick in a drawer, or turn this on on a second computer of yours too (up to eight can be).

**By hand.** On the desk: a passphrase of 12 characters or more, twice, then **Download a backup**.
It is sealed with that passphrase: without it nobody can open it, you included. From the server:
`radiopost-po --dir /var/lib/radiopost backup --to FILE --passphrase-file F`.

**Restoring on a new server:**

1. Set up the new server with the installer (chapter 5), Stalwart's wizard included.
2. A backup your computer fetched opens there first. On that computer:

   ```
   radiopost backups open radiopost.org-2026-11-12.rpbackup
   ```

   It writes `radiopost.org-2026-11-12.zip` beside it. Copy that to the server. (A backup you
   downloaded with a passphrase goes to the server as it is.)
3. On the server, stop the post office and restore:

   ```
   systemctl stop radiopost-po
   radiopost-po --dir /var/lib/radiopost restore radiopost.org-2026-11-12.zip --force
   systemctl start radiopost-po
   ```

   For a passphrase backup, add `--passphrase-file pass.txt`, a file holding the passphrase.
4. Sign in to a user's mailbox and check that the mail, folders and attachments are there.
5. Delete the unsealed `.zip` from both computers: it is the post office, keys and passwords.

`restore` puts the post office's files back, then the mailboxes: it stops Stalwart, moves its data
aside as `…before-restore-<time>` (delete those once all is well), unpacks the backup's, and starts
Stalwart again. `--without-mail` leaves the mail server alone.

## 12. Rotating the keys

### 12.1 The DKIM keys

The mail server signs outgoing mail with its DKIM keys. Health turns amber when they are older than
180 days. Since you edit DNS yourself, the desk rotates them with you, one checked step at a time:
start, publish the new records, switch, wait a week, remove the old records, end. The
[user's manual, chapter 33](../manual/manual.md#dkim-keys) has the steps.

The desk needs **Mailboxes** set to Stalwart with its API key (chapter 6). The post office never
keeps a private key: it makes each one in memory and hands it to Stalwart.

### 12.2 The post office's key

The post office signs every credential, and every document it publishes, with one key: the file
`key.hex` in `/var/lib/radiopost`. Gateways, clients and other post offices check those signatures
against the keys in the post office's DNS records. Replace the key when someone may have a copy of
it: the server was broken into, an unsealed backup went astray, or a person who held a copy left.
There is no need to replace it on a schedule.

1. On the server:

   ```
   radiopost-po --dir /var/lib/radiopost key --new
   ```

   The post office signs with the new key at once, with no restart. It prints both keys and the
   DNS records to publish:

   ```
   key 3f9a1c22  signs now  valid 2026-12-24 to 2031-12-24  fingerprint 3f9a 1c22 8b04 d5e1
   key 9aa575c0  former     listed until 2027-03-24
   ```

2. At your DNS provider, make the `_radiopost` TXT records the ones it printed: the API record and
   one `t=key` record for each key. The old key stays among them until the credentials it signed
   have expired, at most 90 days, since those credentials stay good until then.
3. Check from outside: `radiopost-po check radiopost.org`.
4. After the date `listed until`, run `key` again and take out the record it no longer prints.

The key is in every backup, and a standby copies it within the hour. A backup made before the
change holds the old key: restoring it takes the post office back to the old key.

Gateways and other post offices find the new key within 6 hours. Each user's credential is renewed
in its last 30 days, as always, and the new one is signed with the new key. A RadioPost client
learns the new key at its next contact with the post office (its hourly renewal check, or a
refresh of the gateway list), and drops the old key once DNS no longer lists it.

### 12.3 A stolen key

Revoke a key that may have been copied. Every credential it signed then stops working, everywhere:

1. Make sure nobody else is on the server. If it was broken into, build a new one and restore the
   last backup from before the break-in (chapter 11). A standby holds only the newest copy, which
   may carry what the intruder changed.
2. Make a new key, as in section 12.2, and publish its records.
3. Revoke the old one, by the key ID that `key` printed (`--revoke` refuses the key the post office
   signs with):

   ```
   radiopost-po --dir /var/lib/radiopost key --revoke 9aa575c0
   ```

   It leaves the post office's info document and goes into its revocation list.
4. Take the old key's record out of DNS. Until it is out, `check` fails on that line.

What it signed is refused here at once, by gateways within 6 hours (they fetch the post office's
keys and revocation list that often), and by other post offices at their next fetch, also within 6
hours. A gateway's own credential is refused too: each gateway's operator registers it again
(chapter 9).

Your users need no new code. A credential your post office issued with the stolen key still logs
in here for one thing only: to be renewed under the new key. A RadioPost client that sees the key
revoked does it by itself within the hour, while its window is open and it has Internet. A
credential the thief made with the stolen key is in no record of what you issued, and is refused.
A user who only calls by radio is refused at the gateway until their client has been online once.
This is why step 1 matters: the record must be the one from before the break-in.

## 13. Other post offices

Your users' mail reaches every post office as ordinary email. A post office you **know** is one
whose word you take that its users are licensed: its users' mail needs no place on accept lists and
goes on the air without the third-party flag, its gateways log in here, and your users' clients
list its gateways. Know only post offices whose operators you trust to check callsigns.

The desk's **Post offices** tab knows, forgets and blocks them
([manual, chapter 30](../manual/manual.md#30-other-post-offices)). From the server:

```
radiopost-po --dir /var/lib/radiopost know --domain hampost.org
radiopost-po --dir /var/lib/radiopost post-offices
radiopost-po --dir /var/lib/radiopost post-offices --block spam-relay.example
```

`know` shows what it found in DNS before it takes the post office. The service fetches each known
post office's records, information and list of revoked credentials at once and every six hours. If
a fetch fails it keeps what it had; after a day, Health turns red.

### 13.1 A post office with no Internet

Two post offices cut off from the Internet can know each other by the fingerprint of each one's
key, exchanged another way (a printed card, a voice net). Ask the other operator for theirs, and
give them yours: `radiopost-po --dir /var/lib/radiopost key` prints it beside the key that signs
now. Then:

```
radiopost-po --dir /var/lib/radiopost know --domain hampost.org --fingerprint "fbbd 5f5c 4b59 770c"
```

The post office holds no key for it yet. A key offered for that domain on the air is kept only
when its fingerprint is one typed, or when a key already kept signed an information document that
lists it (a rotated key). Any other is refused and logged. `post-offices` says how many keys were
heard.

When the post office reaches DNS it looks the domain up as for any other. DNS with the same keys
confirms them: the domain is known by DNS from then on. DNS with other keys stops it: nothing is
checked with its keys, no key offered for it is kept, and Health fails until you type the
fingerprint again (with `know --fingerprint`) or `post-offices --forget` it. No record in DNS, or
DNS not reached, changes nothing.

### 13.2 Copies of recent mail at another post office

Another post office, of another club and another domain, can keep the last seven days of your
users' mail, at most 50 MB a user. While your server cannot be reached, a user reads them in the
RadioPost client, in a folder **Held at** *their domain*, signed in with the credential they
already have. Nobody takes over, and nobody needs a second password. Each message is sealed to
the user's own devices, so the other post office keeps bytes its operators cannot open. A mail
program does not see these copies. Each user chooses in the client's Setup (**Copy of recent
mail**); nothing is copied for a user who has not.

The standby of chapter 17 is the other way to keep a copy, on your own second server: it takes
the whole post office over. The two do not exclude each other.

Both post offices first know each other (chapter 13 above). Then, on your server, name the post
office that keeps your copies:

```
sudo -u radiopost radiopost-po --dir /var/lib/radiopost held-copies --holder hampost.org
```

`held-copies` alone shows the holder, the users who chose copies and when the holder last asked.
`--none` stops it: at its next request the other post office deletes every copy it keeps of your
mail. The copies are read from Stalwart, so **Mailboxes** must be set with its API key, which
needs `jmapBlobGet` (section 17.4).

On the other post office its operators take you on and say how much room they give:

```
sudo -u radiopost radiopost-po --dir /var/lib/radiopost hold-for --add radiopost.org --total-mb 500
```

The room is in megabytes; every 50 MB is one more user. A user who chooses copies after the room
is full is refused, and their client says so. The default is 500 MB, ten users. `hold-for` alone
lists the post offices you hold for, how many users each and the last answer; `--remove` ends it
and deletes the copies; `--fetch` asks now instead of at the next hour.

The holding post office asks every hour, signed with its own key; yours answers only to the
domain you named and only to a key it trusts for that domain. Each answer lists each user's
current devices, so a device you revoke reads nothing more at the holder after its next request.
A user who turns copies off is left out of the next answer, and the holder deletes their copies.
Health has a line on each side: the time of the holder's last request on yours, the last answer
from each post office on the holder's. It turns red after 26 hours without one.
### 13.3 A radio link to another post office

A radio link carries mail for another post office's users by radio when the Internet does not.
Know the other post office first (13 or 13.1), and register your own gateway with your post office.
The other operator gives you their gateway's callsign, its channel and its window. Then:

```
radiopost-po --dir /var/lib/radiopost radio-link --domain hampost.org --gateway KK4ODA-1 \
  --partner N0CALL-5 --dial 7101000 --every 3600 --at 600 --length 900
radiopost-po --dir /var/lib/radiopost radio-links
radiopost-po --dir /var/lib/radiopost radio-link --remove hampost.org
```

`--gateway` is your gateway, which calls; `--partner` the other post office's, which answers.
`--dial` is the partner's channel in hertz; `--every`, `--at` and `--length` its window in
seconds: here 15 minutes from 10 minutes past every hour, counted from midnight UTC. A second
`radio-link` for the same domain replaces the first. The desk does the same under *Settings,
Radio links*.

Mail for the domain goes by email first. A recipient there still in the outgoing mail 15 minutes
after the message was queued is also handed to your gateway, with its sender's signed proof, and
stays in the outgoing mail: whichever road delivers it first takes it off both. Only mail your
users sent by radio goes this way. `outgoing` lists what was handed over under `relayed`. Your gateway calls the
partner in each of its windows, even with nothing to send.

Mail from the other post office reaches yours through your gateway, or over the Internet signed
with the other post office's key. Your post office files it only after it checks the sender's signed
proof, as it checks a user's at a gateway, and only for your own accounts: a recipient elsewhere
(a Gmail address, say) is left to the other post office. A message that arrives by both roads, by
email and by radio, is filed once.

Your gateway calls the partner in its window: up to three tries a window, a minute apart, never on
a busy channel, and no more once one goes through. One session carries the mail both ways. Your
gateway offers your post office's key on the air and checks the partner's against the
fingerprints you typed (13.1); your post office keeps a key that matches. The gateway hands what it
received to your post office (`POST /relayed`) and tells it what the partner took (`POST
/copies/relayed`), which takes those recipients off the outgoing mail. Its log says, for example,
`link with hampost.org through N0CALL-5: 2 messages passed on, 1 received`. A session cut short
(a restart, a fade) is tried again in the same window; a message already filed is answered as a
duplicate and filed once.

## 14. Routes for a cut-off area

A **route** says which gateway holds the mail of another gateway's users while that gateway is cut
off from the Internet. Set one for each gateway serving an area likely to lose the Internet,
naming a gateway outside it that it can reach by radio, whose operator agreed:

```
radiopost-po --dir /var/lib/radiopost route --via N1CALL-10 --users-at N2CALL-5,KK4ODA-1
radiopost-po --dir /var/lib/radiopost routes
radiopost-po --dir /var/lib/radiopost route --via N1CALL-10 --users-at ""
```

The first sets the route through N1CALL-10 (a second `route` with the same `--via` replaces it). The
second lists the routes. The last removes it.

What happens then:

1. A gateway in `--users-at` that has been asking for copies and stops for 15 minutes counts as
   **cut off**.
2. The copies it never confirmed, and every new message for its users, also go to the `--via`
   gateway, signed by the post office.
3. The cut-off gateway collects them when it calls the `--via` gateway by radio, checks the
   signature, and holds them for its users.
4. When its Internet is back, what still waits at the `--via` gateway is dropped.

The `--via` gateway must hold copies or publish windows, so that it asks the post office for them.
Both gateways' operators name each other as partners in RadioPost Gateway
([the user's manual, chapter 22](../manual/manual.md#22-partners-forwarding-by-radio)). The post
office publishes its routes, signed, for anyone to read.

## 15. One mailbox: radio and mail programs

Each user has one mailbox, read by radio and in a mail program:

- Mail a user sends from a mail program to another user here reaches the radio too, so the post
  office refuses it when it is encrypted or carries a program. The user's mail program shows the
  refusal.
- Mail sent by radio to a user here reaches their mail program too, as an email.
- Mail a user sends by radio goes into their **Sent** folder, and mail they pick up by radio is
  marked read in their mail program.
- A user who reads mail on the Internet can ask not to be offered by radio what they already read
  (*Skip mail I have read in a mail program*, in RadioPost's Setup).

The last two need **Mailboxes** set to Stalwart with its API key (chapter 6). Without it the post
office says so in its log, and the radio works as before.

**What the door checks.** Before Stalwart takes an email for a RadioPost user, the door checks:

- that the sender is on the user's accept list;
- SPF, DKIM and DMARC, itself, never trusting what the message says of itself;
- that the email is not encrypted and carries no program (an attachment such as `.exe`, `.bat`
  or `.js`);
- that it is not over the size limit.

A check that cannot finish answers *try again later* (`451`), and the sending server does.
Addresses that are not RadioPost accounts (`postmaster@`, `abuse@`) are Stalwart's alone.

Mail a user sends from a mail program, signed in to Stalwart, meets only the third check, and
only when a recipient is a RadioPost user here: that user's copy goes on the air. Refused, it goes
to nobody on the message, and the log says `door: refused mail submitted by` with the addresses
and the reason. Mail a user sends only to addresses elsewhere is Stalwart's to send.

## 16. A backup mail server

A second mail server, listed in DNS after your own, takes your post office's mail while its
server is down, and hands it on when it is back. Without one nothing is lost: senders' servers
retry for days. With one, mail does not wait at senders' servers.

![A sender's mail server finds the post office down and gives the mail to the backup, which judges it with a copy of the accounts and hands it on when the post office is back](fig/backup-mx.svg)

*Figure 11. A backup mail server.*

The backup must refuse what your door refuses, or it would take mail it later has to bounce to
senders who may be forged. So it runs a door of its own, the **backup door**. Every five minutes
it fetches a copy of the accounts and accept lists from the post office, and keeps it for when the
post office cannot be reached. It checks SPF, DKIM and DMARC itself, and seals its verdicts into
each message it passes on, with a key it shares with the post office. Your post office's door takes
those verdicts. A seal anyone else writes does not check, and is ignored.

You need a second server, at another provider if you can.

1. **Make the backup's token**, on the post office's server:

   ```
   radiopost-po --dir /var/lib/radiopost backup-mx --add mx2
   ```

   It prints the token once. Copy it to the backup's server, into a file only root can read, such
   as `/root/mx2.token`. `backup-mx` alone lists the backups; `backup-mx --remove mx2` takes one
   away: its token stops working at once, and its seals are no longer taken.

2. **Set up the backup's server** like the first, with its own name, `mx2.radiopost.org`:
   - its A record and reverse DNS (section 5.1);
   - the firewall and SSH (section 19.1);
   - Caddy and its certificate for `mx2.radiopost.org` (section 19.2). Its only job here is the
     certificate for Stalwart's mail ports: leave the `header` line and the `handle /rp/v1/*` part
     out of the Caddyfile;
   - Stalwart: the wizard and settings 1 to 4 of section 5.2, with `mx2.radiopost.org` as the
     hostname (section 19.3);
   - `radiopost-po` from the tools archive of the same release as the post office, in
     `/usr/local/bin/` (section 19.4, its first four lines).

3. **Make Stalwart on the backup relay**, not keep: it holds no mailboxes for your domain.
   - Allow relaying for recipients at your domain on port 25, with an RCPT rule such as
     `rcpt_domain == 'radiopost.org'`.
   - Route your domain's mail to `po.radiopost.org`, port 25, and keep trying for five days.
   - **MTA Hooks**: URL `http://127.0.0.1:8472/`, stages *rcpt* and *data*, *temporary failure on
     error*. The backup door listens on the server itself only, and needs no token there.
   - **Sender Authentication**: DMARC verify *strict* on port 25, as on the post office.
   - Restart Stalwart.

4. **Start the backup door** the first time. It runs as a `radiopost` user whose folder only it
   can read:

   ```
   useradd --system --home-dir /var/lib/radiopost-backup --create-home --shell /usr/sbin/nologin radiopost
   chmod 700 /var/lib/radiopost-backup
   install -o radiopost -m 0600 /root/mx2.token /var/lib/radiopost-backup/mx2.token
   runuser -u radiopost -- radiopost-po --dir /var/lib/radiopost-backup backup-door --primary https://po.radiopost.org/rp/v1 --token-file /var/lib/radiopost-backup/mx2.token --host mx2.radiopost.org
   ```

   It keeps those settings, the token with them, in its folder, and starts. Its log says when it
   has fetched the accounts; until then it holds every message back with `451`, so senders try
   again. Once it has, stop it with **Ctrl+C**, and delete the token files:

   ```
   rm /root/mx2.token /var/lib/radiopost-backup/mx2.token
   ```

5. **Run it as a service**, `/etc/systemd/system/radiopost-backup-door.service`:

   ```ini
   [Unit]
   Description=RadioPost backup door
   After=network-online.target stalwart.service

   [Service]
   ExecStart=/usr/local/bin/radiopost-po --dir /var/lib/radiopost-backup backup-door
   User=radiopost
   Restart=on-failure

   [Install]
   WantedBy=multi-user.target
   ```

   Then `systemctl daemon-reload && systemctl enable --now radiopost-backup-door`. Its log
   (`journalctl -u radiopost-backup-door`) says when it works from its copy because the post
   office could not be reached.

6. **Let the post office take the backup's mail.** In your post office's Stalwart, **Sender
   Authentication**: make DMARC verify skip the backup's address (`remote_ip ==` the backup's
   address: *disable*; otherwise *strict*). Mail relayed by the backup fails SPF there, and a sender
   who publishes `p=reject` would be refused. The door still judges that mail, with the backup's
   verdicts.

7. **Test it** before the world knows of it. Send a message straight to the backup:

   ```
   swaks --to ana@radiopost.org --server mx2.radiopost.org
   ```

   It should reach the user. A sender not on the user's accept list should be refused at the
   backup.

8. **Publish it in DNS**, last:

   ```
   radiopost.org.   MX   20 mx2.radiopost.org.
   ```

   Your own MX stays at `10`, so senders use the backup only when your post office does not
   answer.

## 17. A standby post office

A **standby** is a second server, at another provider, that holds a copy of the post office and
waits with the post office and the mail server stopped. If the main server is lost, one command on
the standby and a change of address in DNS make it the post office: the same name, the same key,
the same accounts. Users and gateways go on as before, with nothing to enroll again.

![The standby asks the main post office every hour for a sealed copy and restores it with nothing running; when the main one is lost, the standby takes over and DNS points the post office's name at it](fig/standby.svg)

*Figure 12. A standby: copies while the main one runs, the post office once it is gone.*

**How it keeps its copy.** Every hour the standby asks the main post office for a backup. It gets
one only when something changed since the last: the post office's files (its key, settings and
state) sealed to a key only the standby holds, and the night's backup of the mailboxes when the
standby lacks it. It checks the copy before it puts it in place, so a damaged copy leaves the last
good one alone. The main post office's health check fails when a standby has not asked for 26
hours, and emails you.

**What a take-over loses.** The post office's files are at most an hour old, the mailboxes at most
a day. Mail the main server took in after its last nightly backup is not on the standby, except for
the accounts you choose (section 17.4): their mail since that backup comes every hour.

**Two post offices never answer at once.** The standby's copy will not run until it takes over.
The take-over is refused while the main post office still answers. And a main post office that
comes back after the switch looks itself up in DNS when it starts: if its name gives the standby's
address, it stays stopped and its log says why.

### 17.1 Setting up the standby

You need a second server at another provider, with its own name, such as `po2.radiopost.org`, and
the same Debian release as the main one.

1. **Set up the standby's server** by hand, as the main one (chapter 19):
   - the server, the firewall and SSH (section 19.1), with its hostname `po.radiopost.org`: it
     becomes the post office, and `po2.radiopost.org` is only the name you reach it by. Its
     `/etc/hosts` is the one difference: give its `127.0.1.1` line the name `po2`, not
     `po.radiopost.org`, with `sed -i 's/^127\.0\.1\.1.*/127.0.1.1\tpo2/' /etc/hosts`. A
     standby that names itself there asks itself for copies and finds nothing; `getent hosts
     po.radiopost.org` must give the main server's address. The standby refuses to ask, and to
     take over, while it does;
   - its A record `po2.radiopost.org`, and its reverse DNS already set to `po.radiopost.org`, so
     its mail is trusted the day it takes over;
   - Caddy with the main one's Caddyfile (section 19.2), then `systemctl disable --now caddy`: it
     can get no certificate for `po.radiopost.org` until DNS points there;
   - Stalwart installed (the first two lines of section 19.3), with no wizard, then
     `systemctl disable --now stalwart`: the take-over puts the main one's settings and mailboxes
     in its place;
   - `radiopost-po` and its `radiopost` user (section 19.4, its first four lines), of the same
     release as the main one, and the jobs runner: `radiopost-po --dir /var/lib/radiopost jobs
     --install`.

2. **Make the standby's key**, on the standby:

   ```
   runuser -u radiopost -- radiopost-po --dir /var/lib/radiopost standby --key
   ```

   It prints the standby's public key and the line to type on the main server.

3. **Register the standby**, on the main server, with the standby's addresses (`ip -o addr show`
   on the standby lists them):

   ```
   sudo -u radiopost radiopost-po --dir /var/lib/radiopost standby --add po2 --public KEY --address 203.0.113.7,2001:db8::7
   ```

   It prints the standby's token once. Copy it into a file only root can read on the standby, such
   as `/root/po2.token`. `standby` alone lists the standbys and when each last asked;
   `standby --remove po2` takes one away: its token stops working at once.

4. **Take the first copy**, on the standby:

   ```
   install -o radiopost -m 0600 /root/po2.token /var/lib/radiopost/po2.token
   runuser -u radiopost -- radiopost-po --dir /var/lib/radiopost standby --primary https://po.radiopost.org/rp/v1 --token-file /var/lib/radiopost/po2.token
   rm /root/po2.token /var/lib/radiopost/po2.token
   ```

   It keeps the address and the token in its folder, and says what came: `copy taken in`. The
   first copy carries the mailboxes' last backup too, so it may take a few minutes.

5. **Run it as a service**, `/etc/systemd/system/radiopost-standby.service`:

   ```ini
   [Unit]
   Description=RadioPost standby
   After=network-online.target

   [Service]
   ExecStart=/usr/local/bin/radiopost-po --dir /var/lib/radiopost standby
   User=radiopost
   Restart=on-failure
   RestartPreventExitStatus=3

   [Install]
   WantedBy=multi-user.target
   ```

   Then `systemctl daemon-reload && systemctl enable --now radiopost-standby`. Leave
   `radiopost-po.service` out on the standby: the take-over makes it. `radiopost-po --dir
   /var/lib/radiopost standby --status` says when the main post office last answered and how old
   the copy is. The service asks for a copy every hour and checks in every 5 minutes for an update
   or a restart asked for at the desk (section 17.5).

6. **On the main server, keep a refused start stopped.** In
   `/etc/systemd/system/radiopost-po.service` the `[Service]` part needs the line
   `RestartPreventExitStatus=3` under `Restart=on-failure` (an installer from 0.1.0-beta.80 writes
   it). Then `systemctl daemon-reload`. Without it, a post office that DNS no longer names is
   started again every few seconds, and refuses each time.

7. **Lower the DNS records' time to live.** Set the TTL of `po.radiopost.org`'s A and AAAA records
   to 300 seconds, so a switch reaches the world in five minutes, not an hour.

The standby can be the backup mail server too (chapter 16), once its provider lets it send on
port 25: many providers block it until an account is a month or two old.

### 17.2 Taking over

When the main server is lost:

1. **Make sure it is down.** If it still answers, stop it at its provider's console. The take-over
   asks `https://po.radiopost.org/rp/v1/info` first and is refused while it answers. A server that
   was broken into must stay off: its key may be in other hands, and the standby carries the same
   key.
2. **Take over**, on the standby, as root:

   ```
   radiopost-po --dir /var/lib/radiopost take-over
   ```

   It puts the mailboxes' backup in place (Stalwart's data from before is kept aside as
   `…before-restore-<time>`), marks the copy as the post office, stops the standby's service and
   starts `radiopost-po`. It says how old the copy is. Then it puts the recent mail of chosen
   accounts into their Inboxes (section 17.4) and says how many messages went back.
   `--without-mail` leaves the mail server alone; `--no-start` leaves the services alone.
3. **Start the rest:** `systemctl enable --now caddy stalwart`.
4. **Point the post office's name at the standby**: in DNS, the A and AAAA records of
   `po.radiopost.org` get the standby's addresses. Once that has spread, `systemctl reload caddy`
   gets the certificate, and `systemctl start stalwart-certs` hands it to Stalwart.
5. **Check it from outside**: `radiopost-po check radiopost.org` on your computer (section 5.4),
   then an email each way.

**The old server, when it comes back,** finds DNS naming the standby and stays stopped. To make it
a standby of the new post office, wipe its `/var/lib/radiopost` and set it up as in section 17.1,
the two servers' roles swapped. Its Stalwart data is out of date: leave Stalwart stopped there.

### 17.3 The drill, twice a year

A take-over that was never tried fails when it is needed. Twice a year, at a quiet hour:

1. The day before, check that the TTL is 300 seconds and that `standby --status` on the standby
   shows a copy under an hour old.
2. Note the time, and stop the main post office: `systemctl stop radiopost-po stalwart`.
3. Take over on the standby, as in section 17.2.
4. Check, in this order, with the time of each:
   - `radiopost-po check radiopost.org` passes;
   - a RadioPost client enrolled before the drill gets its mail and renews its credential with no
     code (**Check now** on its Setup);
   - a gateway logs in, and fetches the gateway list;
   - an email from an outside mailbox, such as Gmail, reaches a user, and a user's reply reaches
     Gmail with DMARC passing (Gmail's *Show original*);
   - an email sent to a chosen account after the night's backup and before the stop (section
     17.4) is in that account's Inbox, once.
5. The drill passes when every check passes within 60 minutes of the stop.
6. Move back: wipe the old main's `/var/lib/radiopost`, set it up as a standby of the standby, let
   it take one copy, and do steps 2 to 4 the other way. Then set up `po2` as the standby again.

Write down the times. A step that took long, or a check that failed, is what to fix before the next
outage.

### 17.4 Recent mail for chosen accounts

The standby can also keep, for the accounts you choose, the mail each received since the last
nightly backup. Every hour the main post office reads those messages from Stalwart and sends them
with the copy, sealed to the standby's key. A take-over then loses at most an hour of their mail,
not a day. Choose the accounts that matter most when the server is lost, such as the club's
station and its emergency coordinator: each costs the main server a few seconds an hour.

This needs **Mailboxes** set to Stalwart with its API key (chapter 6), which the mailboxes already
use. A key with a list of its own needs `jmapBlobGet` as well (the note in section 5.2).

On the main server:

```
sudo -u radiopost radiopost-po --dir /var/lib/radiopost standby --choose po2 --accounts station@radiopost.org,ec@radiopost.org
```

Each account keeps its last 7 days and at most 200 MB, the oldest dropped first;
`--keep-days N` and `--keep-mb N` change both for that standby. `--accounts` with nothing after it
stops it, and the standby forgets what it kept. `standby` alone lists the accounts with each
standby and when recent mail last went; the post office's health check fails, and emails you, when
it cannot read the mail.

On the standby, `standby --status` lists each account's messages, size and the oldest's age.

At a take-over, the messages go into each account's Inbox with the time they first arrived, and a
message the restored mailbox already holds is skipped, so none shows twice. A message the user had
moved to another folder after the nightly backup comes back in the Inbox. If Stalwart is slow to
start, the take-over says so; run `radiopost-po --dir /var/lib/radiopost put-back-recent` as root
once it answers. A second run puts nothing back twice.

### 17.5 Looking after the standby from the desk

The desk's Server tab has a **Standby** box (the manual's section 33). It shows each standby's copy,
the RadioPost it runs and when it last checked in, and chooses its recent mail as `standby
--choose` does. It adds a standby (the token shown once, with the commands for the standby) and
removes one.

**Upgrade** and **Restart** reach the standby without a login to it. The standby's service checks
in with the main server every 5 minutes, with its own token, and takes what is waiting. It takes
only these two jobs, and writes each into its own jobs runner's folder, where the runner (root)
does it:

- `update` installs the newest signed release, as `radiopost-po update` does, then restarts
  `radiopost-standby`;
- `restart` restarts `radiopost-standby`.

Neither touches `radiopost-po`, Caddy or Stalwart, which stay stopped on a standby. Any other name
the main server might send is refused. After a take-over the runner has the main server's jobs
again, and the copy no longer checks in. The jobs runner must be installed on the standby
(`jobs --install`, section 17.1); a standby from before 0.1.0-beta.84 does not check in, so update
it by hand once.

On the main server, `standby --job update --name po2` asks the same from the command line.

**Save the take-over checklist** writes section 17.2, with the standby's addresses and the post
office's name filled in, to a file on your computer. Keep it where you can read it with the main
server down.

---

# Part 4. Reference

## 18. Programs and ports

| Program | Ports | Does |
|---|---|---|
| Caddy | 80, 443 | Gets and renews the certificates for `po.radiopost.org` and `autoconfig.radiopost.org`; sends `https://po.radiopost.org/rp/v1/…` to the post office and everything else to Stalwart's web page; lets any web page read the gateways' status list; passes the mail settings asked for at `autoconfig.radiopost.org` to Stalwart. |
| Stalwart | 25 (email in and out), 465 (mail programs sending), 993 (mail programs reading); its web page on `127.0.0.1:8080`, behind Caddy | Email in and out, the mailboxes, DKIM signing. |
| `radiopost-po` | 8770 (the API, behind Caddy), 8771 (the operator's commands), 8772 (the door): all on `127.0.0.1` | Accounts, credentials, gateways' sessions, the radio mailboxes, the door, email in and out. |

The firewall opens 22, 25, 80, 443, 465 and 993. Stalwart also opens POP3 (995) and ManageSieve
(4190); the firewall keeps them closed. Mail between the post office and Stalwart stays on the
server: Stalwart calls the door at `http://127.0.0.1:8772/`, and the post office sends email out
through Stalwart's port 465 as the account `radiopost`.

Gateways that hold copies of users' mail ask the post office for them and wait up to a minute for
an answer, so each keeps one connection open through Caddy, whose defaults allow it. A backup
mail server's door listens on its own server at `127.0.0.1:8472` (chapter 16).

## 19. The setup by hand

The installer does all of this. This chapter is for setting up without it, on another Linux, or to
see what it does.

### 19.1 The server

```
apt update && apt full-upgrade -y
hostnamectl set-hostname po.radiopost.org
sed -i 's/^127\.0\.1\.1.*/127.0.1.1\tpo.radiopost.org po/' /etc/hosts
```

A provider's image that runs cloud-init would put its own name back at a reboot:

```
printf 'preserve_hostname: true\nmanage_etc_hosts: false\n' > /etc/cloud/cloud.cfg.d/99-radiopost.cfg
```

SSH by key only (the `00-` matters: the first setting read wins):

```
printf 'PasswordAuthentication no\nPermitRootLogin prohibit-password\n' > /etc/ssh/sshd_config.d/00-radiopost.conf
sshd -t && systemctl reload ssh
```

The firewall and nightly security updates:

```
apt install -y ufw unattended-upgrades
ufw default deny incoming
ufw default allow outgoing
for p in 22 25 80 443 465 993; do ufw allow $p/tcp; done
ufw enable
```

Then the server's A record and reverse DNS (section 5.1).

### 19.2 Caddy and the certificate

```
apt install -y curl gnupg
curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' > /etc/apt/sources.list.d/caddy-stable.list
chmod o+r /usr/share/keyrings/caddy-stable-archive-keyring.gpg /etc/apt/sources.list.d/caddy-stable.list
apt update && apt install -y caddy
```

`/etc/caddy/Caddyfile` (`issuer acme` keeps the certificate with Let's Encrypt, in a known folder;
the `header` line lets any web page read the gateways' status list, as radiopost.org's gateway
directory does from each visitor's browser):

```
po.radiopost.org {
    tls {
        issuer acme
    }
    header /rp/v1/gateways/status Access-Control-Allow-Origin "*"
    handle /rp/v1/* {
        reverse_proxy 127.0.0.1:8770
    }
    handle {
        reverse_proxy 127.0.0.1:8080
    }
}

autoconfig.radiopost.org {
    tls {
        issuer acme
    }
    handle /mail/config-v1.1.xml {
        reverse_proxy 127.0.0.1:8080 {
            header_up Host po.radiopost.org
        }
    }
    handle {
        respond 404
    }
}
```

The second site is where mail programs ask for their settings: it passes that one file to
Stalwart and answers `404` to anything else. Then `systemctl reload caddy`. The certificate
for `po.radiopost.org` appears under
`/var/lib/caddy/.local/share/caddy/certificates/acme-v02.api.letsencrypt.org-directory/po.radiopost.org/`.

Stalwart needs the same certificate for its mail ports. `/usr/local/sbin/stalwart-certs` copies it
when it has changed and restarts Stalwart:

```sh
#!/bin/sh
set -e
src=/var/lib/caddy/.local/share/caddy/certificates/acme-v02.api.letsencrypt.org-directory/po.radiopost.org
dst=/etc/stalwart/tls
mkdir -p "$dst"
cmp -s "$src/po.radiopost.org.crt" "$dst/po.radiopost.org.crt" && exit 0
install -o stalwart -g stalwart -m 0640 "$src/po.radiopost.org.crt" "$dst/"
install -o stalwart -g stalwart -m 0600 "$src/po.radiopost.org.key" "$dst/"
systemctl try-restart stalwart
```

A `stalwart-certs.service` (`Type=oneshot`, `ExecStart=/usr/local/sbin/stalwart-certs`) and a
`stalwart-certs.timer` (`OnCalendar=daily`, `RandomizedDelaySec=1h`, `Persistent=true`) run it each
day. Caddy renews weeks before a certificate ends. Run the service once by hand after Stalwart is
installed.

### 19.3 Stalwart

Install it (Caddy already holds port 443, and Stalwart starts without it):

```
curl --proto '=https' --tlsv1.2 -sSf https://get.stalw.art/install.sh -o install.sh
sh install.sh
```

Then the wizard and the nine settings of section 5.2, using a hook token and a `radiopost` password
of your own making (letters and digits only: `openssl rand -hex 24` makes one). After the wizard:
`systemctl start stalwart-certs`, then:

```
echo 'STALWART_PUBLIC_URL=https://po.radiopost.org' >> /etc/stalwart/stalwart.env
systemctl restart stalwart
grep -h -E 'listen-start|build-error|ERROR' /var/log/stalwart/* | tail -n 20
```

The listeners should be 25, 465, 993, 995, 4190 and `127.0.0.1:8080`, nothing on 443, and no
errors.

### 19.4 The post office

```
apt install -y unzip
curl -LO https://github.com/KK4ODA/RadioPost/releases/download/v0.1.0-beta.87/radiopost-tools-linux-x64.zip
unzip radiopost-tools-linux-x64.zip
install -m 0755 radiopost-tools-linux-x64/radiopost-po /usr/local/bin/
useradd --system --home-dir /var/lib/radiopost --create-home --shell /usr/sbin/nologin radiopost
runuser -u radiopost -- radiopost-po --dir /var/lib/radiopost init --domain radiopost.org \
    --base-url https://po.radiopost.org/rp/v1 --operator KK4ODA \
    --contact postmaster@radiopost.org --hook-token HOOK_TOKEN \
    --smtp 'smtps://radiopost:PASSWORD@po.radiopost.org:465'
```

`init` makes the post office's key (`key.hex`: back it up off the server, never share it), its
settings (`config.json`) and an empty state, and prints the `_radiopost` DNS records.

`/etc/systemd/system/radiopost-po.service`:

```ini
[Unit]
Description=RadioPost post office
After=network-online.target stalwart.service

[Service]
ExecStart=/usr/local/bin/radiopost-po --dir /var/lib/radiopost serve
User=radiopost
Restart=on-failure
RestartPreventExitStatus=3

[Install]
WantedBy=multi-user.target
```

`RestartPreventExitStatus=3` keeps it stopped when it refuses to start: a standby's copy, or a
post office whose name DNS gives its standby (chapter 17).

Then:

```
systemctl daemon-reload && systemctl enable --now radiopost-po
sudo radiopost-po --dir /var/lib/radiopost jobs --install
```

The second line installs the runner for the desk's jobs. Then DNS (section 5.3) and the check
(section 5.4).

**The door's log.** The post office logs each decision of the door to the journal
(`journalctl -u radiopost-po`), with the addresses and the reason, never the message:

```
door: took <maria@example.com> to <ana@radiopost.org> at DATA, 250 2.0.0
door: refused <stranger@example.net> to <ana@radiopost.org> at RCPT TO, 550 5.7.1: the envelope sender is not on the accept list
door: held back <maria@example.com> to <ana@radiopost.org> at DATA, 451 4.7.1: the sender could not be checked for now
```

**Is the door called?** Stop `radiopost-po`, send a message to `postmaster@` from the server
(`swaks --server 127.0.0.1 --to postmaster@radiopost.org --from test@example.org`): Stalwart
should answer `451 4.3.5` at `RCPT TO`. Start the post office again.

## 20. The post office's settings

`config.json`, in `/var/lib/radiopost`, holds what `init` was given and what the desk sets. Its
email settings:

| Setting | Default | Means |
|---|---|---|
| `hooks` | `127.0.0.1:8772` | Where the door listens for Stalwart's MTA hooks. Away from `127.0.0.1` it needs `hook_token`. |
| `hook_token` | none | The token Stalwart sends with each hook (`--hook-token`). |
| `smtp` | none | Stalwart's submission port: `smtps://` on 465, or `smtp://…?tls=required` on 587. Without it, outgoing email waits on the desk's **Mail out**. |
| `info.max_email_bytes` | 10 MB | The largest email the door takes. |
| `info.max_air_bytes` | 64 kB | The largest message for the radio. Larger attachments are held until a user asks for them by radio. |
| `info.device_grants` | on | A user's enrolled device may add another of the user's devices with a grant (RP-5 §6.10), with no operator. `false` turns it off, as the desk's *Settings, Devices* does. A device revoked ends the grants it made. |
| `info.approval` | none | `"automatic"` approves each application as it comes, with send and receive (RP-5 §6.7). For a test post office only, with applications open: never on one whose API DNS publishes. |
| `compress` | `true` | Messages for the radio go compressed when that makes them smaller: a page of text takes a quarter to a half less air time. |

It also holds `known`, `blocked` and `resolver` for other post offices (chapter 13), and
`operators` for more operator callsigns than the one `init` named.

## 21. Commands

All are `radiopost-po --dir /var/lib/radiopost COMMAND`, but `install` and `update`.

| Command | Does |
|---|---|
| `install --domain D --operator CALL --contact EMAIL [--dry-run] [--yes]` | The whole setup, on a fresh Debian server, as root (chapter 5). |
| `update` | Install the newest release, its signature checked (as root). |
| `init …` | Make a post office: its key, settings and state (section 19.4). |
| `serve` | Run the post office (the systemd service does). |
| `dns` | The `_radiopost` DNS records to publish: the API, and each key listed. |
| `key [--new \| --revoke KID]` | The post office's keys; make a new one to sign with, or revoke one (chapter 12). |
| `check [--dkim S1,S2]` | The post office checked from outside (section 5.4). |
| `health` | The hourly check, now. |
| `status` | How many accounts and codes; the gateways; sessions. |
| `code --address A --operator CALL [--role] [--name NAME]` | A one-time code, good for a week. For a new address, its mailbox too, its password shown once (chapter 9). |
| `mailbox --address A` | Make an account's missing mailbox in Stalwart now, its password shown once; or a list's, which keeps nothing and has no password to show (chapter 9). |
| `password --address A` | A new password for an account's mailbox, for a user who lost theirs; the old one stops working, the new one is shown once (chapter 9). |
| `name --address A --name NAME` | The name on an account's email. |
| `revoke --device KEY` | Revoke every credential of a lost device. |
| `gateways` | The gateways registered here, each with the account that registered it, its credentials and the copies placed there (chapter 9). |
| `unregister --callsign CALL` | Take a gateway off: off the gateway list, its credentials revoked, the copies placed there dropped (chapter 9). |
| `applications [--open \| --close]`, `approve ID [--role]`, `decline ID --text TEXT`, `postcard ID` | Applications for accounts. |
| `licences [--on \| --off \| --fetch \| --from ZIP]`, `qrz --username U --password P`, `lookup CALL [--name NAME]` | Licence lookups. |
| `mailboxes [--stalwart URL --key KEY \| --command PROGRAM \| --off] [--check]` | How new accounts' mailboxes are made. |
| `outgoing`, `outgoing --hold ID`, `outgoing --retry ID`, `outgoing --drop ID` | Mail waiting to go out by email, each with when it was queued; or one message held, retried now, or dropped (the desk's **Mail out**). |
| `held-copies [--holder D \| --none]` | Name the other post office that keeps your users' recent mail, stop it, or show it (section 13.2). |
| `hold-for [--add D [--total-mb N] \| --remove D \| --fetch D]` | Keep another post office's users' recent mail, end it, ask now, or list them (section 13.2). |
| `know --domain D [--fingerprint F]`, `post-offices [--block D \| --unblock D \| --forget D \| --refresh]` | Other post offices (chapter 13). |
| `radio-link --domain D --gateway CALL --partner CALL --dial HZ --every S --at S --length S`, `radio-link --remove D`, `radio-links` | Radio links to other post offices (13.3). |
| `route --via CALL --users-at CALL,…`, `routes` | Routes for a cut-off area (chapter 14). |
| `lists`, `list --make ADDR --name NAME --owner ADDR,…`, `list --remove ADDR` | The lists: each one's name, owners, senders, members and gateways; make one with its first owners, or remove one (chapter 9). |
| `trustees ADDR [--set ADDR,…]` | A role mailbox's trustees, said or named; `--set ""` names none (chapter 9). |
| `jobs [--install]` | The runner for the desk's jobs; `--install` puts it in place once (with sudo). |
| `backup --to FILE [--passphrase-file F]`, `restore FILE [--force] [--passphrase-file F] [--without-mail]`, `mail-backup` | Backups (chapter 11). |
| `backup-mx [--add NAME \| --remove NAME]` | The backup mail servers: make one's token, list them, or take one away (chapter 16). |
| `backup-door --primary URL --token-file FILE [--host NAME] [--listen ADDR]` | On the backup's server: its door, for its Stalwart's MTA hook (127.0.0.1:8472). Run again with no flags (chapter 16). |
| `standby [--add NAME --public KEY --address IP,… \| --remove NAME]` | On the main server: register a standby, list the standbys and when each last asked, or take one away (chapter 17). |
| `standby --job update\|restart --name NAME` | On the main server: ask a standby to update or restart at its next check-in (section 17.5). |
| `standby --key`, `standby --primary URL --token-file FILE`, `standby --status`, `standby` | On the standby: its key, its first copy, what it holds, and its service (chapter 17). |
| `take-over [--without-mail] [--no-start]` | On the standby, as root: become the post office; refused while the main one answers (section 17.2). |

## 22. Troubleshooting

| You see | Do |
|---|---|
| The port 25 check does not say `open` | The provider blocks outgoing mail. Ask them to open it, or choose another provider. |
| The installer stops at a command | Put right what it names, then run the installer again: what is done stays done. |
| Caddy gets no certificate | `po.radiopost.org` or `autoconfig.radiopost.org` does not point at the server yet. Check the A and CNAME records (section 5.1), wait for DNS, then `systemctl reload caddy`. |
| A user's mail program cannot send, and quotes `* OK [CAPABILITY IMAP4rev2 …] Stalwart IMAP4rev2 at your service` | Its outgoing server is set to port 993, where Stalwart answers mail programs that read. Set it to 465, SSL/TLS, normal password ([the user's manual, section 9.2](../manual/manual.md#92-in-a-mail-program)). Serve `autoconfig.radiopost.org` (chapter 10) and mail programs find this by themselves. |
| The check says a record `FAIL` | Publish it as the line says. DNS takes minutes to an hour to reach the world: check again later. |
| Users' mail out is refused: *501 5.5.4 You are not allowed to send from this address* | Stalwart's **Must Match Sender** rule names only one form of the `radiopost` account. Name both (section 5.2, setting 7) and restart Stalwart. |
| Stalwart refuses the post office's login as `radiopost` | Give the full address in `config.json`'s `smtp`, written `radiopost%40radiopost.org`. |
| Every email for users is let in without checks, or none arrives | The door is not called. Restart Stalwart after its settings (section 5.2), then test the door (section 19.4). |
| Email for a user is refused right after `RCPT TO`: *550 5.1.1 Mailbox does not exist* | The user has no mailbox at Stalwart. With **Mailboxes** set (chapter 6), **Make mailbox** on the desk's Accounts tab, or `radiopost-po mailbox --address A`; otherwise make it by hand (chapter 9). Accounts made by a code before 0.1.0-beta.28 have none: Health names them. |
| **Make mailbox**, or a new account's mailbox, says *invalidPatch Invalid value for object property* | Stalwart refused the password in the form a post office before 0.1.0-beta.29 sent it. Update the post office (chapter 10), then **Make mailbox** on the desk's Accounts tab for each account Health names. |
| A user cannot sign in to their mail: they forgot the password | **New password** on the desk's Accounts tab, or `radiopost-po password --address A` (chapter 9). Give it to them off the air. |
| The desk's jobs stay *asked for, waiting for the runner* | `sudo radiopost-po --dir /var/lib/radiopost jobs --install`, once. |
| Health is red | Do what the line says. You are emailed again when all pass. |
| A user registered a gateway here by mistake, or under the wrong account | The desk's **Gateways** tab, **Unregister**; or `radiopost-po unregister --callsign CALL`. Before 0.1.0-beta.28, by hand (chapter 9). |
| The post office's log says the mail server cannot be read | **Mailboxes** is not set to Stalwart with its API key (chapter 6). |
| Mail through the backup is refused at the post office for DMARC | The post office's Stalwart does not skip DMARC for the backup's address (chapter 16, step 6). |
| The backup holds every message back with `451` | Its door has no copy of the accounts yet: check its log, and that it reaches `https://po.radiopost.org`. |
| The FCC copy never comes: *the fetch failed … http status: 403* | Update to 0.1.0-beta.24 or later (chapter 10): the FCC's site refused the requests of earlier releases. If it still fails, fetch the file on the server with `curl -o /tmp/l_amat.zip https://data.fcc.gov/download/pub/uls/complete/l_amat.zip` and build the copy from it: `sudo -u radiopost radiopost-po --dir /var/lib/radiopost licences --from /tmp/l_amat.zip`. |

## 23. What is not built yet

- **Enrollment with a Logbook of the World certificate.** An application is decided by a person,
  or by the postcard.
- **A credential signed by a stolen key, renewed by radio.** Its user's client renews it over the
  Internet (section 12.3).
- **A user's own mail program counts as third-party mail**, as mail from the Internet does: it is
  held back from stations abroad without an arrangement.

These are built and pass RadioPost's automated tests, but have not yet run on a real server or on
the air:

- **Taking over on the standby** (17.2). The standby takes its hourly copies on radiopost.org's
  real servers; the take-over itself and the first drill (17.3) are planned for late January 2027.
- **Recent mail for chosen accounts** (17.4): tried against a stand-in for Stalwart only.
- **Upgrade** and **Restart** of the standby from the desk, and the saved take-over checklist
  (17.5).
- **Copies of recent mail at another post office** (13.2).
- **A post office known by its key's fingerprint, and a radio link to it** (13.1, 13.3): tried
  with two post offices and gateways with networking switched off, not on the air.
- **Trustees of a role mailbox** (chapter 9): not yet used by an operator.
- **A credential that lapsed during a cut, renewed for 30 days more** (chapter 9).

## 24. Glossary

| Word | Means |
|---|---|
| Backup mail server | A second mail server, MX 20, that takes the post office's mail while it is down (chapter 16). |
| Caddy | The web server: the certificate, and HTTPS in front of the post office and Stalwart. |
| Credential | A signed file that proves an address and callsign belong together. The post office issues them. |
| Desk | The post office desk, in the RadioPost client: how operators run the post office. |
| DKIM | A signature on outgoing email, with a key whose public half is in DNS, so receivers can trust it. |
| DMARC | A DNS record saying what receivers do with mail that fails SPF and DKIM. |
| The door | The post office's check on each email before Stalwart takes it, called by Stalwart's MTA hook. |
| Jobs runner | The server's own service that runs the desk's jobs, from a fixed list. |
| MX | The DNS record that says which server takes the domain's email. |
| Operator | A callsign the post office's settings name: its holder gets the desk. |
| PTR | Reverse DNS: the name an address gives back. |
| SPF | A DNS record listing the servers allowed to send the domain's email. |
| Stalwart | The mail server. |
| Standby | A second server holding a copy of the post office, ready to take over (chapter 17). |
| Tunnel (SSH) | A way to reach a page on the server through your SSH connection, without opening a port. |

---

# Appendix

## Where to read more

| Subject | Document |
|---|---|
| The desk, tab by tab | [The user's manual, Part 4](../manual/manual.md#part-4-the-post-office-desk) |
| Running a gateway | [The user's manual, Part 3](../manual/manual.md#part-3-radiopost-gateway) and [the gateway guide](gateway.md) |
| How RadioPost works | [The concept](../concept/00-concept.md) |
| The post office's protocols | [RP-5, the post office API, and RP-6, email](../../spec/README.md) |
| Stalwart | [stalw.art/docs](https://stalw.art/docs) |
| Releases | [github.com/KK4ODA/RadioPost/releases](https://github.com/KK4ODA/RadioPost/releases) |
| Bugs and ideas | [github.com/KK4ODA/RadioPost/issues](https://github.com/KK4ODA/RadioPost/issues) |

## Keeping this guide current

This guide is part of the programs, as the user's manual is. A change to what an operator sets up,
types or sees on the server (an installer step, a command, a setting, a file, a message) updates it
in the same commit, with a new **Version** and a row in the change log below. `check_docs.py` holds
the header to the change log; **Describes** moves with `tools/release.py bump`; and
`python tools/manual/build.py check` checks its contents, figures and links. Its schematics are
drawn by `tools/figures/server.py`; its screenshots of the desk are the user's manual's.

## Change log

| Version | Date | Changes |
|---|---|---|
| 1.0.0 | 2026-11-15 | Rewritten in the manual's style: step by step around the installer, with schematics and screenshots, a contents, troubleshooting and a glossary. The previous guide's content is kept: the setup by hand is now chapter 18, and the backup mail server chapter 16. |
| 1.0.1 | 2026-11-17 | Troubleshooting: the FCC copy that never comes (the FCC's site refused releases before 0.1.0-beta.24), and building it from a file fetched by hand. |
| 1.1.0 | 2026-11-18 | Every account gets its mailbox: a code for a new address makes it and shows its password once, a postcard's enrollment makes it and emails the welcome, Health names an account without one, and **Make mailbox** (the Accounts tab, `radiopost-po mailbox`) makes a missing one. The API key's rights gain `sysAccountCreate`. Accounts made by a code had no mailbox, so email from outside was refused for them. |
| 1.2.0 | 2026-11-18 | Chapter 9 *Gateways*: the desk's **Gateways** tab and its **Unregister**, `gateways` and `unregister` on the server, and, before 0.1.0-beta.28, unregistering by hand (the credential revoked on the desk, the record taken out of `state.json`). Chapter 20's commands and chapter 21's troubleshooting to match. |
| 1.3.0 | 2026-11-18 | **New password** on the desk's Accounts tab and `password` on the server: a new password for a user who lost theirs (Stalwart has none of its own), only the password changed. The API key's rights gain `sysAccountUpdate`. Troubleshooting: a mailbox refused with *invalidPatch* (a post office before 0.1.0-beta.29 sent the password in a form Stalwart refuses), and a forgotten password. |
| 1.3.1 | 2026-11-19 | Section 5.2: the API key's permissions named as Stalwart's page shows them, *Same as account*; the guide had said *Inherit*, Stalwart's word in its code. |
| 1.4.0 | 2026-11-21 | Caddy lets any web page read the gateways' status list (RP-5 §4.6), which radiopost.org's directory now reads from each visitor's browser: the installer's Caddyfile and section 18.2 gain the `header` line, chapter 10 says how to add it to a post office set up before 0.1.0-beta.35, and chapter 17 says so. |
| 1.5.0 | 2026-11-26 | Chapter 15: mail a user sends from a mail program to another user here is refused when it is encrypted or carries a program (RP-6 1.4.0 §2.6), and the log names it; the door's checks list programs, which they always refused. Chapter 7's sixth test sends encrypted mail from a user's mail program too. Such mail had reached the radio unjudged. |
| 1.6.0 | 2026-11-30 | Chapter 9 *Lists*: an address whose mail goes to its members, written to by its senders and kept by its owners (RP-5 1.9.0 §6.9); made and removed on the desk's **Lists** tab, or with `list --make` and `list --remove`, listed with `lists`; its mail placed at its gateways as well as each member's usual ones; an email to a list refused by Stalwart. Chapter 20: the commands. |
| 1.7.0 | 2026-11-30 | Chapter 9 *Email to a list* (RP-6 1.5.0 §2.7): a list's mailbox at Stalwart, made with the list, keeping nothing; what the door asks of a list's email; the list's copy, from the list's address and sent from `postmaster@`; **Make mailbox** and `mailbox --address` for a list. Chapter 9 had said Stalwart refuses email to a list. |
| 1.8.0 | 2026-12-02 | Chapter 9 *A gateway's credentials*: each registration issues one, the desk shows them as one line a key, a gateway from 0.1.0-beta.48 updates its record without a new one (RP-5 1.10.0 §6.4), and **Revoke** on that line stops the gateway. |
| 1.9.0 | 2026-12-05 | Mail programs find their settings from a user's address: the installer asks for a CNAME `autoconfig.radiopost.org` beside the A record in step 2, lists it in step 7, and its Caddyfile gains a site that passes Stalwart's settings file on and answers `404` to the rest (section 18.2, chapter 17, figure 4). The check notes when that name does not give mail programs IMAP on 993 and SMTP on 465. Chapter 10 adds it to a post office set up before 0.1.0-beta.51; troubleshooting has the error a mail program shows when it sends through 993. A user's Thunderbird had its outgoing server on 993, and could not send. |
| 1.9.1 | 2026-12-10 | Chapter 22 no longer lists email to a list as not built: chapter 9's *Email to a list* has described it since 1.7.0 (RP-6 1.5.0 §2.7). |
| 1.10.0 | 2026-12-14 | Chapter 19 lists `info.device_grants` (users add their own devices, RP-5 1.11.0 §6.10) and `info.approval` (automatic approval on a test post office, §6.7). |
| 1.10.1 | 2026-12-15 | Chapter 11: a backups folder that Dropbox or OneDrive copies elsewhere, and how to change it. The health check's backup line names **On this computer, by itself** as well as a download. |
| 1.11.0 | 2026-12-16 | Chapter 3: *A computer of your own instead*, a post office at home on a Proxmox host: a fixed public address, port 25, reverse DNS, the router's ports, and a Debian virtual machine (a container not tried). |
| 1.12.0 | 2026-12-17 | Chapters 3 and 5: a 64-bit ARM machine such as a Raspberry Pi, with the release's `radiopost-tools-linux-arm64.zip` (from 0.1.0-beta.64); the whole setup not yet tried on one. |
| 1.13.0 | 2026-12-23 | Chapter 9: what the welcome email after an approval says (no code, nothing typed, the password for a mail program only), and a code for a user whose computer lost the application. |
| 1.14.0 | 2026-12-24 | Chapter 3: *No Internet at all*, pointing to the new guide for a post office on the station's computer with no Internet ([the off-grid station](offline-post-office.md)). |
| 1.15.0 | 2026-12-24 | Chapter 17, *A standby post office*: a second server that takes a sealed copy of the post office every hour, restores it with nothing running, takes over with `take-over` (refused while the main one answers), and a main post office that stays stopped when DNS names its standby; its setting up, the take-over and a drill twice a year. Section 19.4's unit gains `RestartPreventExitStatus=3`. Chapters 17 to 23 are now 18 to 24. |
| 1.15.1 | 2026-12-24 | Section 17.1: the standby's `/etc/hosts` names it `po2`, not the post office, which made it ask itself for copies; `standby` and `take-over` refuse while the post office's name resolves to the server itself. |
| 1.16.0 | 2026-12-24 | Chapter 12 is *Rotating the keys*: the DKIM keys (12.1), the post office's key replaced with `key --new` (12.2), and a stolen key revoked with `key --revoke` (12.3). `check` fails while a revoked key is still in DNS. Chapter 23 names what is not built: clients learning a new key, and users enrolled again without a code. |
| 1.17.0 | 2026-12-25 | RadioPost clients now learn a new key by themselves (12.2), so chapter 23 no longer lists it. |
| 1.18.0 | 2026-12-25 | Chapter 8: what an Internet cut does to email out, and **Mail out**'s hold, retry and drop; chapter 21: `outgoing --hold`, `--retry`, `--drop`. |
| 1.19.0 | 2026-12-25 | 12.3: after a stolen key is revoked, users need no new code: a credential the post office issued with it renews under the new key (RP-5 1.13.0 §3.2), and RadioPost clients do it within the hour. Chapter 23 lists only renewal by radio for it. |
| 1.20.0 | 2026-12-25 | 17.4: the standby keeps the recent mail of chosen accounts (`standby --choose`), and a take-over puts it back (`put-back-recent` to run it again); 17, 17.2 and the drill in 17.3 say so; section 5.2's note adds `jmapBlobGet`. |
| 1.21.0 | 2026-12-25 | 17.5: the desk's **Standby** box; the standby checks in every 5 minutes and takes **Upgrade** and **Restart** for its own jobs runner, nothing else; 17.1 says so; chapter 21 adds `standby --job`. |
| 1.22.0 | 2026-12-25 | 13.1: a post office with no Internet known by the fingerprint of its key (`know --fingerprint`); DNS, once reached, confirms its keys or stops it. Chapter 21 says so. |
| 1.23.0 | 2026-12-25 | 13.2: copies of recent mail kept at another post office, sealed to each user's devices (`held-copies --holder`, `hold-for --add`, RP-5 1.15.0 §6.12); chapter 21: both commands. |
| 1.24.0 | 2026-12-25 | Chapter 9: trustees of a role mailbox, who make its volunteers' codes and revoke their credentials (`radiopost-po trustees`, the Accounts tab's **Trustees**); chapter 21 adds `trustees`. |
| 1.25.0 | 2026-12-25 | 13.3 (new): radio links to other post offices (`radio-link`, `radio-links`): mail for a linked domain goes by email first and also to your gateway after 15 minutes. Chapter 21 says so. |
| 1.26.0 | 2026-12-25 | 13.3: what your post office checks in mail from a linked post office (the sender's proof, your own accounts only) and that mail arriving by both email and radio is filed once. |
| 1.27.0 | 2026-12-25 | 13.3: the gateways now call each other in the partner's window and one session carries the mail both ways; the log line; a session cut short is tried again and files nothing twice. |
| 1.28.0 | 2026-12-25 | Chapter 3: outside the United States, the questions to settle with the regulator before Internet mail goes to radio, each with where the country's rules file answers it; in the European Union or the United Kingdom, a note on personal data under the GDPR. |
| 1.29.0 | 2026-12-25 | Chapter 2 points to *RadioPost when the Internet is missing* (the ten offline cases) and says which chapters set up cases 5, 6, 7 and 10, and the off-grid guide for case 8. Chapter 23 lists what is built and tested but not yet run on a real server or on the air: the standby's take-over and recent mail, the standby's desk buttons, held copies, the radio link, trustees and lapsed credentials. Chapter 9: a credential that ran out during a cut renews for 30 days more. |
