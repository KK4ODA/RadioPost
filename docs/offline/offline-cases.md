<!-- SPDX-License-Identifier: CC-BY-4.0 -->
# RadioPost when the Internet is missing: ten cases

RadioPost keeps mail moving in ten situations where some part of the Internet is gone. Each case
below has a schematic, what the user, the gateway and the post office each do, how far it has been
tested, and its limits. Seven of the ten have run only in automated tests or a simulated radio
channel; the table at the end says which.

This set is the one source for the manual, the guides, the READMEs, radiopost.org and the videos.
Copy the pictures and the wording from here, so they all say the same thing.

## Who is who

RadioPost has four parts.

- The **client** is the program on the user's computer. It writes and reads mail and talks to a
  modem such as Aether HF.
- A **gateway** is a station with a radio and, normally, the Internet. It answers the client's
  calls and passes mail to and from the user's post office.
- A **post office** is a server that holds accounts, signs credentials, and exchanges ordinary
  email with the rest of the world.
- A **credential** is a signed card the post office gives each of a user's devices. A gateway reads
  it to know who is calling, so it needs no password and no Internet to check it.

The pictures use made-up names only: Ana (N0CALL) and Ben (N3CALL) are users, N1CALL-10 and
N2CALL-5 are gateways, and north.example and south.example are post offices. The colours follow the
manual: blue for a user, orange for a gateway, green for a post office, purple for ordinary email,
red for what is broken. A dashed orange line is radio, a solid dark line is the Internet, a dashed
red line is an Internet cut.

## Evidence words

Each case uses one of these.

- **On the air**: RadioPost has done it over real radios between real stations.
- **Real servers**: it runs on the project's own servers.
- **Automated tests**: real programs run in a test, with a simulated radio channel or a stand-in
  for a mail server. No radio and no live server took part.

## Case 1. The user has no Internet

![Case 1](fig/case-01-no-internet.svg)

This is the ordinary RadioPost path, and every other case builds on it.

- The user writes mail in the client with no Internet at all, and calls a gateway by radio.
- The gateway checks the user's credential, takes the mail, and hands over any mail waiting.
- The post office sends the mail on as ordinary email, and receives replies for the user.

Evidence: on the air. The author's mobile and portable stations, with no Internet, have sent and
received mail through the author's gateway on 80 m and 40 m since November 2026, and testers have
done the same.

Limits: a gateway that has the Internet must be in radio range. When none is, one of the next cases
applies.

## Case 2. The gateway loses its Internet

![Case 2](fig/case-02-gateway-cut.svg)

A gateway that loses the Internet keeps serving the users who call it.

- The post office places copies of each user's new mail ahead of time at the gateways the user
  named as usual ones. The gateway fetches them while it has the Internet.
- With no Internet, the gateway still hands those copies to the user by radio.
- It keeps the mail the user sends in its queue, and reports it to the post office when the
  Internet comes back.
- A message from one local user to another is delivered in place, without waiting for the
  Internet.

Evidence: automated tests (the gateway, post office and client run together, and the session
replays in the test vectors). No on-air record yet.

Limits: only mail that reached the post office before the Internet went down, and only at the user's usual
gateways. Copies are kept about seven days within a size limit, and large attachments are not
copied ahead. The user names usual gateways beforehand, in the client's Setup. The gateway's
operator can read their own mail at the gateway over the station's local link.

See the manual, section 21, and RP-5 §5.8, RP-7 §4.4.

## Case 3. Gateways pass mail along by radio

![Case 3](fig/case-03-forwarding.svg)

A gateway that has had no Internet for a while can hand its mail to a partner gateway that has
the Internet, by radio, during agreed windows.

- The post office notices the gateway with no Internet, and places copies of its users' mail at the partner
  instead.
- The gateway with no Internet calls its partner in a window. It hands over the mail its users sent and collects
  the copies placed for them.
- The partner reports the mail to the post office, which sends it on.

Evidence: automated tests only (the six forwarding tests, F-01 to F-06). RP-7 is still a Draft, and
the first trial on the air is waiting until there are more gateways.

Limits: the operators set partners, windows and routes beforehand (`radiopost-po route`). Windows
must sit inside the segments where automatic control is allowed.

See the manual, section 22, the server guide, section 14, and RP-7.

## Case 4. Station to station, with no gateway

![Case 4](fig/case-04-station-to-station.svg)

Two users can send mail straight to each other by radio, with no gateway and no Internet.

- Ana calls Ben by his callsign. Each client checks the other's credential.
- The mail crosses in one session, and each side keeps a signed proof of it.
- When either client next has the Internet, it reports the session to the post office, so the
  record is complete.

Evidence: on the air. An 8.4 kB message and a form (ICS-213) crossed between two stations on 40 m
in November 2026.

Limits: both stations must be on the same frequency at the same time, one of them listening.

See the manual, section 10.

## Case 5. The post office's server fails

![Case 5](fig/case-05-standby.svg)

A second server at another hosting company keeps a fresh copy of the post office and can take over.

- Every hour the standby fetches a sealed copy of the post office's files, and every night a copy of
  its mailboxes. For accounts the operator chooses, it also keeps recent mail every hour.
- If the main server stops, the operator runs the take-over command on the standby and points DNS
  at it.
- Users and gateways change nothing: the standby has the same key, addresses and credentials.

Evidence: real servers. The project's standby has fetched hourly copies of radiopost.org since 24
December 2026. A take-over has not been drilled; the first drill is planned for late January 2027.
Recent-mail copying has run only against a stand-in mail server. The standby cannot send email yet,
because its hosting company blocks outgoing mail for new accounts.

Limits: the operator does the take-over and the DNS change by hand. Take-over refuses while the main
server still answers, and a main server that comes back stays stopped if DNS names the standby.

See the server guide, section 17, and the manual, section 33.

## Case 6. Read recent mail at another post office

![Case 6](fig/case-06-held-copies.svg)

A second, independent post office can hold the last seven days of a user's mail, sealed so only that
user's devices can open it.

- The user opts in, in the client's Setup. The home post office's operator names the holder.
- Every hour the holder fetches the copies, sealed to each of the user's device keys. Its operators
  hold bytes they cannot read.
- When home cannot be reached, the client opens the copies at the holder with the same credential,
  in a folder called **Held at**.

Evidence: automated tests only (two test post offices, a stand-in mail server, and the real client).
Not installed on any live server.

Limits: opt-in, seven days and 50 MB per user. Both operators must accept each other. Only the
RadioPost client reads the copies, and they are read-only.

See the server guide, section 13.2, and design document 14.

## Case 7. The Internet comes and goes

![Case 7](fig/case-07-intermittent.svg)

Storms and attacks take the Internet down for hours, then it returns. RadioPost waits.

- The post office's **Mail out** retries every 20 seconds. When the Internet returns, each waiting
  message goes once.
- The operator can hold, retry or drop any message from the desk. A message nobody holds is given up
  after three days.
- A credential lasts 90 days and renews by itself in the last 30, over the Internet or
  through any gateway that has the Internet. One that expired while the Internet was down still
  renews for 30 more days.

Evidence: automated tests only. Real cuts of hours have not been run.

Limits: past 120 days with no contact, the device must enroll again.

See the manual, section 29, and design document 13.

## Case 8. A whole post office on one computer

![Case 8](fig/case-08-off-grid-station.svg)

A club or a field station can run a post office with no Internet at all, inside RadioPost Gateway on
one computer.

- The operator chooses **Set up a station with no Internet**. The gateway then runs a post office of
  its own.
- Users join by radio, or on the station's Wi-Fi, and check the post office's key against the
  fingerprint printed on the station's card.
- A laptop on the station's Wi-Fi finds it as a station near me and sends mail with no radio. Users
  with no computer of their own sign in at the station's computer.
- The station seals a backup to a folder once a day.

Evidence: automated tests only, on Linux, with a simulated radio. Not yet run on the air, on
Windows, or on macOS. A test on Windows is planned.

Limits: mail stays among the station's users unless Case 10 links it to another post office. There
is no mail server, so no ordinary email.

See the manual, section 21 (A station with no Internet), and design document 10.

## Case 9. Joining a post office by radio

![Case 9](fig/case-09-enroll-by-radio.svg)

A new user can apply for an account over the air, through a gateway.

- The client sends a signed application by radio. The gateway passes it to its post office.
- With a code from the operator, the credential and the post office's key come back in the same
  call. Without one, the operator decides later.
- The user checks the key's fingerprint against the station's card, its web page, or the operator's
  voice.

The code is proven, never sent, so a listener learns nothing that lets them join in the user's
place. Nothing on the air is secret: the application carries a public key and the credential is
signed.

Evidence: automated tests only (end to end over a simulated radio, and conformance test G-11). Not
on the air.

See the manual, section 5.6, and design document 9.

## Case 10. Two post offices with no Internet linked by radio

![Case 10](fig/case-10-post-office-link.svg)

Two post offices that have lost the Internet, such as two off-grid stations, can exchange mail by
radio through their gateways.

- The operators set a radio link at the desk: the other post office, its key's fingerprint, and its
  gateway's windows.
- Mail for the other domain tries the Internet first. After 15 minutes it goes by radio instead.
- The gateway calls the partner in every window. One session carries mail both ways, and each post
  office checks the other's key on the air.
- If the Internet comes back, the first road to deliver wins and the other is dropped.

Evidence: automated tests only (two post offices and gateways with networking switched off). Built
in release 0.1.0-beta.87; not installed anywhere yet.

Limits: the operators exchange fingerprints and windows beforehand. One hop only, and only between
RadioPost users.

See the server guide, section 13.3, and the manual, Settings, Radio links.

## Evidence summary

| Case | What keeps working | Evidence | Operator action |
|---|---|---|---|
| 1 | User without Internet sends and receives | On the air | None |
| 2 | Gateway without Internet serves its users | Automated tests | User names usual gateways |
| 3 | Gateways forward by radio (RP-7, Draft) | Automated tests | Partners, windows, routes |
| 4 | Station to station, no gateway | On the air | None |
| 5 | Standby server takes over | Real servers (copies); take-over not drilled | Take-over and DNS by hand |
| 6 | Recent mail read at another post office | Automated tests | Both operators agree; user opts in |
| 7 | Intermittent Internet: mail waits, credentials renew | Automated tests | Hold, retry or drop if needed |
| 8 | Post office on one computer, no Internet | Automated tests (Linux) | Set up the station |
| 9 | Joining by radio | Automated tests | Code or approval |
| 10 | Two post offices with no Internet, linked by radio | Automated tests | Link set at both desks |

Two cases have run on the air and one on real servers. The other seven are built and pass their
tests, and each waits for its first real use.

## Reusing the set

- The pictures are SVG files in `fig/`, drawn by `tools/figures/offline.py` with the shared style
  in `tools/figures/style.py`. Run `python3 tools/figures/offline.py` after a change and commit the
  script and the pictures together. CI checks that the script makes no change.
- The pictures carry no evidence labels, so a video can use them as they are. The evidence goes in
  the words beside them, and changes as cases are tried; update this file first, then the copies.
- Keep the made-up names. No real person's name or callsign appears in the pictures.
- Say "tested only in automated tests" or "in simulation" wherever this file does. Do not round a
  case up to "on the air".
