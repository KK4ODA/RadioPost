# RadioPost — working notes for Claude Code

## What this is
RadioPost: a federated email system for amateur radio (gateways anyone runs, post offices groups
run, ordinary email addresses, no central server). The author is KK4ODA. Its first modem is Aether
HF (`KK4ODA/aether-hf`), but RadioPost is modem-independent.

## Layout
- `spec/` — **the protocols, normative**: RP-0 conventions, RP-1 identity, RP-2 messages, RP-3
  session protocol, RP-4 modem interface (RPMI), RP-5 post office API, RP-6 email, RP-7 forwarding
  (a draft). `spec/README.md` is the index. Where a program and a spec disagree, the spec wins.
- `docs/concept/` — the plain-language concept, with schematics.
- `docs/design/` — `00-detailed-design.md`: the map, decisions D1–D33, the programs' parts, the order of
  work, the open questions; `01-conformance.md`: the conformance tester's outline (its tests by
  role, conformance mode, the test adapter, what each phase adds); `02-wishlist.md`: the wishlist
  (every wish for the programs, grouped and prioritized, each checked against the specifications;
  the gaps found in them; what is set aside and why); `10-station-mode.md`: a station with its
  own post office (accepted 2026-12-24, step 1 built): `radiopost_gateway::home` makes it
  (`radiopost-gateway station`) and runs the post office in the gateway's process (`home::start`,
  idempotent, from `Runner::new` and `station::run`), its API on every interface at `api_port`
  (8770), the base URL `http://<station name>:<port>/rp/v1` reached on loopback through
  `radiopost_api::reach`; the panel's `/api/users*` go through `Running::admin`;
  `tests/station_mode.rs` is M1 to M5. The window (design 10 §5): **Set up a station with no Internet** posts `/api/station` (`home::make_here`, refused once settings exist); `/api/state.station` shows the Users box and page (codes with a printable card, applications, accounts, revoke by the device's hex). `tools/station_check.mjs` (`NODE_PATH=$(npm root -g) node tools/station_check.mjs`, after `cargo build -p radiopost-gateway -p radiopost-client`) runs real panels and the real client through W1 to W8; rebuild after a planted fault, or it runs the old binary. Backups and start with the computer (design 10 §7, §8): `radiopost_gateway::backup` seals the whole gateway folder (logs, `backups`, `backup.json` and `*.part` left out) with the post office's backup format once a day to a folder the operator names (`backup.json`, 0600: folder, passphrase of 12 or more, last, failed), keeping the newest seven; `home::start` checks hourly. `POST /api/restore` (`home::restore_here`) and `radiopost-gateway restore FILE` make a station from one, refused over a gateway already set up. The shell's **Start with the computer** is `Panel::with_start_at_login`, backed by tauri-plugin-autostart. `tests/station_backups.rs` is B1 to B6; station_check runs W9 to W11. A station near me (design 10 §9, §10): a station named `*.local` (`home::STATION_NAME`, `radiopost-station.local`, the default) announces `_radiopost._tcp.local` with TXT `domain`, `path` and `fp` (`radiopost_api::near`, mdns-sd; `home::announce`, `withdraw` sends the goodbye); `radiopost_api::reached_at` resolves a `.local` host itself (`near::resolved`, 60 s cache), so a computer without mDNS in its resolver still reaches it. The client's `near.rs` lists stations (`/api/near`, 4 s) and takes one only if a key in its `/info` has the fingerprint typed from the card (`/api/near/take`); Getting started's **A station near me**. `tests/station_mdns.rs` is L1 to L5; station_check's W12 (a wrong fingerprint refused, then enrolled). The local link on the station's Wi-Fi (design 10 §11, §12): `home::start` widens the gateway's local link (`local_link::widen`) to `0.0.0.0:8623` (`rpmi::local_link::STATION_PORT`, env `RADIOPOST_STATION_LINK_PORT`, 0 off; 8622 stays loopback, Linux refuses both binds), one station of the channel, so the gateway's own end alone answers calls to it. The client's `start::station_gateway` asks 8623 at its post office's host when the base URL is plain `http://` and the host is `.local` (any address) or private, link-local or loopback (`station_host`, N5); `near::address_of` takes an address off loopback where the answer has one (a laptop had been sent to its own 127.0.0.1), and `radiopost_api`'s agent asks a `.local` post office with no proxy (the container's `HTTPS_PROXY` had taken it). `tests/station_link.rs` is N1 to N4; station_check's W13. Accounts at the station's computer (design 10 §13, §14): Setup's **Share this computer** seals each home's seed in `device.sealed` (`radiopost_api::passcode`: PBKDF2-HMAC-SHA256 600 000 iterations, ChaCha20-Poly1305) and deletes `device.key`; `app/client/src/accounts.rs` holds open seeds in the process, counts wrong passcodes (5, then 30 s doubling) and adds a station user (`add_user`: a home of its own, its own key, `account.json`); `Store::device` of a sealed home is the open seed or an error. The panel answers only the sign-in routes while nobody is signed in (`open_while_signed_out`), one account at a time, signs out after 10 minutes with no POST (the page sends `/api/awake`), keeps a user's address list in their own home (`Panel::book`) and refuses a user the desk, alerts and backups (`operators_alone`). `tests/station_accounts.rs` is A2 to A5 and A7; station_check's W14. `11-key-rotation.md`: a new post office key and a stolen one (resilience Phase 2, 2026-12-24): `radiopost-po key [--new | --revoke KID]` over the operator's port (`POST /keys`, `postoffice/src/keys.rs`, no restart: `config.json` then `key.hex`); a replaced key in `info.former_keys`, listed in DNS and `/info` for 90 days; a revoked one in `info.revoked_keys`, in `/revocations` `kids`, kept in the post office's own trust so its credentials read `credential-revoked`; `check` fails while a revoked key is in DNS; `tests/keys.rs`. Clients follow their own post office's keys at each contact (RP-1 1.5.0 §7.3, `credential::followed_keys`, `online::follow`; a key added by hand is `pinned`, never replaced). `14-held-copies.md`: recent mail held at another, independent post office (design 12 option B, RP-5 1.15.0 §6.12, 2026-12-25): `core/postoffice/src/held_copies.rs` (home: `held-copies --holder D|--none`, users opt in at `/held-copies`; holder: `hold-for --add D --total-mb N`, asks `/held-copies/fetch` hourly signed under `RadioPost-held-copies-v1`, keeps 7 days and 50 MB an account in `held/<home>/`), copies sealed to every device key (`radiopost_api::sealing::seal_to_devices`), read by the client's `held.rs` (Setup's **Copy of recent mail**, the **Held at** folder while home does not answer); tests `core/postoffice/tests/held_copies.rs` and `app/client/tests/held_copies.rs` are C1 to C7. `03-scanning.md`: gateways that
  scan their channels (W50, gap G21; accepted and built 2026-11-17, its §9 the details). The modem
  scans (Aether's ADR-0129, 0.2.0-beta.162) and the gateway says where: RP-4 1.1.0 (`caps.scan`,
  `scan`, `connect`'s `call_s` with `caps.call_s`) and RP-5 1.1.0 (a channel's `scan_s`). The
  gateway's `Settings.scan` (*Scan these channels*) is scanned at start, partner calls stop and
  restart it, an end it did not ask for stays ended, and `record.json` (the record and the home it
  was registered from) lets it update its record when the modem's `scan_s` changes
  (`operator::update`, `PUT /gateways/{callsign}`, RP-5 1.10.0 §6.4: no credential issued; a
  post office that answers `404` while its list names the gateway is registered with again by
  `POST`, one that no longer lists it is not). Until 2026-12-02 it registered again by `POST` at
  each change, and each registration added a credential: sixteen for KK4ODA-1 at radiopost.org in
  two weeks. The client takes `call_s` from its kept list (`Store::scan_s_of`).
  Other modems on the scanned radio (§10, 2026-12-05, RP-4 1.11.0): Mercury's, VARA's, Data2G's and
  ARDOP's adapters pass `PENDING`/`CANCELPENDING` on as `arriving` (`caps.arriving`) to a host that
  listens with nothing of its own up; the gateway's `ScanHold` stops Aether's scan with `stay`
  (`Modem::stop_scan(true)`, `Host::scan_stop_staying`; a partner call's stop still goes home) on
  `arriving` or a call another modem answered, and scans again 15 s after (`SCAN_AGAIN_AFTER`; an
  arrival left 60 s is over); word of a call less than 1 s after a move (`NOTICE_LAG`; Data2G's
  `PENDING` lags its audio) or a move that ends after the stop leaves the radio tuned back to the
  dial the call was heard on (`heard_on`, `Modem::dial_is`, §10, 2026-12-08); Setup's scan list is the dials of Aether's channels, each once
  (`scanDials`), and Aether's ADR-0129 §18 keeps the radio still while it transmits for another
  program. The Data2G adapter turns `call_s` into `RETRIES` (`data2g_retries`: 10 s, then 12.6 s
  a try, 5 to 20 retries; 5 put back after).
  The simulated channel scans with no clock (`SCAN_DWELL_S` 10 s a dial, as the reference); the
  tester's A-06 runs on it and passes over adapters without `caps.scan`; C-13 and G-10 wait for a
  gateway list in the test post office and dials in the test adapter.
- **Code** (Phase 1 on, D27, D28): Rust throughout, in this repository — `core/`, a Cargo
  workspace (the core library, the gateway, the service), `app/` (the Tauri client) and `adapters/`.
  Forms (W32, RP-2 1.1.0 §8): a form travels as its template's fingerprint (8 bytes of SHA-256 of
  the template's CBOR) and its values by field number; `forms/*.json` are the published templates
  (18 since 2026-11-24: ICS-213 first, FEMA's ICS 202, 204, 205, 205A, 206, 208, 210, 211, 213RR
  and 214 from the NIMS ICS Forms Booklet, FEMA 502-2, and RadioPost's own seven; the order is
  `PUBLISHED_FORMS` in `make.py` and `forms::PUBLISHED`, and the composer lists them by name; the
  ICS 309 is not FEMA's), `radiopost::forms` reads them (`Template::published`, compiled in), checks values
  (`problem`) and makes the text (`shown`); `rpref/forms.py` and `vectors/forms.json` are its
  reference. RP-2 1.4.0 (D49, `docs/design/06-forms.md`, 2026-11-24) added `position` (`[lat,
  lon]` in ten-millionths of a degree, or with a distance in metres), `datetime`, `multi` (bits),
  `rows` (a field's `columns`), `heading`, and a number's `scale` and `unit`; `forms.json`'s
  `every_type` is a test template that uses them all, never published. The client reads each type
  with `compose::value_from_text` (the command line, and the panel's `form_of` with the template)
  and a position with `position_from_text` (degrees, or a grid square's centre with half its
  diagonal); `/api/form-position` fills a position field from W55 and shows what goes. Step 3:
  RP-6 1.3.0 §3.1 puts a `Maps:` line under an emailed form for each position (OpenStreetMap link
  and `geo:` URI; `forms::places`, `forms::email_text`, the post office's mail.rs); the client's
  **Reports map** (`reports.rs`: `gather` from Inbox and Sent, `csv`, `geojson`; `/api/reports`,
  `/api/reports/export` to Downloads by `downloads::write_new`, `/api/reports/map` opening a link
  made from the numbers in the system browser, since the shell refuses other sites) on a second
  `WorldMap` (`showReports`, subsquares; `CLOSE_MAP` in app.js, shared with the stations heard's
  map: Fit never under 10° across, where coasts and named squares show, and zoom to 0.02°; it had
  fitted to 0.05°, one flat grey with often no grid line, 2026-11-30). The client's composer has **Form** (`/api/forms`), `compose --form --field N=VALUE`,
  `forms`; the post office writes a form's text into the email (RP-6 1.1.0 §3.1). A new template
  goes in `forms/` and in `make.py`, never a change to a published one.
  Step 4, templates by fingerprint (RP-5 1.8.0 §4.7 and §6.8, RP-2 1.5.0 §8.3): `GET /forms/{fp}`
  is public and unsigned (the fingerprint is the proof), `PUT /forms/{fp}` takes a client's
  template (64 KiB at most; `Template::from_cbor` reads only what writes back byte for byte); the
  post office keeps them in `state.json`'s `templates` (`TEMPLATES_PER_ACCOUNT`, 100) and passes
  them to `mail::from_message` as `Leaving::templates`; `api-account.json`'s `forms` and
  `forms_cases` replay against it. The client's `templates.rs`: kept templates in the first home's
  `forms/<fp>.cbor` (a file whose bytes do not hash to its name is not held), `held(home)` is the
  published ones then those kept and is what `compose::text_of`, `answer`, `form_from_args`, the
  reader, the composer and the Reports map take; `import` (JSON or CBOR), `exported` (JSON), `remove`,
  `fetch` (own post office, then the sender's by DNS) and `hand_in` (once per account,
  `forms/handed-in.json`; at import and with the hourly renewal). Setup's **Forms kept here**, the
  reader's **Get the form**, `radiopost forms import|export|remove|fetch|hand-in`.
  A form prints as its paper form (W53): `forms/*.print.html`, named by the template's
  fingerprint, each field placed by number, a table's rows in a `tbody` padded to `data-rows`
  (`radiopost::forms::layout`); the reader's **Print**
  prints in place by the page's print styles (the app's window prints itself at `/print`, Tauri's
  `print`: macOS's webview ignores `window.print()`), and **Save** writes a file to Downloads under
  a safe name, never over another, marked as downloaded on Windows (`downloads.rs`, `/api/save`).
  `core/radiopost` is the library of RadioPost's objects; `tests/vectors.rs` replays `vectors/`
  against it, and CI runs `cargo fmt`, `cargo clippy -D warnings` (Aether's lint levels) and
  `cargo test --locked` (`core/README.md`). Writing it found two gaps in the vectors: no ID text
  that must be refused, and no credential signed before its key's validity began. The session
  engines (`session::client`, `session::called`) found two in RP-3: a station called cannot tell
  from an offer whom a message is for (§10), and `session-01` left out the `DONE` that ends a
  gateway's turn after `WELCOME` (§5.2, §5.7). The engines are sans-IO: clock, nonces and the
  user's choices come in through their configuration, so the replays are byte for byte.
  `core/rpmi` is RP-4: the lines, the host's side (`host::Carrier` joins one session to one link,
  each `send` a transmission with `ref` `t<n>`), the simulated channel of `rpref/rpmi.py` (the
  loopback adapter) and that channel on TCP ports; its tests replay both RPMI vector files and
  carry session-03 between its engines. Writing it found two gaps, fixed in RP-4 0.4.0: what a
  request missing a member, or with one of the wrong type, gets (`malformed`), and what an adapter
  that is not shared does with a second host (`busy`, closed). RP-4 §9.5's TCP adapter, whose
  links are TLS connections between machines, is not built yet.
  The dial (RP-4 0.8.0 §4.1, W14, W40): `caps.dial`, `dial` and `tune` (refused `busy` while any
  link or call is up on the station), a `dial` event to every host; `StationConfig.dial_hz` and
  `Channel::dial` in the simulated channel (the vectors' modem starts at `modem.dial_hz`). The
  client's `Options.dial_hz` (`--dial`, the panel's **Channel** after **Choose**) tunes for a call
  and back; the gateway tunes to a partner's open window and back, and with a modem that checks
  no rules but has a dial judges it itself (`gateway/src/rules.rs`: the dial and 3 kHz above it
  inside an automatic segment; badge `outside`). The Aether adapter asks `status` before
  `frequency.set`, since another program's call is no event of Aether's.
  The tuner tone and a call's bandwidth (RP-4 1.2.0 §4.3, §1.1; from the 40 m mail of 2026-11-17):
  `caps.tone` and `tone {seconds}` (0 stops; Aether's `tune {duration_s}`); the Aether adapter's
  `caps.bandwidths` is `capabilities.bandwidths_hz`, and a call in a bandwidth not running moves
  the whole station (`status`, `bandwidth.set`, `connect` with `keep_bandwidth`), putting back the
  `host_hz` it kept when the call or link ends or the host leaves. The panel tunes as the operator
  picks a channel (`/api/tune`, `session::tune` over a connection with `hello` alone,
  `Modem::reach`), keys the tone (`/api/tone`), and leaves the radio there after the call
  (`Options::tune_back` false; the command line's `--dial` still goes back); a station call
  carries its **Dial, MHz** and **Bandwidth**, and a gateway call its channel's bandwidth (D50:
  `session::call_bandwidth`, from the page or `Store::bandwidth_of`; left out, and said, when
  the modem cannot be asked for it, never an FM channel's width; a link that comes up at
  another bandwidth is said). A station call a gateway answers (no key 13 or 15 in
  `WELCOME`) is `Event::NotAStation`, said in plain words, its `ERROR` carrying `NOT_A_STATION`;
  the gateway's monitor logs a caller's `ERROR`. A gateway whose scan ends asks where the radio
  stays (`Modem::stay_asked`: RP-4 says the end before the dial) and updates its record to only
  what it listens on (`Store::scan_left`; `record.json` keeps all the operator's channels in
  `record` and what was sent in `sent`).
  `adapters/aether` (`radiopost-aether`, a member of the core workspace) is RP-4 §9.1: each host
  its own WebSocket to Aether's control API and its callsigns a claim there (Aether's ADR-0106);
  `bridge` is the sans-IO mapping, tested row by row against a stand-in and with `rpmi-lines`.
  `tests/aetherd.rs` runs real daemons (`AETHERD=<aetherd> cargo test -p radiopost-aether --test
  aetherd -- --ignored`): session-03 crosses two `aetherd` joined by `[sim]` byte for byte, and two
  hosts share one station. Build an `aetherd` from a worktree of `KK4ODA/aether-hf` (`cargo build
  --release -p aetherd`, which needs `libasound2-dev`). Writing it settled five details of §9.1
  (RP-4 0.4.1). `clippy.toml` is at the repository's root, so every crate finds it. CI's clippy is
  the newest stable (1.99 added `assert_is_empty`): run `rustup update stable` before linting.
  **Aether on another computer** (RP-4 1.11.1 §9.1, 2026-12-05; asked for by an operator whose radio
  and Pi are in a barn): Aether binds off loopback only with `[control] token` and asks another
  computer for `Authorization: Bearer <token>`. `radiopost_aether::tokens` keeps the token in
  `aether-tokens.json` (0600) by host and port, never in the address, which the gateway's page
  shows in large type and the logs carry; each program names the folder at its start beside its
  log (`tokens::keep_in`: the client's first home, the gateway's folder; the shells too). The
  adapter reads it at each WebSocket it opens, and says a 401 as `no-modem` naming the token
  (`Unreached`, `Bridge::without_modem_because`); the client then says `the modem at … cannot be
  reached: <the adapter's text>`. The client's **Token** under **Modem** (`/api/modem {token}`,
  answered `token` true, false, or null for no box), the gateway's in Setup (the state's `token`),
  `radiopost token ADDR` and `radiopost-gateway modem --token ADDR` (the token from standard
  input), the standalone adapter's `--tokens DIR`. Aether's own panel cannot send a token from a
  browser, so it is still reached at the radio's computer or through an SSH tunnel.
  `app/client` (`radiopost-client`, the `radiopost` program, a member of the core workspace) is
  the client: home directory store, composing (NFC, LF), and `session::call`/`answer` over any
  RPMI adapter; `rpmi-loopback` serves the simulated channel for running two clients by hand. A
  modem given as `ws://…` is Aether's control API: the client runs the Aether adapter in-process.
  While the panel runs, `presence.rs` holds one more connection to that adapter with `hello` alone
  (RP-4 0.7.0 §3), which the bridge passes on as Aether's `hello {app}` (its ADR-0114), so Aether's
  header names the app between calls. No callsigns on it: under Aether's ADR-0108 any claim speaks
  for the station. The page tells the panel its modem (`POST /api/modem`); only `ws://` and only a
  shared Aether get the connection, never in conformance mode; retries every 5 s, logged once.
  **The stations heard** (W59, D51, `docs/design/07-p2p-stations.md`, RP-4 1.7.0 §4.4): an adapter
  with `caps.heard` sends `heard` and answers `stations` (Aether's `heard` events and `heard.list`;
  Mercury's CQ frames; VARA's `CQFRAME` left off until read in its published commands), and
  `rpmi-lines.json` marks a case refused only for want of a cap with `unless`. The client keeps
  them by callsign and band for seven days (`stations.rs`, `stations.json` in the first home),
  fed by every connection (`presence::Carrier::sighted`, `Modem::sighted`), and `/api/stations`
  is **Call**'s list in P2P: grouped by where each was heard against the radio's dial, listed
  gateways' callsigns left out, with *P2P worked* from the call records. Its own callsigns stay
  in (D53, 2026-11-29): a modem never reports its own frames, so one heard is the operator's
  other station (the home client beaconing as KK4ODA, the mobile's first callsign too). `/api/state`'s
  `stations_changed` (`Stations::changes`) moves at each sighting that changes a line, and the
  page reads the list again then (it had read it every 15 s: Aether's list showed a beacon at
  once, RadioPost's up to 15 s later); a new station in the open list joins its group. `rpmi::position` is a
  beacon's position and the Maidenhead squares, worked as the reference works them.
  **Beacons** (W59 Phase 3, RP-4 1.8.0): `beacon` takes `modem_position` false (the operator's
  What a beacon went as (RP-4 1.9.0): `beacon-sent` and `heard` carry `form` (the modem's words, Aether's `rung 0, tone-24`) and `width_hz` (400 on Aether's tone floor at either bandwidth), which the Aether adapter takes from Aether 0.2.0-beta.184's `beacon-sent` and, for a heard beacon, from `capabilities.modes` by the entry's `mode`; the client keeps them (`beacons::Ended`, `Outcome.form`, `Seen.beacon_form`), the page shows *Beacon sent · rung 0 · 400 Hz* beside **Beacon** for 15 s and a heard beacon as *beacon (rung 0, 400 Hz) · runs 2300 Hz*: the listening station's 2300 Hz had been read as its beacon's width.
  **None**: Aether is then given `position: null`; with no position in use and not that, Aether
  adds its Setup grid square, its ADR-0142). The Aether adapter maps `beacon` and `beacon-sent`
  onto Aether's ADR-0139 with references of its own (`beacon_refs`), from `capabilities.beacon`;
  Mercury's adapter sends `CQFRAME <as> <bw>` once `BUSY OFF` and nothing of the station's is up,
  reported on its `PENDING`/`CANCELPENDING` bracket (`caps.beacon` only with `BUSYDETECT ON`).
  The client's `beacons.rs` keeps `beacon.json` (interval, *Only while listening*, the position's
  precision) and one beacon asked for (`ask_now`, `due`, `went`; a square's centre goes as the
  square at most, `position_sent`); `/api/beacon` sends one now (the listening connection carries
  it, `session::Carried`; idle, `session::beacon` on a connection of its own, activity
  `beaconing`) and sets the settings; `/api/state` carries `beacon`. Repeating (Phase 4):
  **Beacon**'s left part is a latch (`{repeat: true}`), `Beacons::tick` asks for one an interval
  (plus 0–60 s) after the callsign was last on the air (`on_air`, told by the panel's
  `keep_beaconing` every 2 s while a call or session runs), holds while busy, while not listening
  with *Only while listening*, and while Aether repeats its own (`Where::beaconing` from
  `status.beaconing`), stops after four hours or a `refused`; a scheduled beacon goes on a
  scanning gateway's dials in turn (`due(now, scanning)`). Phase 5: `Stations` keeps favourites
  (`pin`, `stations.json`'s `pinned`, first in their group) and marks one heard again after
  `QUIET_S` (3 h) unheard (`heard_again`, `/api/state`, the page's `favourite` sound, none by
  default); `position_of` lets `/api/p2p-chance` predict where a station's beacon said it is when
  no gateway is listed (`station` in its answer); `latest` marks a gateway heard in the gateway
  list (`heard`); the page's details popover (right click, Shift+F10) and **Show on the map**
  (`#heard-map-panel`, a `WorldMap` with the stations as reports, `CLOSE_MAP`, **Fit**, **+**
  and **−**; the details' own **Show on the map** puts that station in the middle, picked, 2°
  across, by `WorldMap.centre`). The Gateways map keeps the defaults (Fit 20°, zoom to 4°).
  **Listen for P2P** latches (W15, the 40 m sessions of 2026-11-18): `session::keep_listening`
  keeps one connection, its claims and `listen` on across sessions (Aether ends a claim with its
  connection, so closing it after each session had stopped the answering), opens a failed one
  again, tries a modem that is away every 5 s, and opens the home afresh at each call; the panel's
  `Activity.listen` is the switch and `held` why it cannot listen. `answer` (the command line's
  `listen`) still answers one call. Tested in `tests/listening.rs`. When the program starts the
  page asks once whether to listen (asked for 2026-11-20, built 2026-12-07): the panel's `asked`
  keeps the question open once a run (`ask_listen` in `/api/state`; closed by `POST /api/asked` or
  `take_station`, so a reload does not ask again), the page asks only with a credential, and
  listens after the start-up tune's first try (`startTuned`) and once a renewal, an alert or a
  beacon has ended (the Listen button's own request, `startListening`, with the P2P dial);
  `ask_listen` false in `notify.json` (Setup's *When RadioPost starts*) turns it off.
  **P2P made plain** (D47, RP-4 1.6.0, 2026-11-24): the Aether adapter asks `bandwidth.set {hz:
  widest, listening: true}` while its host listens (Aether 0.2.0-beta.174 holds it per connection,
  below an external program's own, and drops it with the connection; `listen_wide` from
  `status.bandwidth.listening`), and puts back that request, not `host_hz`, after a call. RPMI
  `status` carries the station's `dial_hz`, `answers` and `scanning`, read from Aether's `status`
  (`Event::Status`, `session::Where`). **Listen for P2P** sends the P2P dial typed (`/api/listen
  {dial_hz}`): `tune_to_listen` tunes there unless the station scans; `wait_for_call` asks
  `status` every `WHERE_EVERY` (30 s) and follows `dial` events, and `Listening::Waiting(Where)`
  fills the page's `#listen-at` line. A P2P call to a listed gateway's own callsign is not placed
  (`Store::gateway_named`, `not_a_station`; the panel answers `{not_a_station}` and the page's
  toast offers the base callsign). `GET /api/p2p-chance` predicts the P2P dial at the site of the
  gateway listed under the station's base (`#p2p-chance`).
  Several callsigns (W46, W7; the author's decisions 2026-11-13): each a home of its own, the first
  the home as before and the others in `callsigns/<n>` under it, `chosen` naming the one in use
  (`callsigns.rs`); the panel opens the chosen home at each request and changes it only while idle,
  under the activity's lock; `--as` on the command line; one device key copied to each home added;
  the address list and the log stay in the first home; the open window renews every credential.
  Groups (W2) are `groups.json` beside `addresses.json` (a file of its own, so an older client
  leaves them alone); `contacts.rs` reads vCard and CSV exports for `addresses::import`.
  Separate accounts only: one account under two callsigns would split its mail between homes.
  *Listen* answers calls to any of them (W46, 2026-11-15): `Options::also` holds the other homes,
  every callsign is claimed, and the home whose callsign was called (the link's `local`) carries it.
  `core/testservice` (`radiopost-test-service`, wishlist W43, `docs/user/test-service.md`) is the
  public test service: a test post office (the core's own, in its directory, published nowhere in
  DNS) giving codes for any callsign, RPTEST-1 (the gateway engine, upstream `upstream::served`
  to that post office in-process) and RPTEST-2 (the station engine) answering calls through an
  in-process TCP adapter, and a report per session (`report`: four checks and every PDU decoded)
  on its page. One session at a time. Shipped in the tools archive; the author hosts it.
  `core/issuer` (`radiopost-issue`) makes a post office key and issues credentials for on-air
  tests before Phase 2's post office; the vectors' keys never go on the air.
  `core/tester` (`radiopost-tester`) is the conformance tester's first half: it plays a gateway or
  a station against a client through its own RPMI adapter (`rpmi::tcp::Server::attach`, a host in
  the adapter's process), scripted from RP-3's tables with the core encodings and none of the
  session engines, and drives the program by a driver file (`drivers/radiopost.json`; the
  client's `conformance --adapter` mode). `app/client/tests/conformance.rs` runs C-01 to C-08 in
  CI; C-11 takes five minutes (`--slow`). `tools/tester/plant.py` builds the client with one fault
  a test and shows each test failing. Writing it found that RP-3 §2 never said what a frame over
  `max_pdu` gets (`too-large`, RP-3 0.10.0), and that a station called answers the caller's last
  turn with a `RECEIPT` alone (session-03), so a turn ends on a `RECEIPT` that covers what was
  sent, not only on `DONE` or `REQUEST`. Its `adapter` command runs A-01 to A-04 against any
  adapter (`--at`, a second instance `--far`, `--reach` the far host's name in `connect`), with
  waits long enough for a radio: they pass on the loopback, the TCP adapter and the Aether adapter
  over two `aetherd` joined by `[sim]` (minutes there). Running them over Aether found that a host
  leaving mid-session left the Aether session up, the station busy for everyone until Aether's link
  timeout: RP-4 0.5.0 §1.1 now has a leaving host's call and links ended as `abort` would
  (`Bridge::host_left`), and A-02 checks it.
  `adapters/mercury` (`radiopost-mercury`) is RP-4 §9.6, written from Mercury's `docs/TNC.md`
  and its source (Rhizomatica's, GPL-3.0; the adapter talks to it over TCP only): one host at a
  time, since Mercury gives its control port to the newest program; `LISTEN OFF` held until
  nothing of the host's is up, since Mercury's ends a session unsaid; no `CONNECT` for a second
  after a command a stray `DISCONNECTED` may answer; `delivered` from `BUFFER`. `tests/common` is
  a stand-in for two Mercury modems that logs misuse; `tests/mercury.rs` runs two real ones
  (`MERCURY=<mercury> … --ignored`, Mercury built with `make HAVE_HAMLIB=0`, which needs
  `libasound2-dev libpulse-dev`): A-01 to A-04 pass on Mercury 1.9.23 in about five and a half
  minutes. They pass on 1.9.27 too (2026-12-05, 407 s), which connects on the air only to 1.9.27
  (RP-4 1.11.2 §9.6: 1.9.20–1.9.24, 1.9.25–1.9.26 and 1.9.27 are three groups; Mercury's `VERSION`
  names VARA, so the adapter cannot tell them apart). Its pipes carry audio at the air's pace, a 20 ms block at a time, silence when nobody
  sends, and drop what the receiver does not take, as Mercury's own channel bridge does: passed
  on at once, a CALL is answered while the caller is still keyed, and no call connects. Writing
  the adapter found that Mercury does not identify the station: the called station's callsign
  goes on the air only as a CRC. So the adapter sends `CQFRAME <callsign>` after each session
  (the author's decision, 2026-11-12): the station called first, the caller 0.7 s after it hears
  it (a frame decodes before its sender unkeys, found on the real modem; RP-4 0.6.6); a `connect`
  waits for it, so its `ok` comes at once. The stand-in keeps the IDs it heard, decodes a CQ frame
  before its sender unkeys, and logs two transmissions at once.
  `adapters/vara` (`radiopost-vara`, `--fm` for VARA FM) is RP-4 §9.2: the same bridge and server
  speaking VARA's published commands (`bridge::Dialect`, `serve::listen_speaking`). `hello` asks
  `CHAT OFF` (`BUSYDETECT` is Mercury's alone); callsigns keep to VARA's published grammar
  (`vara_fault`); no `delivered` (VARA's `BUFFER` counts what is not yet sent); no `CQFRAME`.
  Its tests run on Mercury's stand-in in its VARA mode (`Air::vara`, reached by `#[path]`). VARA
  is never run: only its published commands are used.
  `--data2g` is Data2G 1.x (RP-4 1.10.0 §9.7, modem name `data2g`, RP-0 1.7.0 §9.4; the author's
  ask, 2026-12-05): `Dialect::Data2G`, read from Data2G's `docs/arq.md` §9 (Artistic-2.0; its
  repository, `arodland/Data2G`, only read). `hello` asks `DATA2G ON` (VARA and Mercury say
  `WRONG`), then `CHAT OFF` and `VERSION` (`VERSION Data2G 1.0.0-beta1`, no `OK`: `modem`).
  `BUFFER` is the unacknowledged count, so `delivered`; `DISCONNECTED <reason>` gives the end
  (`data2g_link_end`, `data2g_call_end`, `failed`'s `heard`); `SN` asked every 10 s of a link;
  `CQFRAME` for beacons and heard, a beacon known by `PTT ON`/`OFF`; `BW1200`; callsigns of 1–10
  with `/` (`data2g_fault`). Data2G identifies itself (an ID frame 2.5 s after a session): a call or
  beacon waits for its `PTT OFF`, 15 s at most (`DATA2G_ID_MS`), since a call placed at the close
  went first and the ID keyed over its answer. Its `ABORT` sends nothing, so a link's `abort` and a
  host leaving are `CLEANTXBUFFER` + `DISCONNECT` (`close_now`), `ABORT` after a minute unanswered.
  `tests/data2g.rs` is sans-IO; `tests/data2g_host.rs` runs two real `data2g-host` joined by
  `--audio-io pipe:IN,OUT` (raw float32 8 kHz, exact zeros while unkeyed) through A-01 to A-04
  (`DATA2G=<data2g-host> … --ignored`; build its `native/` with Qt 6, `-DDATA2G_BUILD_RIG=OFF
  -DDATA2G_BUILD_QTAUDIO=OFF -DDATA2G_BUILD_GUI=OFF`, `ninja data2g-host`); A-02 took 77 s.
  `gateway/tests/data2g.rs` (ignored, the same `DATA2G`) runs a gateway on Data2G alone (**Modem**
  the adapter's `host:port`, `operator_checks_rules`) and on two loopbacks and Data2G, a client
  calling over a second Data2G each time: mail both ways, the two in 49.5 s.
  `adapters/packet` (`radiopost-packet`) is RP-4 §9.4 on a TNC's AGWPE port (default 8000; Dire
  Wolf's `server.c` read for what the API leaves open): `frame` (the 36-byte header), `bridge`
  (callsigns registered with `X` only while the host listens, or for a call's own callsign; `D`
  256 bytes at most, 7 ahead, paced by `Y` every 0.5 s; `disconnect` sends `d` once `Y` is 0, since
  AGWPE's `d` drops what the TNC holds; no `delivered`), `serve`. One host at a time: the shared
  lobby is `rpmi::lobby` (Mercury and VARA use it too). `tests/common` is a stand-in for two TNCs.
  `adapters/ardop` (`radiopost-ardop`) is RP-4 §9.3, checked against ardopcf's *TCP Host Interface
  Commands* and source (MIT; command port 8515 by default, as Aether's): replies are echoes of the
  command (`MYCALL now …`) or `FAULT`, matched in order; `MYAUX -` clears the aux list by a
  `FAULT`; data blocks have a 2-byte big-endian length (and a 3-letter tag from the TNC); `ABORT`
  says nothing more, so the bridge reports the end. Served by Mercury's `serve::listen_tnc`, generic
  over `TncBridge` (`host_line`, `modem_line`, `modem_data`, …) with a `Kind` naming the modem.
  `adapters/tcp` (`radiopost-tcp`) is RP-4 §9.5: links to other TCP adapters opened with one line
  each way (`RPTCP 1 <as> <called>`, `OK <callsign>` or `NO <code>`), TLS on the Internet with
  rustls and ring (a self-signed certificate made on first use, pinned by SHA-256 fingerprint, or
  the web's roots), plain TCP with `--plain` on an amateur mesh, which is on the air (RP-4 0.5.0:
  §9.5 and the design had put TLS on AREDN). One host, one link; for an Internet rehearsal before
  the air (`docs/user/on-air-tests.md` §3).
  `adapters/builtin` (`radiopost-builtin`, D56, 2026-12-06; the author: "the tools should be updated
  automatically with each RadioPost update") runs a modem's adapter inside the program: an address
  `<RP-0 §9.4 name>://host:port` (`mercury`, `data2g`, `vara-hf`, `vara-fm`, `ardop`, `ax25` with
  `/N` the TNC's radio port) or `ws://` (Aether) starts it once on a loopback port
  (`adapter_for`, keyed by `Builtin`), and the gateway's and client's `adapter_for` go through it;
  Setup's **Modem** and **More modems**, `/api/modem`, `init` and `modem --add` refuse a name it does
  not run (`Builtin::of`). An Aether on this computer that names an RPMI port in `status.rpmi` (its
  ADR-0153, 0.3.0-beta.6: control port + 85, loopback) is reached there with no adapter
  (`builtin::native`: a one-shot `POST /v1/status` at each `adapter_for`, never cached; the log
  offered by `share.include`); older or remote Aethers go through the adapter as before. A bare `host:port` is still an adapter program's. Two programs on one
  computer that share a Mercury or a Data2G need one adapter program: an adapter in each takes the
  modem from the other. `gateway/tests/builtin.rs` carries mail between a gateway and a client over
  two stand-in Mercurys (`#[path]` to `adapters/mercury/tests/common`), both by `mercury://`.
  `core/postoffice` (`radiopost-postoffice`, program `radiopost-po`) is Phase 2's post office: a
  port of `rpref/po.py` that answers every exchange of `api-exchanges`, `api-account` and `direct`
  exactly (its randomness comes through `Draw`, so the vectors' `stream` replays tokens and session
  IDs; each vector's setup in `tests/vectors.rs` mirrors `make.py`'s), its signed documents
  (`radiopost::jws`, replayed against `jws.json`), and the service: plain HTTP behind an HTTPS
  front, an operator's port on loopback (`code`, `deliver`, `revoke`, `outgoing`, `status`), state
  in `state.json` written whole after each request. Mail it accepts for other domains waits in
  `outgoing` for RP-6's email out. `radiopost::base64url` is RP-0 §4.2's encoding.
  Other post offices (RP-1 §7.5, D38): `postoffice/src/known.rs` fetches each post office the
  operators accepted (its DNS records, by `radiopost_api::records_signed` with DNSSEC's `AD`; its
  info document and revocation list) at start and every six hours; `assemble` checks them with no
  I/O, and `PostOffice::trust` lays what was fetched over the keys typed in `config.json`'s `known`
  (`know --public`, still the tester's way). Until then other post offices' revocation lists were
  never read. Domains met at the door, in mail sent out, on a refused credential
  (`PostOffice::take_met`) and in known post offices' lists are looked up on its thread and kept
  as `seen` when `radiopost::dns::meets` says so (replayed against `dns.json`'s `office_cases`);
  the desk's *Post offices* tab and `radiopost-po post-offices` accept, block and forget them, and
  a settings change rebuilds the trust at once. `tests/known.rs` runs two post offices in one
  process. Gateway lists across post offices (RP-5 §4.4, D36): `radiopost::gateway_list` is the
  rule with no I/O (`entries` of a `/post-offices`, `by_api`, `verify_list`, `merge`), replayed
  against `gateway-lists.json` (`rpref/po.py`'s `gateway_list`); the client's `online::gateways`
  fetches the home's list and each known post office's, keeps the last checked list of each in
  `gateway_list.lists`, and tags each record with its `post_office`; `tests/gateway_lists.rs`
  runs five post offices. Copies placed ahead across post offices (RP-5 0.16.0 §5.8, RP-7 0.9.0,
  D37), the post office's side: `PostOffice::record_of` finds a usual gateway's record in its own
  registry or in `State::listed` (each known post office's checked list, fetched by
  `known::refresh_list` with the keys held for it, fetched or typed) through `gateway_list::merge`;
  `/copies` answers `placing`, serves a gateway's items only to a credential from the post office
  that listed it (a stray poll gets `c_0`, uncounted), and takes acknowledgements (`acked`); a
  poll answered `placing` false is not counted for RP-7 §4.1. Replayed against `api-exchanges`'s
  case of copies at N1CALL-10 (its `setup`); `forwarding.json` now takes N1CALL-10's record from
  hampost.org's list, as its hampost.org credential requires, and has a `placing` story;
  `tests/copies.rs` runs two post offices. The gateway's side (which post offices it polls) waits
  for Phase 3's copies (W27): gateways do not poll yet.
  RP-6 is `postoffice/src/mail.rs` (the port of `rpref/mail.py`, MIME by Stalwart's `mail-parser`
  0.11: the newest needs Rust 1.98, over the workspace's 1.85) and `email.rs` (the door as an MTA
  hook, read in Stalwart's shape and the MTA Hooks draft's, `ietf.org/archive/id/draft-degennaro-mta-hooks-01.txt`;
  outgoing mail by `lettre`, which fails a whole transaction on one refused recipient, so a refused
  group is tried one by one). `mail-parser` strips a `Message-ID`'s angle brackets; the post office
  keeps them. `docs/user/post-office.md` is the operator's guide, written before the server.
  Station-to-station mail moves to `sent` and its RP-5 §6.6 report is kept (D30; the panel's
  **Send session reports** sends what waits), from the proofs
  the engines now keep (`Client::proofs`, `Called::proofs`); the replay test matches session-03
  byte for byte and `direct.json`'s two reports. The engines report their own refusals
  (`Event::Refused`), found by running two clients that trusted no post office.
  `core/gateway` (`radiopost-gateway`) is Phase 2's gateway, online: the engine is
  `radiopost::session::gateway` (sans-IO but for an `Upstream` it calls in line; `tests/session01.rs`
  has it write session-01's and session-02's gateway sides byte for byte against the real post
  office in-process), `upstream::Http` logs in with the gateway's credential (ureq, again on a 401),
  `station` answers calls on an RPMI modem and finds post offices in `gateway.json` or by DNS over
  HTTPS (RP-1 §7.1, `radiopost::dns`), `operator::register` registers it from the operator's client
  home (RP-5 §6.4). Registration and its withdrawal (W54, RP-5 1.2.0 §6.4 and §7.7; a tester's
  gateway registered with radiopost.org by mistake, 2026-11-18): the operator chooses the client's
  account (`operator::accounts` reads the client's W46 layout, `account` finds one; Setup's
  **Account**, `register --account`); one post office at a time, so registering at another domain
  while registered is refused; `record.json` keeps the account, home and base URL, and after
  `operator::unregister` (Setup's **Unregister**, `unregister`; refused while records wait to be
  reported) only the record, which fills the form; a `404` reads the list (unchecked) before it
  forgets. The post office's `PostOffice::withdraw_gateway` drops the record, revokes every
  gateway credential issued for the callsign and drops its items and forward items, for the
  record's operator (`DELETE /gateways/{c}`), its operators (`DELETE /office/gateways/{c}`, the
  desk's **Gateways** tab over the desk's own `GET /office/gateways`, `registrations`) and the
  operator's port (`radiopost-po gateways`, `unregister --callsign`). `tests/online.rs` is the whole path: client → loopback adapter → gateway program
  → post office service over HTTP. A post office's base URL is what the gateway signs at login and
  registration, so a test's post office takes the URL of the port it listens on.
  The tester's Phase 2 roles: `gateway` (it plays the caller through the test adapter, with
  `office`'s test post office behind — the core's own post office on the test key — and a test DNS
  zone served as DNS over HTTPS; conformance mode is *given* the test post office's URL, since it
  is plain HTTP and RP-1 §7.1 ignores such a record) and `postoffice` (it starts the post office
  from its driver for each test and plays users, a gateway, a `hampost.org` user and the mail
  server: the door called in Stalwart's shape with verdicts in `serverHeaders`, `mailserver`'s
  stand-in SMTP). Writing them found the gateway's session loop handing the engine the last event
  again at each quiet read (fixed: `event.take()`), and enrollment codes used at a refused attempt
  (RP-5 0.12.1). The loopback channel drops what is in flight when a link breaks: a test that
  breaks a link after sending waits for it to cross.
  Setting up the pilot's server (Stalwart 1.1, RP-6 0.5.0) found three things about the door:
  1.1 gives each hook header value with its line ending; it gives hooks no verdicts, so the door
  checks SPF, DKIM and DMARC itself (`postoffice/src/auth.rs`, `mail-auth` 0.13, the last series
  on mail-parser 0.11; its tests fill the lookup cache and build with `mail-auth`'s `test`
  feature, which makes any other name NXDOMAIN and a name with `_dns_error.` fail for now); and
  the door had refused `postmaster@`. Stalwart's `authenticated_as` is the account's name, the
  full address there though the service signs in as `radiopost`: Must Match Sender's rule names
  both. Verdicts are never read from the message's own
  `Authentication-Results`. `radiopost-po check` (`postoffice/src/check.rs`) looks at a post
  office from outside: DNS (`radiopost_api::query`, any record type by DNS over HTTPS), reverse
  DNS, `info` over HTTPS, the door with its token, the mail settings at `autoconfig.<domain>`
  (`check::autoconfig`: IMAP 993 and SMTP 465 at the mail host, a note otherwise; the installer's
  Caddyfile passes Stalwart's file on there since 2026-12-05, when a user's Thunderbird sent
  through 993), and the submission port signed in to and asked for `MAIL FROM` but never sent
  to; its judgements are functions of what was found. The
  door logs each decision with addresses and a reason (`mail::rcpt_why`, `data_why`), never
  the message.
  The backup mail server (W38, `backup_mx.rs`): `radiopost-po backup-door` on a second machine
  judges with `email::first_refusal` (shared with the door) over a snapshot fetched from
  `GET /door/snapshot` (a token made by `backup-mx --add`, kept as its hash) and seals its
  verdicts in `X-RadioPost-Door` (HMAC under a key derived from the token, over the envelope
  sender, the body and the time); the door takes a seal that checks in place of its own checks.
  Held attachments by radio (RP-3 §5.6 `files`, RP-5 §5.3, RP-6 §2.5): the client asks by serial
  and `ref` (`radiopost attachments`, kept in `state.json` until a gateway's `DONE` answers the
  `REQUEST`), the gateway passes them to the post office and says how it went in a `NOTICE`, and
  the post office puts them in new messages from `postmaster@` for the next call. A serial is
  asked for whether its message was picked up or not: the vector's three sessions are what catch
  the narrower rule. `gateway/tests/online.rs` carries it end to end, from an email at the door.
  RadioPost Gateway (`app/gateway`, the author's choice: its own app and installer): the gateway
  answers on a thread of its own (`runner`), its state in `monitor` (sessions in `sessions.json`,
  the log, the post offices' logins every ten minutes), its panel in `panel.rs` with the page in
  `app/gateway/ui` (port 8621; `radiopost-gateway panel` serves it headless), and the window in
  `app/gateway/src-tauri` (`radiopost-gateway-app`, its own lockfile, CI's `app · gateway` job).
  `station::run` waits for a modem that is away and stops when asked; `serve` is `run` with no one
  to ask. Several modems (W26): `Settings.more_modems` (Setup's **More modems**, `modem --add`), each
  opened by `Others` beside the first and read between sessions with a short wait; one session at
  a time, the other modems held (`listen` off) while one carries a session or a partner call, and a
  link one of them brought up meanwhile aborted at release (`Modem::hold`, `release`). Partner calls
  go on the first modem. `tests/several_modems.rs` taps two loopback channels' adapters to see the
  `listen`s. The registration's channels name their modem (the panel's `MODEMS`). A gateway's credential names the gateway as its operator (RP-5 §6.4) and lasts 90 days:
  registering again issues another, the earlier ones valid until they expire. The desk's
  **Accounts** shows an account's credentials one line a device key (`byDevice` in app.js, with
  how many), since **Revoke** (`/office/revoke`) takes every credential of a key. `tests/common` holds the gateway tests' post office and clients.
  Callers refused (W24): `refused.rs`, `refused.json` beside the settings and read at each call
  (the settings are held while it answers; a refusal is wanted at once), handed to the engine as
  `GatewayConfig::refused`; `session::gateway::refused_caller` is the rule (an address whatever its
  case, a callsign without an SSID every SSID of it), checked at `HELLO` and again on the
  credential, answered `refused-by-policy` with a text, and `Note::Refused` marks the session.
  Local delivery while cut off (W31, RP-7 §4.4): `Store::copies_seen` (when a copy last arrived
  for each address) names the local users (`session::gateway::is_local`, `local_recipients`, a
  copy in the last 30 days); `offline.rs` keeps a message naming one in `Store::local`, lists it
  with serial 0 and the flag `local` after the copies of each priority, serves it by content ID
  (`Upstream::fetch_local`) and keeps its pickup in the user's record (`picked_up_local`,
  `Record::local_pickups`, reported only when there are some); what was kept goes once the
  sender's record is reported. The engines: the gateway's reads `REQUEST` key 4; the client's
  `Chooser` returns content IDs (`client::by_serials` for the old callers) and asks for local
  mail under key 4. `session-05` replays both sides (`radiopost/tests/sessions.rs`,
  `gateway/tests/session05.rs`, the cut-off `NOTICE` text given by `Offline::with_notice`); C-10,
  G-06 and P-05's local pickups; `plant.py` takes a second fault for a test as `"P-05 local"`.
  Forwarding between gateways (W30 stage 3, RP-7 §2 to §4.3): `radiopost::forwarding` has the
  records (`Proof`, `record_id`, `check_proof`) and placements (`Placed`, `check_placement`,
  replayed against `forwarding.json`'s cases). The caller is `Client::forwarding(Forwarding)`
  (role 1, `PROOF`s before the messages, a credential whole once then by hash, `Event::Placed`
  for a forward item whose placement checks, `Event::Records` for `RECEIPT` key 4); the partner is
  `Gateway::with_partner(Partners)`, whose `Upstream` is the partner's own store (`placement`,
  `trust`, `take_records`; the engine checks each `PROOF` and each message against the records
  taken). A record one of whose messages failed is not taken, and its other messages are listed
  failed with that code (RP-7 0.10.1), or the caller would wait for their receipt. In the gateway
  program: `forward.rs` (`Partner`, `outbox`, `Outcome::apply`), `Settings.partners` (a gateway
  answers forwarding calls from its partners only), `Store.partners` (cursor, the credentials a
  partner holds, its last `online`), `Record.path` (reported with it; RP-5 §5.6 has no `cursor`,
  so a report sends none), forwarding serials given per cut-off gateway as forward items arrive;
  `station::forward` runs between sessions when the monitor asks (`request_forward`, the panel's
  *Forward now*), `forward_once` for the command line. `session-04` replays byte for byte through
  the engines (`radiopost/tests/sessions.rs`) and through each gateway's store
  (`gateway/tests/session04.rs`, N1CALL-10's reports equal to `forwarding.json`'s);
  `gateway/tests/forwarding.rs` is a cut-off gateway (restarted with an address that does not
  answer, since both gateways must sign one base URL) forwarding to its online partner, which
  reports. P-05 checks a forwarded session's path (`"P-05 path"`). Windows, the published routes
  and F-01 to F-06 are stage 5.
  Mail for a cut-off area (W30 stage 4, RP-7 §4.1 to §4.3): the post office keeps `State.routes`
  (`RadioRoute`, set on the operator's port by `radiopost-po route --via --users-at` and listed by
  `routes`), `State.cut` and `State.forwarded`. `sweep()` runs before every request and every
  arrival: a gateway counted cut off for the first time (polled with `placing` true, not for
  `CUT_OFF_S`) has the copies it never acknowledged placed as forward items at each route's
  `via`, signed with `forwarding::Placed::sign`; `deliver` places one for each arrival while it
  stays cut off; its next poll drops them at the `via`. Forwarding only the unacknowledged copies
  is RP-7 0.11.0 (the reference had forwarded only arrivals, leaving the 15 minutes before the
  cut behind); `forwarding.json`'s placing story shows it. `postoffice/tests/vectors.rs` replays
  `forwarding.json`'s post office and placing stories and `local-delivery.json`'s exactly.
  `gateway/tests/forwarding.rs`'s second test carries such mail end to end. Its cut-off gateway
  never reaches the post office after registering: restarting a gateway in one process leaves its
  old poller's last long poll in flight, which the post office rightly takes as the gateway being
  back. P-06's forward items run with `--slow` (a real 15-minute wait); the post office's driver
  has `route`. A `via` gateway polls when it holds copies or publishes windows (RP-5 §5.8,
  `Settings::polls`).
  Windows, routes and calls by itself (W30 stage 5, RP-7 §5, §6): `radiopost::forwarding` has
  `Window` (`next`, `is_open`), `segments(country)` (RP-7 §5.1's US table), `window_allowed`,
  `occupied` (Aether's audio span, or an FM channel) and `records_to` (§6.2's choice), replayed
  against `forwarding.json`'s window and partner cases. The gateway keeps its own windows in
  `Settings.windows` (`WindowSettings::refused` says why one may not be published; the `window`
  command and the panel's `/api/windows` refuse those) and registers the allowed ones in its
  record's `forwarding`. Its partners' windows come from the gateway lists of the post offices
  it trusts (`upkeep::refresh_lists`, every six hours while it has partners, kept in
  `Store.lists`, read by `Store::record_of`). The answering loop's `calls_between_sessions` runs
  `forward::Caller::due` every 5 s: only while cut off (`Station::cut_off`, a login at its own
  post office, kept 60 s), in an open window, three tries a minute apart, never while the modem
  says busy; `records_to` decides whether the call forwards the queue or only collects mail. The
  post office publishes its routes at `GET /routes`. F-01 to F-06 are in
  `core/tester/src/forwarding.rs`: the tester plays the partners, the test adapter reads the calls
  a program places (`TestAdapter::calls_to`, from `rpmi::channel::Channel::placed`) and makes the
  channel busy with two bystander stations (`TestAdapter::busy`); the gateway's driver has
  `partner`, `window`, `register` and `forward`. F-01 (7 minutes) and F-05's calls run with
  `--slow`. A test that stops `serve` right after a session waits for it to be stored (`stop`).
  `plant.py` touches every file a fault names in each copy: copied files keep their times, and
  cargo had reused an earlier fault's library. The first trial on the air has its guide,
  `docs/user/on-air-forwarding.md`.
  The client's gateway side: `online::gateways` fetches RP-5 §4.4's list, its JWS checked with the
  keys the home trusts for the user's domain (and those its signed `info` adds, RP-1 §7.2), and
  keeps it in `state.json` for when there is no Internet; `grid.rs` ranks it by distance from the
  operator's grid square. A gateway call keeps what was listed (`Store::listed`, less what came) as
  the *Waiting* folder, and serials marked there (`fetch_next`) are fetched whatever `--fetch`
  says. `gateway/tests/online.rs` drives it all through the client's panel against the real
  gateway and post office.
  Updates (D34): `core/update` (`radiopost-update`) reads the update channel's manifests
  (`client.json`, `gateway.json`, `tools.json` on the rolling `channel-beta` release, Tauri's
  updater format), compares versions (semver), checks minisign signatures as Tauri's updater does
  with the project's key (`core/update/updater.pub`; the private half is the release's secret
  `TAURI_SIGNING_PRIVATE_KEY`, never in the repository) and replaces the command-line programs
  (`radiopost-po update` and the others' `update`); `Watch` is what a panel shows, and the Tauri
  shells give it an installer (`tauri-plugin-updater`, the key and endpoints set in code). A
  `Watch` asks at start and every six hours (`EVERY`), and `check_now` when the user presses
  **Check for updates** (Setup, **Updates**; `POST /api/update/check` in both panels), on a thread
  of its own, since it takes seconds and the panel's lane for changes would wait for it (the client's
  panel runs each request on a thread of its own, those that need it in arrival order in a lane:
  `app/client/src/lanes.rs`; a request over 1 s, and a wait the page sees, go in `radiopost.log`); `status()` carries
  `checking`. Each window shows its version beside its name (`#version`, from `update.current`);
  `screens.mjs` reads the version from `core/Cargo.toml`. Only shots that show the top bar or a
  changed card are retaken: the committed shots render differently on another machine, and a
  full rerun changes every PNG. Its
  tests use a throwaway key whose private half was discarded. **One version**: `tools/release.py
  bump X` writes it in every Cargo manifest, lockfile and the guide's download link (the Tauri
  configurations take Cargo's); `check` runs in CI and in the release's preflight, which also
  refuses a tag that is not `v` + the version. A release: bump, commit, push, then the Release
  workflow with that tag; `tools/update_manifests.py` writes the manifests from the signed files,
  and `tools/announced.py` adds to the notes every change-log row of a Stable specification since
  the previous `v*` tag (RP-0 §8.4; `--self-test` in CI).
  No MSI: it takes no pre-release version, and NSIS's setup.exe updates in place.
  Renewal (W8): `radiopost::credential::RENEW_WITHIN` (30 days) and `renewal_due` are the one rule.
  The client's `renewal` module and its panel renew over the Internet when the panel starts and
  every hour, between sessions (activity `renewing`), and a gateway call asks `renew` in `HELLO`
  (`Options::renew_within`); the gateway's answering loop runs `station::Renewal` (a try every ten
  minutes on a thread of its own) and takes a renewed credential up before its next session
  (`Station::reload_credential`). Tests give them a hundred days' notice; with every try at once,
  a credential just renewed is due again.
  The operator's desk (D35, RP-5 0.14.0 §6.7 and §7, wishlist W49; 2026-11-12): applications
  and the operator endpoints are `core/postoffice/src/operator.rs`, replayed against
  `vectors/api-office.json` (the reference's `po.py` takes both; `office_post_office` sets the
  operators, which the older stories leave empty so their logins carry no `office`). The service
  adds its own under `/office/` in `desk.rs`, around `PostOffice::handle` so the replay stays exact:
  status members, outgoing, names, settings (applications, lookups, mailboxes, DKIM selectors),
  lookups, health, jobs, backups. `licences.rs` builds a sorted copy of the FCC's weekly
  `l_amat.zip` (HD, EN, AM joined; the real file of 2026-11-08: 1,606,615 callsigns in 21 s,
  170 MB, no email addresses in it) found by binary search on disk; `qrz.rs` is QRZ's XML
  interface; `evidence.rs` judges good/warn/bad; `lookups.rs` looks each new application up on a
  worker thread. Two red flags came from a probe of radiopost.org on 2026-11-18 ("Probe Name"
  asking for W1AW, written to at `probe@example.com`): a club callsign's trustee is looked up
  too, and an applicant who is neither the club (by its licence's name) nor the trustee is `bad`;
  an application's contact at an RFC 2606/6761 reserved domain is `bad`. Both are evidence, not
  refusals at `POST /applications`, so RP-5 and its vectors (which write to `example.*`) are
  untouched. `mailboxes.rs` makes the mailbox (Stalwart's JMAP `x:Domain/get` and
  `x:Account/set`; or a named program) wherever an account begins
  (`aftercare.rs`): at an approval (the welcome brings its password), with a code for an address
  that is no account yet (`/office/codes` and the operator's `/code` answer `mailbox` with the
  password, shown once), and at a postcard's enrollment (`after_enrollment`: the welcome then).
  A password never goes on the air and is never kept. `mailboxes::addresses` lists Stalwart's
  (`x:Account/get`): the desk's accounts gain `mailbox`, Health's `accounts_line` fails for an
  account without one, and **Make mailbox** (`POST /office/mailbox`, `radiopost-po mailbox`)
  makes it. Until 2026-11-18 a code made no mailbox, so Stalwart refused every email from
  outside for such an account (*550 5.1.1 Mailbox does not exist*, before the door is asked).
  **New password** (`POST /office/password`, the operator's `/password`, `radiopost-po
  password`; `mailboxes::set_password`) is for a user who lost theirs, since Stalwart has no
  reset: the account found by `emailAddress`, its credentials read, and only the `Password`'s
  `secret` changed by a JSON pointer (`credentials/<place>/secret`), so app passwords, passkeys
  and the second factor stay; a `command` way is refused. Stalwart's lists go over JMAP as
  objects keyed `"0"`, `"1"`, … and an array is refused (*invalidPatch, Invalid value for object
  property*; its `crates/registry/src/types/list.rs`, read 2026-11-18): up to 0.1.0-beta.28
  `make` sent `credentials` as an array, so every mailbox it made was refused. The API key needs
  `sysAccountUpdate` for it. The stand-in in `tests/mailboxes.rs` refuses an array and applies
  pointer updates as Stalwart does.
  `notices.rs` and `aftercare.rs` send the emails. One mailbox's second part (W36, RP-6 0.8.0 §2.6): `send_on` and
  `picked_up(…, by_radio)` queue `State::to_mailboxes` (`MailboxTask`), and `mirror.rs`, run with
  `seen.rs` every minute, imports §3.1's email into the sender's `sent`-role mailbox (uploaded to
  the session's upload path on the host the service reaches Stalwart at) and sets `$seen` on what a
  `Message-ID` finds, waiting for mail that reaches the mail server late, giving up after two days;
  tried against a stand-in only (`tests/email_service.rs`'s `mail_server`). DKIM rotation by
  hand (`dkim.rs`, the desk's `/office/dkim`, the server guide's chapter 12): Stalwart rotates only with automatic
  DNS, so the post office makes the keys (RSA 2048 by `rsa`, Ed25519 as RFC 8410's PKCS #8, both
  already in the tree through `mail-auth`; `num-bigint-dig` is optimized in debug builds so a
  test's RSA key takes milliseconds), gives them to Stalwart `pending` (`x:DkimSignature/set`),
  switches them `active` and the old `retiring` only once every record is in DNS, and `retired`
  a week later once the old records are gone; a Stalwart that makes a new key active at once has
  it destroyed again. `dkim-rotation.json` holds a rotation under way; Health reads the keys' age
  from the selectors' dates. Tried against a stand-in only (`tests/dkim.rs`). `health.rs` checks hourly and emails on change (an amber
  `Warn` sends nothing); `backups.rs` seals with ring's PBKDF2 and ChaCha20-Poly1305, and backs up
  Stalwart's `/var/lib/stalwart` and `/etc/stalwart` with Stalwart stopped (`mail_backup`, the jobs
  runner's nightly `mail-backup`; `restore_mail`; tests use a stand-in `MailServer`), and seals
  a backup to an operator's computer (`/office/backup-keys`, `seal_for`; `radiopost_api::sealing`:
  X25519, HKDF-SHA256, ChaCha20-Poly1305), which the client's `backups.rs` fetches by itself while
  its panel runs (W38); a backup is new by name, time and size, since one made again the same day
  keeps its name. `radiopost_api::Http` reads answers up to `ANSWER_LIMIT` (10 MB) unless told
  more (`reading_up_to`): ureq's own limit had made a larger download fail silently. `jobs.rs` is the fixed table a root-owned
  systemd path unit runs from `requests/new/`; `install.rs` plans a Debian set-up against a
  `Probe` (tests plan a fresh and a set-up server). The desk goes by callsign, so nobody becomes an
  operator by applying, and a code naming an operator's callsign for anyone but the asking operator
  needs `operates` (RP-5 0.15.0 §7.1; the desk's red box). The API answers each request on a thread
  of its own: the health check fetches the post office's own info document from it. The client's
  side: `online::apply`, `check_application`, `office` (a passthrough for `/office/` paths, its
  token kept by the panel), the panel's `/api/office`, `/api/office-backup` and `/api/terminal`
  (`terminal.rs`: the system's own terminal and ssh, the target checked to be user@host), and
  in `app/ui` the Post office view and Setup's *Apply for an account*. LoTW proof (W10) is not
  built: it needs the author's TQSL `.p12`, ARRL's CA certificates and a decision on legacy
  RSA-1024/SHA-1.
  `core/api` (`radiopost-api`) is RP-5 over HTTPS (login, calls, enrollment, DNS over HTTPS), shared
  by the gateway and the client; the client's `online` module uses it (enroll, renew, settings —
  `PUT` replaces them whole, so the client merges —, accept list, `report`). `app/src-tauri` has its
  own lockfile: a new dependency of the client changes it (`cargo metadata` there refreshes it).
  **Lists** (W60, D54, `docs/design/08-lists.md`, RP-5 1.9.0 §5.4, §5.8, §6.9, §7.8, RP-7 0.13.0
  §4.4; the author's ask of 2026-11-30, from DeKalb County ARES's contact plan): an address at a
  post office whose mail goes to its members, written to by its `senders` alone, kept by its
  `owners`, with `gateways` its mail is placed at for every member here as well as their usual
  ones. `postoffice/src/lists.rs` (`MailList`, `checked`, `list_expansion`, `place_lists`,
  `lists_endpoint`, `office_lists`); `State.lists`, `list_messages` (30 days, who has it),
  `list_placed` (the last `list` item at each gateway); `Waiting.picked_at`. `take` and
  `sent_direct` refuse a non-sender's message whole (`barred_list`); `deliver_here` adds the members
  (`deliver_placing` with the lists' gateways) and `send_on` sends to members elsewhere in the
  list's place; `sweep` calls `place_lists`, so a change reaches a gateway at its next poll. A list's
  address is taken (`address_taken`): no code, application or operator-port code for it.
  `radiopost-po lists`, `list --make|--remove`. The gateway keeps `list` items
  (`radiopost::session::gateway::hold_list`, `Store.mail_lists`) and `Store::take_handed_in` keeps
  a sender's list message for local members (`local_kept`) or refuses it. The client keeps the
  lists in `state.json`'s `lists` (`online::lists`, `change_list`, `list_messages`; `/api/lists`;
  `radiopost lists [who|set]`); **Reply all** leaves a kept list out (`compose::answer`'s `lists`).
  The page: Addresses' **Lists** (Refresh, the owner's form, **Who has it**), lists in **To**, the
  reader's list note and **Who has it**, `list:` levels, the desk's **Lists** tab.
  `vectors/lists.json` (story, twenty cases, eight `local` cases) is replayed by the post office,
  the core library and the gateway. **Email to a list** (D55, RP-6 1.5.0 §2.7, design §9): a list
  gets a Stalwart mailbox when made (`mailbox_for` takes a list's address; no password shown;
  `list --make`, the desk's **Lists** tab's **Mailbox** and **Make mailbox**, Health's
  `lists_line`), which keeps nothing: the hook's answer at `DATA` is `hook_taking` (Stalwart's
  `deleteRecipient`, or `discard` when only lists remain; the draft's `delete` of
  `/envelope/to/<i>`, last first), read in Stalwart's `crates/smtp/src/inbound/hooks/`. `Door.lists`
  (senders by list, `PostOffice::door_lists`, also in the backup's `Snapshot`): `RCPT TO` needs
  the envelope sender a sender, `DATA` the `From:` a sender with DMARC `pass` or DKIM for its
  domain (`list_data_why`); `submitted_why` takes `lists`, the login and the domains
  (`signed_in_as`). `email.rs`'s `file_list_email` makes one message within the smallest
  `attach_bytes` of `lists::email_reach`'s accounts, `PostOffice::list_email_arrived` delivers it
  and queues `mail::list_copy` (From: the list, the sender in `Reply-To:`, `List-Id:`, signatures
  dropped) as an `Outgoing` with `email` and `envelope_from` `postmaster@`, sent as it is
  (`send_copy`); `Outgoing::shown` keeps the copy off the desk. Vectors: `email-door.json`'s
  `lists` and `list_submissions`, `lists.json`'s `email`; `tests/list_email.rs` runs the hook.
  Not built: taking RP-6 §4's part out of a list's copy.
  Alerts (W52, RP-8 Draft, D42; the author's ask of 2026-11-18) and sounds (W51):
  `radiopost::alert` is RP-8 sans clock (a circle's key by PBKDF2-HMAC-SHA256, 600 000
  iterations, its ID and check, the frame and its 8-byte HMAC tag, `hear` in RP-8 §4's order,
  `answer`); HMAC and PBKDF2 are hand-built on `sha2` in `crypto` (RFC 4231 and RFC 7914 tests),
  and `[profile.dev.package.sha2]` is optimized so tests that make a key take a second, not
  ten. `rpref/alert.py` and `vectors/alerts.json` are its reference. The client's `alerts` keeps
  `circles.json` (each circle's key and normalised keyword, D52: the page's list says only
  `keyword_kept`, and `/api/circles {reveal}` gives one keyword when **Show** is clicked;
  `remove_circle` drops what was still to go for it), `alerts.json` (the log) and
  `notify.json` (the page's
  sound and level settings) in the first home, and `circle-reports.json`: RP-8 0.3.0's reports
  (the forms design's step 5) sent and heard, the last 200. `Alerts::report` (the panel's
  **Alerts and reports**, its folded **Send a report**) sends a form once or
  every 10, 15, 30 or 60 minutes, for four hours at most; the panel's `keep_reporting` thread
  drives `repeat_due`/`repeat_now` with the station's position. A report to one station draws
  that station's `heard` (RP-8 0.5.0, the author's decision of 2026-11-30: `Heard::answer_at_once`,
  gated by the circle's **Answer by itself**), and the sender keeps it as the report's `heard_by`
  and `heard_at`; a report to the whole circle draws none. A frame's tag is its key 7, read from
  the CBOR (`tag_of_frame`): a report's form sorts after it. The
  Reports map shows them through `reports::of_circle`, with the `heard`; every connection that holds the modem hands it
  broadcasts (`presence::Carrier::heard`): the connection between calls (`presence`, which now also
  holds a shared non-Aether adapter while circles are kept, and lets go of one that is not
  shared), and a station listening (`session::wait_for_call`, which also sends what waits). To
  send between calls `presence` takes the station from the panel (activity `alerting`, the
  carrier's `gate`) and opens a second, short connection that claims the chosen callsign and
  broadcasts; the listening one stays open (closing it to drop the claim lost a `heard` that came
  in the gap, found by CI on Linux).
  **Dials (D46, RP-8 0.2.0, RP-4 1.5.0; Aether's ADR-0129 §14, §15):** an alert goes on a dial
  (`alerts::Sending`, `Alerts::send_on`): the page offers the listed gateway channels of the base of
  **To**, ranked by `hf.chance`, then the circle's watch dial (`Kept::watch_hz`), then where the
  radio is; the connection that sends it `tune`s first (`Due::tune`). When the gateway scans that
  dial, copies go on for its `scan_s` (`Store::outlast_s`; for the whole circle the longest of any
  listed gateway on the dial), stopped by a `heard`. A broadcast heard carries its `dial_hz`
  (`Alerts::heard_on`) and every answer names it (`broadcast_on`); a heard-again alert is answered
  unless an answer to it is still to go (`answer_pending`). `presence` keeps the radio's dial
  (`Presence::dial`); the page warns when it, or the own gateway's scanned dials
  (`Store::scanned_dials_of`), miss a circle's watch dial.
  The panel's `/api/alerts`, `/api/circles`, `/api/notify`; the page plays synthesized sounds by
  Web Audio on the output chosen (`setSinkId`: the radio's sound card would put them on the air),
  and decides mail's level from `notify.json`; the Tauri shell brings the window forward when
  `Panel::alarming` turns true. `tests/alerts.rs` runs two clients' connections over a shared
  loopback. On Windows `online.rs`'s renewal test fails: a closed local port takes ~2 s to refuse
  there, past its 1.5 s; CI is Linux.
  `app/ui` is the client's panel (no build step), served with a JSON API by `radiopost panel`
  (`panel.rs`: loopback only, the `Host` checked, changes need `X-RadioPost: 1`; a session on its
  own thread, the home unchanged by the panel while it runs). An outbox message is edited in place
  (2026-11-18): `GET /api/edit` fills the composer, `/api/compose` with `edit` saves it through
  `Store::replace` (the old one's serial and place, the old message gone); `Store::edit_refusal`
  refuses one queued at a gateway or sent, `Panel::busy_editing` any while a session runs or the
  station listens. Nothing on the air changes: the edited message is a new content ID. `app/src-tauri` (`radiopost-app`, its
  own package and lockfile, outside the core workspace; CI's `app · desktop` job) is the Tauri
  window around it: the panel's server in-process on 8620 or a free port, the window on it, no IPC.
  Write pops out (2026-11-18): at 720 px and under the panel stacks in one column (`STACKED`), and
  Write, Reply, Forward and writing to an address open the composer in a window of its own, the
  same page with `?compose=` (`ALONE`: `startAlone`, `popOut`; it tells the main window what it
  put in the outbox over `BroadcastChannel("radiopost")`). In a browser a pop-up; in the shell,
  `on_new_window` makes it a window `compose-<n>` (`composer_window`), which closes and comes
  forward when its page goes to `/closed` or `/front` (a page's `close()` and `focus()` do not
  work there on every system), and which the window-state plugin keeps under `compose`, its first
  restore skipped and done from a thread (`placed`): restored inside `window.open`, the program hung.
  It needs `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev
  libayatana-appindicator3-dev`; `xvfb-run` and ImageMagick's `import` show the real window here.
  Its icons come from `tools/figures/icons.py` (`--check` compares pixels, not zlib's bytes).
  Check the panel in headless Chromium (Playwright, `NODE_PATH=$(npm root -g)`); CI checks the
  script parses as a module.
- `tools/map/` — the client's world map (the gateway selection design §16.2): `world.py` writes
  `app/ui/world.js` (Natural Earth's 1:110m land as world-atlas 2.0.2 gives it, one SVG path, rings
  across the antimeridian drawn twice, the ISC notice inside; `--check`), and `check.mjs` (CI)
  holds `app/ui/map.js`'s sun, night side, great circles and land to cases worked by hand, and
  `gridNames` at 10, 2 and 0.05° across: a square or subsquare whose corner is off the view is
  named at the view's edge, none over another, subsquares named in place of squares.
- `tools/figures/` — `style.py` (the shared drawing kit), `concept.py`, `design.py`, `icons.py`, `manual.py`, `server.py`. Standard
  library only; `ruff.toml` holds the lint settings.
- `vectors/` — the test vectors (`vectors/README.md`), **generated** by `tools/vectors/make.py`
  from `tools/vectors/rpref/` (deterministic CBOR, Ed25519 after RFC 8032, RadioPost's objects,
  RPMI adapters on a simulated channel in `rpmi.py`, JWS in `jws.py`, a post office in `po.py`,
  email in and out in `mail.py`, forwarding in `fwd.py`; standard library only, self-tested against RFC 8032 §7.1 and
  RFC 8949 Appendix A at every run).
- `docs/manual/` — **the user's manual** for the client, its post office desk and RadioPost Gateway (`manual.md`, its
  schematics in `fig/` from `tools/figures/manual.py`, its screenshots in `screens/` from
  `node tools/manual/screens.mjs`: the real panels in headless Chromium, their API answered with
  made-up data; its `readme-…` shots are the README's pictures, in `docs/images/`, since
  `build.py check` refuses a picture in the manual's folders that the manual does not use). `tools/manual/build.py` writes its contents (`toc`), checks it (`check`, CI) and
  prints it (`html`, `pdf` through Chrome; the Release workflow attaches the PDF). Its header's
  **Version** and change log follow `check_docs.py`'s rules; **Describes** is a `tools/release.py`
  site. Aether's manual (`KK4ODA/aether-hf`, `docs/manual/manual.md`) is cross-referenced, not
  repeated. **The server guide**, `docs/user/post-office.md` (2026-11-15, the author: in the
  manual's vein), is the second book `build.py` knows (`server`): step by step around
  `radiopost-po install`, its schematics in `docs/user/fig/` from `tools/figures/server.py`, the
  manual's desk screenshots, its own Version, change log and Describes; the setup by hand is its
  chapter 17. The post office's messages name the desk's place (*Settings, Mailboxes*), not a
  section number.
- **The books and the licences inside every build** (2026-11-28, the author: the manual offline,
  searchable). The release's `docs` job runs `tools/stage_docs.py`, which writes `app/docs/`
  (git-ignored): `manual.pdf`, `server-guide.pdf`, `LICENSE-MIT.txt`, `LICENSE-APACHE.txt`,
  `LICENSE-CC-BY-4.0.txt` and `THIRD-PARTY-LICENSES.txt` (`tools/third_party_licenses.py`, Aether's
  tool for three workspaces: `core/`'s every member and both shells; a crate with no licence file
  takes a same-repository, same-licence sibling's, else a held text; CI's core job fails when a
  crate has none). The build job downloads it into `app/docs`; the `--config` JSON adds it to both
  applications' resources as `docs`, and the tools archive carries it as `docs/` beside the
  programs; the release job copies the PDFs to the page under the release's names. Each panel's
  Setup has **Manual and licences** (`POST /api/doc {doc: manual|licences}`): the program opens
  the installed PDF, or the folder, with the system's viewer (`radiopost_update::docs`: the
  shells hand the resource folder to `Panel::with_docs`, a tools program looks beside itself), or
  the copy on GitHub when none is installed. No "I agree" page in the installers, by the author's
  choice: the licences ask nothing of a user.
- `tools/check_docs.py` — headers against change logs and the index, relative links, `RP-n §x.y`
  references, SPDX lines. `.github/workflows/check.yml` runs it with ruff (pinned 0.16.9: preview
  rules), `make.py --check` and the figure generators (no diff), on Python 3.12 and 3.13, for
  pushes to `main` and pull requests. Run the same locally before pushing (CONTRIBUTING.md
  *Checks*).

## Conventions
- **The manual is part of the programs** (the author's rule, 2026-11-15). Any change to what a user
  or a gateway operator sees or sets (a window, a box, a button, a setting or its default, a
  message, a file kept) updates `docs/manual/manual.md` in the same commit: its text, its
  Version and change log, and the screenshots of a window that changed (`screens.mjs`, looked at
  before committing). Plain words, the screen's words in bold, the program's in italics. The same
  holds for the server guide (`docs/user/post-office.md`) and what an operator does on the
  server.
- **Living documents.** Every spec has a status, a version (`MAJOR.MINOR.PATCH`, RP-0 §8.2) and a
  change log. A change updates, in the same commit: the text, the version, the change log, the RP-0
  §9 registries if numbers are added, the test vectors, and the design document if a decision
  changes.
- **Test vectors are generated, never edited by hand.** A change that alters one is a spec change:
  change the reference or `make.py`, run `python tools/vectors/make.py`, and commit the files with
  the spec. `python tools/vectors/make.py --check` must pass before a push. A vector that disagrees
  with a spec is a bug in the reference. DEFLATE air forms are marked `"exact": false` (zlib
  versions differ); `--check` inflates them. The session vectors send uncompressed so they stay
  byte-exact; the post office compresses its air forms when smaller (`radiopost_postoffice::air_form`,
  RP-5 §5.3, `compress` in `config.json`), so its vector replays run with `compress: false`. RPMI messages and API bodies compare as JSON values, not text. Writing a vector is
  how a spec gap is found: the first run found five, the resumed and station-to-station sessions
  three more, the modem interface's conversations seven unwritten rules, the post office's
  exchanges most of RP-5's error behaviour and JWS's missing context rule, the email vectors that
  bounces were refused at the door and `Radio-Path` lacked its session ID, renewal that a gateway
  could not renew its own credential, forwarding the flags and the placement's checks.
- **Every case's verdict is written out** in `make.py` (`confirm`, by case name; tables for the
  RPMI conversations, the API story and the accept list), as the spec states it, so the reference
  is tested rather than trusted. Work a new case's verdict out from the spec, never copy it from
  the reference's output. When changing a reference, plant a fault in a scratch copy and check
  `make.py` stops: a check that cannot fail tests nothing.
- **Numbers are measured.** Sizes and times in the specs come from encoding the examples, not
  estimates.
- **Cross-references** are written `RP-n §x.y`; check them when sections move.
- **Plain language**: short sentences, no filler, requirement words in capitals only where they are
  requirements.
- **No read timeouts on sockets.** A connection a thread polls (a host's to its adapter, an
  adapter's to its modem, the Aether adapter's WebSocket) is read through
  `rpmi::polled::PolledStream`: on Windows a read whose `SO_RCVTIMEO` runs out can fail with os
  error 997 and lose data (Aether found it on 2026-11-12; its `core/aetherd/src/polled.rs`). End
  such a connection from another thread with its `Closer`, not a `shutdown` on a clone. A one-shot
  request that gives up at its timeout (an HTTP call) may keep one.
- **Addresses are lowercase** (the author's rule, 2026-11-24; RP-0 1.5.0 §6.2): every program
  lowercases an address where it enters (typed, imported, read from an email, a file, a code, a
  request) with `radiopost::address::lowercase` (`rp.address` in the reference, `addressOf` in
  the panels), and keys every map by it. What is signed keeps its bytes, so an older program's
  message or credential may still hold capitals: compare those with `address::same`, never
  refuse them. The post office folds mixed-case keys in `state.json` at start
  (`State::lowercase_addresses`); the client's address list and groups merge on read.
- **Explain the work to the author** (the author's rule, 2026-12-02: "I want to be educated
  about the inner workings of RadioPost"). A reply that reports a change or a finding ends with
  a short explanation in simple terms: what went wrong or was missing, which parts of RadioPost
  take part (the client, the gateway, the post office, the modem, a credential, a record) and
  what each does there, and what the change makes them do now. It assumes no knowledge of the
  code: a name from the code is explained the first time it appears, or left out. Numbers and
  facts stay exact; only the words get simpler.
- **Amateur radio rules**: nothing on the air is encrypted; every encoding is published; VARA is a
  black box — cite only its published documents (the TNC command list).
- Figures: edit the generator, run it, check the render, commit the script and the SVGs together.
- Conventional Commits. Work on a short-lived branch, fast-forward it into `main`, push both.
- **Licences** (the author's choice, 2026-11-09): specifications, documents and figures under
  CC BY 4.0 (`LICENSE-CC-BY-4.0`, stated in each spec's header table and RP-0 §8.5); code under
  MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`), each code file starting with an SPDX line.

## How to write

The author's rule for everything written here: replies, documents, code comments and commit
messages. It joins the humanizer skill's checks with the author's own habits, drawn from his
letters and reviews. The aim is plain, exact prose in which every sentence adds a fact the reader
did not have. It governs new writing; older text is changed only when it is being edited anyway.

**Lead with the answer.** The first sentence says what was found, decided or done. The evidence
follows. A long text says the verdict again at its end.

**Be exact.** A number, a name or a path does the work of an adjective: "1309 bit/s", not "fast";
"fails 2 of 8 draws", not "unreliable". Say what was not checked.

**Take a position.** One qualifier at most, and only where the evidence calls for it. No stacked
hedges, and no balancing pairs ("on the one hand ... on the other").

**Short sentences.** Most under 20 words. A run of long sentences that carry evidence ends in a
short one that carries the verdict. Use the active voice and name who acts.

**Plain words.** Prefer "is", "has" and "uses". Do not write: delve, leverage, robust (outside
statistics), comprehensive, holistic, nuanced, underscore, showcase, testament, crucial, pivotal,
seamless, key (as an adjective), landscape or navigate (figurative), "it is important to note".

**State; do not stage.** No "not X but Y" and no "not only X but also Y", unless the reader really
believed X. No one-line closer that repeats its paragraph ("That is the real win."). No
"Importantly", "Notably" or "Here's the thing". Do not answer an objection nobody raised.

**Write about the subject, not the document.** A heading names its content ("Study design and
sample totals"), never the document's own structure ("How the three parts fit together"), and
never takes the form "X, and why Y". Do not open a section by counting what follows ("Three things
to note"), narrate the reader's path ("as we saw above") or comment on your own reasoning. The
test: delete the headings, and the text must still read.

**Punctuation.** No em or en dashes between clauses: use a period, comma, colon or parentheses.
Hyphens in code, paths and ranges stay. Oxford comma. No arrows in prose. Straight quotes.

**Formatting.** Bold only for words on a screen and for labels a reader scans for, never for
emphasis. Sentence-case headings, no emoji. A list only for real items; reasons go in prose.

**Rule of three.** Three items only when there are three. Two or four are fine.

**Criticism** is aimed at a claim, a method or a result, never at a person.

**Contractions** are fine in chat and in short guides. Leave them out of specifications, the manual
and formal letters.

**In chat.** No greeting, no praise of the question, no recap of what the user said, no "I hope
this helps". Ask a question only when the work needs the answer. End on the last fact, or on the
one decision left to the user.

## Decided by the author
- The name RadioPost; the project's post office domain `radiopost.org` (registered 2026-11-09;
  its mail live since 2026-11-11: MX `po.radiopost.org`, SPF `mx`, DMARC `quarantine` with reports
  to `postmaster@`, to go to `reject` once the reports are clean; Gmail checks the RSA DKIM key
  and ignores the Ed25519 one).
- No compatibility with Winlink's programs or B2F; a new client. (2026-12-22, D58) That holds for RadioPost's
  network; a RadioPost program may also be a Winlink client, with a separate Winlink account and mailbox, so an
  operator needs one program for both systems. The Android app is first (`core/winlink`: B2F, the Winlink message
  format, lzhuf and the CMS login written here, Pat and wl2k-go read for behaviour only; over the Internet first,
  then packet). Never Pat's Winlink API key: ARSFI is asked for RadioPost's own once Internet mail works.
- (2026-11-10) RadioPost is not meant to replace Winlink. It is an environment for amateurs to
  experiment and develop their own applications on a common protocol; the documents say so
  (README, concept §1, the design's introduction) and never speak of a move from Winlink.
- (2026-12-10) RadioPost is also a second radio email network beside the one in use, a fallback
  should that network's central servers fail: the README and concept §1 say so (radiopost.org's
  About had it from the author on 2026-11-21), still never as a move from Winlink.
- Priorities for the Internet-down features: copies placed ahead, the gateway's queue, then
  forwarding by radio.
- (2026-11-14) The next stages (design §9): the pilot's mail protected first (backups off the
  server by themselves, blocking callers, one mailbox's second part, DKIM rotation), then local
  delivery (W31), then forwarding in three stages with its first trial on the air between two
  gateways on one shared channel, then the dial (W14, W40), then RP-0 to RP-6 frozen as 1.0 once
  forwarding is built, then Phase 5. *Delivered to the recipient's provider* is dropped (G5). LoTW
  enrollment (W10) is built when the author supplies a test certificate, RSA-1024 and SHA-1
  accepted for proof of licence.
- Stalwart as the post office's mail server (others possible behind JMAP/SMTP); the door answers
  its MTA hooks (D29).
- (2026-11-15) RP-0 to RP-6 are **Stable at 1.0.0** (D41), the open gaps settled first: a change an
  implementation cannot ignore now needs a new protocol version (RP-0 §8.3), and every change to
  them is announced (§8.4). RP-7 stays a Draft. Callsigns are compared by their base (D40, RP-0
  §6.1, RP-1 §6.3): a gateway's own exactly, a client's and a statement's `operator` by base.
- (2026-11-19) RadioPostKit, Georges Auberger's Swift implementation, asked 35 questions (GitHub
  issues 3 to 8; D43; RP-0 1.2.0 to RP-5 1.3.0): a client calls and answers stations; of three
  callsign parts the base is the middle one (`callsign::base`, `rp.base_callsign`); addresses
  compare without regard to ASCII case (`radiopost::address`, `rp.same_address`); two API URLs
  mean no API (`dns::api_of`); receivers check RP-2 §2's keys and types but take a message with no
  recipient; inflation to 16 MiB, past it `too-large` (`message::TOO_LARGE`); a caller that signed
  a challenge keeps that proof, and `/direct` takes it with the `HELLO` nonce (`Proofs::nonce`);
  RPMI lines are I-JSON, integers within ±(2^53−1); a list's repeated callsign counts once; the
  300 seconds of RP-3 §8 count from the last bytes (`rpmi::host::Silence`).
- (2026-11-24) P2P made plain (D47): a listener runs 2300 Hz and answers both bandwidths; Listen
  tunes to the P2P dial unless a gateway scans, and says where and how it answers; no P2P call to
  a listed gateway's callsign; a P2P call shows its band's prediction. No retry at 500 Hz.
- (2026-11-24) A gateway call goes at the bandwidth listed with the channel picked, whatever
  Aether's own says (D50): the channel's words are what the call does.
- (2026-11-21) An alert to a station whose gateway scans (D46): it goes on the gateway's channel
  predicted best, else the circle's optional watch dial, else where the radio is; copies for the
  gateway's `scan_s`, also for a circle alert when any listed gateway scans the watch dial; answers,
  late ones too, go back to the dial the alert was heard on; at a non-gateway station the operator
  keeps the radio on the watch dial, with a reminder; at a scanning station the watch dial is one
  of the gateway's channels, which the client checks.
- (2026-11-15) The forwarding trial on the air (stage 5, `docs/user/on-air-forwarding.md`) is
  deferred until later: too early in the process.
- (2026-11-12) With more than one post office: a client's gateway list read from every post
  office its own knows, the home's record winning and a callsign listed twice elsewhere ambiguous
  (D36); copies placed ahead at gateways of other post offices, served only to the credential of
  the post office that listed the gateway (D37); a post office knows another only by its
  operators' choice, finding others as mail crosses (D38).
- (2026-11-09) Rust throughout, specs and code in this repository (D27, D28); credentials and
  placements as COSE_Sign1; station-to-station mail reported to the post office over the Internet;
  radiopost.org enrolls on an LoTW certificate or the sysop's check; third-party mail flagged by the
  post office and checked by the gateway against the receiving station's country (§97.115); any
  post office found in DNS trusted, the operator deciding; the Zstandard dictionary trained only on
  a published corpus, adopted only if it beats DEFLATE by a measured margin.
