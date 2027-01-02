// SPDX-License-Identifier: MIT OR Apache-2.0
// The gateway's panel: it asks the gateway's own server (core/gateway/src/panel.rs) for what the
// gateway is doing, once a second, and sends the operator's changes with X-RadioPost: 1.

const $ = (id) => document.getElementById(id);

async function api(path, body) {
  const options = body === undefined
    ? {}
    : {method: "POST", headers: {"Content-Type": "application/json", "X-RadioPost": "1"},
       body: JSON.stringify(body)};
  const response = await fetch(`/api/${path}`, options);
  const value = await response.json();
  if (!response.ok) throw new Error(value.error || response.statusText);
  return value;
}

let toastTimer = 0;
function toast(text, bad = false) {
  const t = $("toast");
  t.textContent = text;
  t.classList.toggle("bad", bad);
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.hidden = true; }, bad ? 9000 : 5000);
}

async function act(what, body, done) {
  try {
    const answer = await api(what, body);
    if (done) done(answer);
    return answer;
  } catch (e) {
    toast(e.message, true);
    return null;
  }
}

const when = (secs) => new Date(secs * 1000)
  .toLocaleString(undefined, {dateStyle: "short", timeStyle: "short"});
const day = (secs) => new Date(secs * 1000).toLocaleDateString();

function length(from, to) {
  const s = Math.max(0, to - from);
  if (s < 60) return `${s} s`;
  return s % 60 ? `${Math.floor(s / 60)} min ${s % 60} s` : `${s / 60} min`;
}

// an error code in words: `credential-invalid` is "credential invalid"
const words = (code) => (code || "").replaceAll("-", " ");

// `lead`, then the record's detail when it has one
const more = (lead, detail) => detail ? `${lead}: ${detail}` : lead;

// a sentence the gateway kept, with a capital: "No link to N1CALL-10 in 180 seconds"
const sentence = (text) => text && text[0].toUpperCase() + text.slice(1);

// What a session's `result` says, in the table's words (the manual's section 19): its label, the
// tooltip that says more, and its colour (`ok`, `warn`, `bad`, or none for the operator's own word)
function ending(r) {
  const who = r.placed ? "the partner" : "the caller";
  const again = "What did not cross goes on the next call.";
  switch (r.result) {
    case "completed":
      return {label: "Completed", tone: "ok", title: sentence(r.detail)
        || "The caller hung up with the session done"};
    case "cut-short":
      return {label: "Cut short", tone: "warn",
        title: `A station hung up before the session was done. ${again}`};
    case "link-lost":
      return {label: "Link lost", tone: "bad",
        title: `${more("The modem lost the link", r.detail)}. ${again}`};
    case "silent":
      return {label: "Timed out", tone: "bad",
        title: "Nothing heard for 5 minutes: the gateway hung up"};
    case "refused":
      if (r.refused) {
        return {label: "Refused by you", tone: "bad",
          title: `You refuse ${r.refused} (Refused)`};
      }
      return {
        label: `Refused: ${r.detail === "refused-by-policy" ? "not a partner" : words(r.detail)}`,
        tone: "bad", title: `The gateway refused ${who}: ${r.detail}`,
      };
    case "post-office": {
      const code = r.post_office || "";
      const label = code === "post-office-unreachable" ? "Post office unreachable"
        : code === "unknown-post-office" ? "Post office not found"
        : `Post office refused: ${words(code)}`;
      return {label, tone: "bad", title: `The caller's post office: ${code}`};
    }
    case "error":
      return {label: `Error from ${r.placed ? "partner" : "caller"}: ${words(r.detail)}`,
        tone: "bad", title: `${r.remote} sent ERROR ${r.detail}`};
    case "disconnected":
      return {label: "Disconnected by you", tone: "",
        title: `You clicked Disconnect. ${again}`};
    case "aborted":
      return {label: "Aborted by you", tone: "",
        title: `${more("You clicked Abort", r.detail)}. ${again}`};
    case "call-stopped":
      return {label: "Call stopped by you", tone: "", title: "You clicked Stop calling"};
    case "stopped":
      return {label: "Gateway stopped", tone: "", title: "The gateway stopped during the session"};
    case "modem":
      return {label: "Modem error", tone: "bad",
        title: more("The connection to the modem failed", r.detail)};
    case "no-answer":
      return {label: "No answer", tone: "bad", title: sentence(r.detail) || "No link came up"};
    case "call-failed":
      return {label: "Call failed", tone: "bad", title: more("The call failed", r.detail)};
    case "ended":
      return {label: "Ended", tone: "", title: sentence(r.detail)
        || "Kept by an older version, which did not say whether the session was done"};
    default:
      return {label: sentence(r.result) || "", tone: "", title: sentence(r.detail) || ""};
  }
}

const STATES = {
  stopped: "Stopped",
  opening: "Waiting for the modem",
  listening: "Listening",
  outside: "Not answering here",
  session: "Session",
};

// RP-0 §9.7's problem names, as the status line says them
const PROBLEMS = {
  "outside-segment": "not answering: outside the segments",
  "modem-away": "a modem not answering",
  "setup-error": "a setup error",
};

let state = null;
let shownSessions = -1;
let formsFilled = false;

function show(view) {
  $("station-view").hidden = view !== "station";
  $("setup").hidden = view !== "setup";
  $("station-setup").hidden = view !== "station-setup";
}

// a newer release: said at the top, with the update or the download
function showUpdate(u, name) {
  const box = $("update");
  if (!u || !u.offer) { box.hidden = true; return; }
  box.hidden = false;
  const text = $("update-text");
  text.textContent = u.installing
    ? `Installing ${name} ${u.offer.version}: it restarts by itself.`
    : u.failed
      ? `The update to ${u.offer.version} failed: ${u.failed}`
      : `${name} ${u.offer.version} is out (this is ${u.current}).`;
  text.title = u.offer.notes || "";
  const go = $("update-go");
  go.hidden = u.installing;
  go.textContent = u.can_install ? "Update and restart" : "Download";
  go.title = u.can_install
    ? "Download it, check that the project signed it, install it and restart"
    : `Open ${u.offer.page} in your browser`;
}

// this version, in the header and the Updates card in Setup, and what the channel said when
// last asked
function showVersion(u, name) {
  $("version").textContent = u ? u.current : "";
  const said = $("updates-state");
  if (!u) return;
  const at = u.checked ? when(u.checked) : "";
  said.textContent = `This is ${name} ${u.current}. ` + (u.checking ? "Checking…"
    : !u.checked ? "Not checked yet."
    : u.error ? `Checked ${at}, but the update channel could not be reached: ${u.error}`
    : u.offer ? `Checked ${at}: ${u.offer.version} is out, at the top of the window.`
    : `Checked ${at}: this is the newest.`);
  $("updates-check").disabled = Boolean(u.checking);
}

// what the gateway last told its post office about being on the air (RP-5 §5.9)
function statusLine(settings, r) {
  const to = r && r.to ? r.to : "its post office";
  if (settings && settings.report_status === false) {
    return r && r.off && r.at ? `Status is not sent, as Setup says, and ${to} no longer shows it.`
      : "Status is not sent, as Setup says.";
  }
  if (!r) return "Status not sent yet.";
  if (r.error) return `Could not send the status to ${to}: ${r.error}.`;
  // a problem named with the state: the directory then shows the gateway as degraded, not
  // as listening (RP-5 §4.6)
  const problems = (r.problems || []).map((p) => PROBLEMS[p] || p);
  const with_ = problems.length ? ` (${problems.join(", ")})` : "";
  return `Last status sent to ${to}: ${STATES[r.state] || r.state}${with_}, ${when(r.at)}.`;
}

function render(s) {
  state = s;
  showUpdate(s.update, "RadioPost Gateway");
  showVersion(s.update, "RadioPost Gateway");
  const settings = s.settings;
  const st = s.status;
  const answering = s.running;
  const label = STATES[st.state] || st.state;
  $("state").textContent = label;
  $("state").dataset.state = st.state === "stopped" && st.problem ? "problem" : st.state;
  $("state").title = st.problem || `${label} since ${when(st.since)}`;
  $("start").hidden = answering;
  $("stop").hidden = !answering;
  $("start").disabled = !settings || !s.credential;
  $("who").textContent = settings
    ? `${settings.callsign}${s.credential ? ` · ${s.credential.address}` : ""}`
    : "";

  // what keeps the gateway from answering
  let missing = "";
  if (!settings) missing = "This gateway needs a callsign and a modem before it can start.";
  else if (!s.credential) missing = "Register this gateway with a post office before you start it.";
  $("not-ready").hidden = !missing;
  $("station-go").hidden = Boolean(settings);
  $("restore-go").hidden = Boolean(settings);
  $("users-card").hidden = !s.station;
  if (!s.station) $("users-view").hidden = true;
  $("not-ready-text").textContent = missing;

  $("modem").textContent = settings
    ? [settings.modem, ...(settings.more_modems || [])].join(" · ")
    : "—";
  $("modem-state").textContent = st.problem ? `${sentence(st.problem)}.`
    : (st.state === "listening" || st.state === "session"
      ? `Listening for calls to ${settings.callsign} since ${when(st.since)}.`
      : st.state === "stopped" ? "Not answering." : "");
  $("scan-line").hidden = !st.scan;
  $("scan-line").textContent = scanLine(st.scan);
  $("scan-line").classList.toggle("txoff", Boolean(st.scan?.rules));
  // the rules keep the gateway off the air where the radio is ("outside"): it only receives,
  // said in red in the header and the Modem card. A scan the rules refused leaves it answering
  // where the radio is: said in red beside the channel, and in the header as a refusal
  const outside = st.state === "outside";
  $("modem-state").classList.toggle("txoff", outside);
  if (outside) {
    $("modem-state").textContent = `Only receiving: the rules check keeps the modem from transmitting here: ${(st.problem || "the radio is outside the segments where an unattended station may answer").replace(/^./, (c) => c.toLowerCase()).replace(/\.$/, "")}.`;
    $("state").textContent = "TX disabled";
    $("state").dataset.state = "txoff";
    $("state").title = $("modem-state").textContent;
  } else if (st.scan?.rules) {
    $("state").textContent = "Scan refused";
    $("state").dataset.state = "refused";
    $("state").title = scanLine(st.scan);
  }

  $("checks").replaceChildren(...(st.checks.length ? st.checks : []).map((c) => {
    const li = document.createElement("li");
    li.className = "check";
    const name = document.createElement("span");
    name.textContent = c.domain;
    name.title = c.url || "";
    const said = document.createElement("span");
    said.className = c.ok ? "ok" : "bad";
    said.textContent = c.ok ? "the gateway can log in" : c.said;
    said.title = `Checked ${when(c.at)}`;
    li.append(name, said);
    return li;
  }));
  if (!st.checks.length) {
    const li = document.createElement("li");
    li.className = "note";
    li.textContent = answering ? "Checking…" : "Checked once the gateway is started.";
    $("checks").append(li);
  }
  $("check").disabled = !s.credential;

  const left = s.credential ? s.credential.expires - Date.now() / 1000 : 0;
  $("registration").textContent = !s.credential ? "Not registered."
    : left <= 0 ? `The credential ran out on ${day(s.credential.expires)}. Register again (Setup).`
      : left < 14 * 86400
        ? `The credential runs out on ${day(s.credential.expires)} and has not renewed itself; the log says why. Register again soon (Setup).`
        : `Registered with ${domainOf(s.credential.address)}'s post office as ${s.credential.address}. Credential ${s.credential.serial} is valid until ${day(s.credential.expires)}.`;
  $("registration").className = s.credential && left < 14 * 86400 ? "bad" : "";
  $("status-line").hidden = !s.credential;
  $("status-line").textContent = statusLine(settings, st.reported);
  $("status-line").className = st.reported && st.reported.error && !st.reported.off ? "note bad" : "note";

  const now = st.session;
  $("session").hidden = !now;
  if (now) {
    $("s-remote").textContent = now.remote;
    $("s-account").textContent = now.account || "—";
    $("s-since").textContent = when(now.started);
    $("s-in").textContent = now.handed_in;
    $("s-out").textContent = now.picked_up;
    showSessionStop(now, st.stopping);
  }

  const h = s.held || {};
  $("held-copies").textContent = !settings || !settings.copies
    ? "This gateway does not hold copies placed ahead (Setup)."
    : `${h.copies || 0} cop${h.copies === 1 ? "y" : "ies"} held for ${h.users || 0} user${h.users === 1 ? "" : "s"}.`;
  $("held-queue").textContent = h.records
    ? `${h.records} session${h.records === 1 ? "" : "s"} carried while cut off, with ${h.queued} message${h.queued === 1 ? "" : "s"}, ${h.records === 1 ? "is" : "are"} waiting to be reported.`
    : "Nothing waiting to be reported.";
  $("held-queue").className = h.records ? "bad" : "";

  $("setup-open").hidden = !settings;
  fillRulesList(s);
  if (!formsFilled) fillForms(s);
  renderPostOffices(s);
  $("key-line").hidden = !s.key;
  $("key").textContent = s.key || "";
  renderRegistered(s);
  planLine();
  $("where").textContent = `The gateway's files: ${s.dir}. RadioPost Gateway ${s.version}.`;
  $("held").hidden = !answering;
  for (const form of ["gateway-form", "register-form", "po-form"]) {
    for (const el of $(form).elements) el.disabled = answering;
  }
}

// the first modem's scan (W50): its channels, where the radio is, and the call's length; or why it
// is not scanning though set to
function scanLine(scan) {
  if (!scan) return "";
  if (scan.rules) {
    // the refusal's words without what the line already says (the modem, the channel)
    const why = (scan.not || "").replace(/^the modem refused: \w+ /, "").replace(/^not scanning: /, "")
      .replace(/^Cannot scan [\d.]+ MHz: /, "").replace(/^TX BLOCKED: /, "");
    return `Scan refused by the rules check on ${(scan.rules / 1e6).toFixed(4).replace(/0+$/, "")} MHz: ${why || "outside the segments where an unattended station may answer"}. The gateway answers only where the radio is now.`;
  }
  if (!scan.dials.length) return scan.not ? `${sentence(scan.not)}.` : "Not scanning.";
  const mhz = (hz) => (hz / 1e6).toFixed(3);
  const at = scan.at_hz ? `, now on ${mhz(scan.at_hz)} MHz` : "";
  const last = scan.scan_s != null
    ? ` A caller must keep trying for ${scan.scan_s} s to reach the gateway.` : "";
  return `Scanning ${scan.dials.length} channels${at}.${last}`;
}

// Whether a token is kept for the first modem, an Aether on another computer (the state's
// `token`): the panel keeps it and never sends it back.
let tokenKept = false;

// Whether `url` names Aether on another computer: a ws:// address whose host is not this
// computer's own. Only such an Aether asks for a token (RP-4 §9.1).
function aetherElsewhere(url) {
  let u;
  try { u = new URL(url.trim()); } catch { return false; }
  if (u.protocol !== "ws:") return false;
  const host = u.hostname.replace(/^\[|\]$/g, "").toLowerCase();
  return !(host === "localhost" || /^127\./.test(host) || host === "::1");
}

// The Token box under Modem: shown while Modem names Aether on another computer, empty, saying
// whether one is kept for the address the gateway was saved with.
function showToken() {
  const g = $("gateway-form").elements;
  $("token-row").hidden = !aetherElsewhere(g.modem.value);
  g.token.value = "";
  g.token.placeholder = tokenKept ? "kept" : "none kept";
}

// the countries with a rules file (design 14), from the state; any other country is in safe mode
let rulesKnown = [];

function mhz(hz) {
  return (hz / 1e6).toFixed(hz % 1000 ? 4 : 3).replace(/0+$/, "").replace(/\.$/, "");
}

// the "What this gateway may do" box, for the country typed (UK reads as GB)
function renderRules() {
  let code = $("gateway-form").elements.country.value.trim().toUpperCase();
  if (code === "UK") code = "GB";
  const r = rulesKnown.find((k) => k.country === code);
  const set = (id, text, cls) => {
    $(id).textContent = text;
    $(id).className = cls || "";
  };
  if (!r) {
    set("rules-name", `No rules file for ${code || "this country"}: safe mode. This gateway hands no Internet mail over the air and runs nothing unattended.`, "bad");
    set("rules-check", "");
    set("rules-third", "");
    set("rules-auto", "");
    return;
  }
  set("rules-name", r.authority && !r.name.includes(r.authority) ? `${r.name} (${r.authority}).` : `${r.name}.`);
  set("rules-check", r.checked
    ? `Checked by ${r.checked_by}.`
    : "Draft: not yet checked by a local ham. Read the regulator's text before you rely on it.",
    r.checked ? "ok" : "warn");
  set("rules-third", r.third_party === "any"
    ? "Third-party mail: to any amateur station."
    : r.third_party === "arrangements"
      ? `Third-party mail: to stations in ${code} and in the ${r.arrangements.length} countries it has arrangements with.`
      : "Third-party mail: handed to nobody.");
  const segs = r.segments.map(([a, b]) => `${mhz(a)}–${mhz(b)}`);
  set("rules-auto", segs.length
    ? `Unattended, in these segments (MHz): ${segs.join(", ")}.`
    : "Unattended: nowhere.");
}

function fillRulesList(s) {
  rulesKnown = s.rules || [];
  const list = $("rules-countries");
  if (list.childElementCount !== rulesKnown.length) {
    list.replaceChildren(...rulesKnown.map((r) => {
      const o = document.createElement("option");
      o.value = r.country;
      o.label = r.name;
      return o;
    }));
  }
}

function fillForms(s) {
  formsFilled = true;
  const g = $("gateway-form").elements;
  const settings = s.settings;
  g.callsign.value = settings ? settings.callsign : "";
  g.modem.value = settings ? settings.modem : s.aether;
  tokenKept = s.token === true;
  showToken();
  g.more_modems.value = settings ? (settings.more_modems || []).join("\n") : "";
  g.country.value = settings ? settings.country : "US";
  renderRules();
  g.operator_checks_rules.checked = settings ? settings.operator_checks_rules : false;
  g.answer_at_start.checked = settings ? settings.answer_at_start : true;
  g.report_status.checked = settings ? settings.report_status !== false : true;
  const copies = settings && settings.copies;
  g.copies_on.checked = !!copies;
  if (copies) {
    g.copies_users.value = copies.users;
    g.copies_days.value = copies.days;
    g.copies_kb.value = Math.round(copies.max_air_bytes / 1024);
  }
  const r = $("register-form").elements;
  r.home.value = s.client.home;
  fillAccounts(s.client.accounts, s.registration);
  const scan = (settings && settings.scan) || [];
  r.scan.checked = scan.length > 0;
  // the record last registered, or withdrawn, fills the rest: registering again changes only
  // what the operator changes
  const last = s.last_record;
  if (last) {
    for (const k of ["grid", "place", "hours"]) if (last[k]) r[k].value = last[k];
    r.listens.value = listensText(last.listens);
    const site = last.site || {};
    for (const [field, k] of [["site_lat", "lat"], ["site_lon", "lon"], ["site_agl", "agl_m"]]) {
      if (site[k] != null) r[field].value = String(site[k]);
    }
  }
  if (!$("channel-rows").children.length) {
    const channels = (last && last.channels) || [];
    if (channels.length) for (const c of channels) addChannel(c.dial_hz / 1e6, c.bandwidth_hz, c.modem, c.station);
    else if (scan.length) for (const hz of scan) addChannel(hz / 1e6, 2300);
    else addChannel(7.101, 2300);
  }
}

// an address as RadioPost writes it (RP-0 §6.2): its ASCII capitals made small
const lowercase = (address) => (address || "").replace(/[A-Z]/g, (c) => c.toLowerCase());
const domainOf = (address) => lowercase(address).split("@").pop();

// the accounts of the RadioPost app (W46): the one the gateway is registered with chosen, else the
// one the app has chosen
let accountsShown = [];
function fillAccounts(accounts, registration) {
  accountsShown = accounts || [];
  const select = $("register-form").elements.account;
  const was = select.value;
  select.replaceChildren(...accountsShown.map((a) => {
    const o = document.createElement("option");
    o.value = a.address;
    o.textContent = `${a.operator} · ${a.address} (${a.domain})`;
    return o;
  }));
  const pick = accountsShown.find((a) => a.address === was)
    || accountsShown.find((a) => registration
      && lowercase(a.address) === lowercase(registration.address))
    || accountsShown.find((a) => a.chosen)
    || accountsShown[0];
  if (pick) select.value = pick.address;
  planLine();
}

// what the gateway is registered as now, with Unregister beside it
function renderRegistered(s) {
  const r = s.registration;
  $("registered").hidden = !r;
  if (!r) return;
  const at = r.post_office ? ` (${r.post_office})` : "";
  $("registered-text").textContent = `${r.callsign} is registered with ${r.domain}'s post office${at}, from ${r.operator ? `${r.operator} · ` : ""}${r.address}.`;
}

// what Register will do, in words, before it is clicked
function planLine() {
  const f = $("register-form").elements;
  const a = accountsShown.find((x) => x.address === f.account.value);
  const callsign = (state && state.settings && state.settings.callsign) || "The gateway";
  const now = state && state.registration;
  $("register-go").textContent = a ? `Register with ${a.domain}` : "Register";
  $("register-go").disabled = !a || (state && state.running);
  $("enrolled").className = "note";
  if (!a) {
    $("enrolled").textContent = "The RadioPost app at this home holds no enrolled account: enroll it first (its Setup), or give the home of one that is.";
  } else if (now && now.domain !== a.domain) {
    $("enrolled").className = "note bad";
    $("enrolled").textContent = `${callsign} is registered with ${now.domain}'s post office now. Unregister it there first, then register it with ${a.domain}'s.`;
  } else {
    $("enrolled").textContent = `${callsign} registers with ${a.domain}'s post office, logged in as ${a.operator}, ${a.address}: it is listed there, and its credential names that address.`;
  }
}

function renderPostOffices(s) {
  const named = s.settings ? Object.entries(s.settings.post_offices) : [];
  $("po-list").replaceChildren(...named.map(([domain, url]) => {
    const li = document.createElement("li");
    const text = document.createElement("span");
    text.className = "mono";
    text.textContent = `${domain}: ${url}`;
    const forget = document.createElement("button");
    forget.type = "button";
    forget.className = "quiet";
    forget.textContent = "Forget";
    forget.disabled = s.running;
    forget.addEventListener("click", () => act("post-office", {domain, url: ""}, render));
    li.append(text, forget);
    return li;
  }));
}

// RP-0 §9.4's modem names a channel may give: each one's radio mode and bandwidths (RP-5 §4.4: on
// an FM channel, the channel's width)
const MODEMS = [
  {name: "aether", label: "Aether HF", mode: "USB", bandwidths: [2300, 500]},
  {name: "mercury", label: "Mercury", mode: "USB", bandwidths: [2300, 500, 2750]},
  {name: "vara-hf", label: "VARA HF", mode: "USB", bandwidths: [2300, 500, 2750]},
  {name: "data2g", label: "Data2G", mode: "USB", bandwidths: [2300, 500, 1200]},
  {name: "ardop", label: "ARDOP", mode: "USB", bandwidths: [2000, 1000, 500, 200]},
  {name: "aether-fm", label: "Aether FM", mode: "FM", bandwidths: [12500, 25000]},
  {name: "vara-fm", label: "VARA FM", mode: "FM", bandwidths: [12500, 25000]},
  {name: "ax25", label: "Packet", mode: "FM", bandwidths: [12500, 25000]},
];
const modemNamed = (name) => MODEMS.find((m) => m.name === name) || MODEMS[0];
// the kinds of antenna a channel's station may name (RP-0 §9.6)
const ANTENNAS = ["vertical", "dipole", "yagi", "j-pole", "collinear", "loop", "nvis", "whip", "other"];
const STATION = [
  ["power_w", "Power, W", "The transmitter's power, watts"],
  ["antenna", "Antenna", "The kind of antenna"],
  ["agl_m", "Height, m", "The antenna's height above the ground, metres: this channel's, in place of the site's"],
  ["gain_dbi", "Gain, dBi", "The antenna's gain over isotropic"],
  ["azimuth_deg", "Points to, °", "Where a beam points, degrees east of true north. Empty: the same all round"],
];

// a channel's station (RP-5 §4.4): its fields in a row of their own under the channel's, opened
// from a button in the channel's row that says what was given
function stationFields(station, onChange) {
  const fields = document.createElement("div");
  fields.className = "station-fields";
  for (const [k, label, title] of STATION) {
    const l = document.createElement("label");
    l.textContent = label;
    l.title = title;
    let input;
    if (k === "antenna") {
      input = document.createElement("select");
      input.className = "narrow";
      for (const a of ["", ...ANTENNAS]) {
        const o = document.createElement("option");
        o.value = a;
        o.textContent = a || "—";
        input.append(o);
      }
    } else {
      input = document.createElement("input");
      input.inputMode = "decimal";
      input.spellcheck = false;
    }
    input.dataset.k = k;
    input.value = station && station[k] != null ? String(station[k]) : "";
    input.addEventListener("input", onChange);
    input.addEventListener("change", onChange);
    l.append(input);
    fields.append(l);
  }
  return fields;
}

// what a station holds, in a few words: 50 W, j-pole, 18 m, 3 dBi, to 270°
function stationWords(fields) {
  const v = Object.fromEntries([...fields.querySelectorAll("[data-k]")].map((i) => [i.dataset.k, i.value.trim()]));
  const words = [v.power_w && `${v.power_w} W`, v.antenna, v.agl_m && `${v.agl_m} m`,
                 v.gain_dbi && `${v.gain_dbi} dBi`, v.azimuth_deg && `to ${v.azimuth_deg}°`].filter(Boolean);
  return words.length ? words.join(", ") : "Not given";
}

function addChannel(mhz = "", bandwidth = 2300, modemName = "aether", station = null) {
  const tr = document.createElement("tr");
  tr.className = "channel";
  const sub = document.createElement("tr");
  sub.className = "station-row";
  sub.hidden = true;
  const open = document.createElement("button");
  open.type = "button";
  open.className = "quiet station-open";
  open.title = "How the gateway transmits and receives on this channel: click to give or change it";
  const fields = stationFields(station, () => { open.textContent = stationWords(fields); });
  open.textContent = stationWords(fields);
  open.setAttribute("aria-expanded", "false");
  open.addEventListener("click", () => {
    sub.hidden = !sub.hidden;
    open.setAttribute("aria-expanded", String(!sub.hidden));
  });
  const cell = document.createElement("td");
  cell.colSpan = 5;
  cell.append(fields);
  sub.append(cell);
  tr.stationRow = sub;
  const dial = document.createElement("input");
  dial.className = "ch-dial";
  dial.type = "number";
  dial.step = "0.0001";
  dial.min = "1.8";
  dial.placeholder = "7.101";
  dial.value = mhz;
  const modem = document.createElement("select");
  modem.className = "narrow ch-modem";
  for (const m of MODEMS) {
    const o = document.createElement("option");
    o.value = m.name;
    o.textContent = m.label;
    modem.append(o);
  }
  modem.value = modemNamed(modemName).name;
  modem.title = "The modem callers use on this channel";
  const bw = document.createElement("select");
  bw.className = "narrow ch-bw";
  const fill = (want) => {
    const m = modemNamed(modem.value);
    bw.replaceChildren(...m.bandwidths.map((hz) => {
      const o = document.createElement("option");
      o.value = hz;
      o.textContent = hz >= 10000 ? `${hz / 1000} kHz` : `${hz} Hz`;
      return o;
    }));
    bw.value = m.bandwidths.includes(Number(want)) ? want : m.bandwidths[0];
    bw.title = m.mode === "FM"
      ? "The FM channel's width"
      : `${m.label}'s bandwidth on this channel`;
    dial.title = m.mode === "FM"
      ? "The channel's carrier frequency, in MHz, on an FM radio"
      : "The dial frequency, in MHz, upper sideband";
  };
  fill(bandwidth);
  modem.addEventListener("change", () => fill(bw.value));
  const remove = document.createElement("button");
  remove.type = "button";
  remove.className = "quiet";
  remove.textContent = "Remove";
  remove.addEventListener("click", () => { tr.remove(); sub.remove(); });
  for (const el of [dial, modem, bw, open, remove]) {
    const td = document.createElement("td");
    td.append(el);
    tr.append(td);
  }
  $("channel-rows").append(tr, sub);
}

// what the gateway holds: copies by user and the queue, never a message's text
async function refreshHeld() {
  if ($("held-view").hidden) return;
  const h = await api("held");
  $("copy-rows").replaceChildren(...h.copies.filter((c) => !c.picked).map((c) => {
    const tr = document.createElement("tr");
    [c.address, c.serial, c.from, c.subject, c.size, c.expires ? day(c.expires) : ""]
      .forEach((text, i) => {
        const td = document.createElement("td");
        td.textContent = text;
        if (i === 1 || i === 4) td.className = "n";
        if (i === 4 && c.held) td.title = "Too large to hold its text: listed only";
        tr.append(td);
      });
    return tr;
  }));
  $("queue-rows").replaceChildren(...h.queue.map((r) => {
    const tr = document.createElement("tr");
    const via = r.path && r.path.length ? `, via ${r.path.slice(0, -1).join(", ")}` : "";
    [when(r.started), r.operator + via, r.address, r.messages, r.pickups,
     r.error ? `${r.error} (${r.tries})` : r.done ? "not tried yet" : "under way"]
      .forEach((text, i) => {
        const td = document.createElement("td");
        td.textContent = text;
        if (i === 3 || i === 4) td.className = "n";
        tr.append(td);
      });
    return tr;
  }));
  $("reported").replaceChildren(...h.reported.slice().reverse().slice(0, 10).map((r) => {
    const li = document.createElement("li");
    li.textContent = `${when(r.at)}: ${r.address}, ${r.code ? `refused (${r.code})`
      : `${r.taken} taken${r.refused ? `, ${r.refused} refused` : ""}, ${r.pickups} picked up`}`;
    return li;
  }));
}

// the callers refused (wishlist W24), read at each call
async function refreshRefused() {
  const list = await api("refused");
  $("refused-count").textContent = list.length
    ? `${list.length} ${list.length === 1 ? "caller" : "callers"}: ${list.slice(0, 5).map((r) => r.caller).join(", ")}${list.length > 5 ? ` and ${list.length - 5} more` : ""}`
    : "None.";
  $("refused-rows").replaceChildren(...list.map((r) => {
    const tr = document.createElement("tr");
    [r.caller, r.note || "", r.at ? day(r.at) : ""].forEach((text, i) => {
      const td = document.createElement("td");
      td.textContent = text;
      if (i === 0) td.className = "mono";
      tr.append(td);
    });
    const td = document.createElement("td");
    const b = document.createElement("button");
    b.className = "quiet";
    b.textContent = "Carry again";
    b.title = `Carry ${r.caller}'s sessions again from its next call on`;
    b.addEventListener("click", () => act("refused", {remove: r.caller}, () => {
      toast(`${r.caller}'s sessions are carried again from its next call on.`);
      refreshRefused();
    }));
    td.append(b);
    tr.append(td);
    return tr;
  }));
  $("refused-rows").closest(".table-wrap").hidden = list.length === 0;
}

// partners (RP-7 §1): the queue goes to one by radio while the Internet is down
async function refreshPartners() {
  const list = await api("partners");
  $("partners-count").textContent = list.length
    ? list.map((p) => p.callsign).join(", ")
    : "None.";
  $("partner-rows").replaceChildren(...list.map((p) => {
    const tr = document.createElement("tr");
    const last = p.called ? `${when(p.called)}: ${p.said}` : "Never called";
    const held = p.forwards ? `; ${p.forwards} held for it` : "";
    const waiting = (p.records
      ? `${p.records}${p.messages ? ` (${p.messages} ${p.messages === 1 ? "message" : "messages"})` : ""}`
      : "0") + held;
    const at = Date.now() / 1000;
    const next = p.next_window == null
      ? "None published"
      : p.next_window <= at ? "Open now" : when(p.next_window);
    [p.callsign, waiting, next, last].forEach((text, i) => {
      const td = document.createElement("td");
      td.textContent = text;
      if (i === 0) td.className = "mono";
      if (i === 1) td.className = "n";
      tr.append(td);
    });
    const td = document.createElement("td");
    const go = document.createElement("button");
    go.textContent = "Forward now";
    go.title = `Call ${p.callsign} between sessions and hand it the sessions waiting to be reported`;
    go.disabled = !(state && state.running);
    go.addEventListener("click", () => act("forward", {partner: p.callsign}, (a) => toast(`${a.said[0].toUpperCase()}${a.said.slice(1)}.`)));
    const drop = document.createElement("button");
    drop.className = "quiet";
    drop.textContent = "Remove";
    drop.title = `No longer forward to ${p.callsign}, nor answer its forwarding calls`;
    drop.disabled = !!(state && state.running);
    drop.addEventListener("click", () => act("partners", {remove: p.callsign}, () => {
      toast(`${p.callsign} is no longer a partner.`);
      refreshPartners();
    }));
    td.className = "nowrap";
    td.append(go, " ", drop);
    tr.append(td);
    return tr;
  }));
  $("partner-rows").closest(".table-wrap").hidden = list.length === 0;
}

// the gateway's own windows (RP-7 §5): when its partners may call it
const EVERY = {3600: "Every hour", 10800: "Every 3 hours", 21600: "Every 6 hours",
  43200: "Every 12 hours", 86400: "Every day"};
const two = (n) => String(n).padStart(2, "0");

function schedule(w) {
  const every = EVERY[w.every_s] || `Every ${w.every_s} s`;
  const minutes = two(Math.floor(w.at_s / 60) % 60);
  const at = w.every_s === 3600
    ? `at :${minutes}`
    : `at ${two(Math.floor(w.at_s / 3600) % 24)}:${minutes} UTC`;
  return `${every} ${at}, for ${Math.round(w.length_s / 60)} min`;
}

async function refreshWindows() {
  const list = await api("windows");
  $("window-rows").replaceChildren(...list.map((w, i) => {
    const tr = document.createElement("tr");
    const c = w.channel;
    const modem = (MODEMS.find((m) => m.name === c.modem) || {label: c.modem}).label;
    const channel = `${(c.dial_hz / 1e6).toFixed(4)} MHz ${c.mode}, ${modem} ${c.bandwidth_hz} Hz`;
    const published = w.why ? `No: ${w.why}` : "Yes";
    [channel, schedule(w), published].forEach((text) => {
      const td = document.createElement("td");
      td.textContent = text;
      tr.append(td);
    });
    const td = document.createElement("td");
    const drop = document.createElement("button");
    drop.className = "quiet";
    drop.textContent = "Remove";
    drop.title = "Take this window off; register again in Setup to publish the change";
    drop.disabled = !!(state && state.running);
    drop.addEventListener("click", () => act("windows", {remove: i + 1}, () => {
      toast("Window removed. Register again in Setup to publish the change.");
      refreshWindows();
    }));
    td.append(drop);
    tr.append(td);
    return tr;
  }));
  $("window-rows").closest(".table-wrap").hidden = list.length === 0;
}

// A session's modem as the list shows it: the modem's own name without its version, then the
// link's bandwidth; the whole name in the tooltip. A record kept before 0.1.0-beta.76 has none.
function sessionModem(r) {
  if (!r.modem) return {label: "—", title: "Not recorded: the session was kept by an earlier version"};
  const words = r.modem.replace(/\s*\(version unknown\)$/, "").split(" ");
  while (words.length > 1 && /^[(v]?\d/.test(words[words.length - 1])) words.pop();
  const name = words.join(" ");
  const width = r.bandwidth_hz ? ` · ${r.bandwidth_hz} Hz` : "";
  return {label: name + width, title: r.modem + (r.bandwidth_hz ? `, ${r.bandwidth_hz} Hz` : "")};
}

async function refreshSessions() {
  const sessions = await api("sessions");
  shownSessions = sessions.length;
  $("rows").replaceChildren(...sessions.map((r) => {
    const tr = document.createElement("tr");
    const end = ending(r);
    const modem = sessionModem(r);
    const cells = [
      when(r.started), r.remote, r.account || "—",
      r.dial_hz ? `${(r.dial_hz / 1e6).toFixed(4)} MHz` : "—", modem.label,
      r.ended ? length(r.started, r.ended) : "",
      r.handed_in, r.picked_up, end.label,
    ];
    cells.forEach((text, i) => {
      const td = document.createElement("td");
      td.textContent = text;
      if (i === 6 || i === 7) td.className = "n";
      if (i === 3 || i === 5) td.className = "nowrap";
      if (i === 4) {
        td.className = "nowrap";
        td.title = modem.title;
      }
      if (i === 8) {
        td.className = end.tone;
        td.title = end.title;
      }
      tr.append(td);
    });
    return tr;
  }));
  $("empty").hidden = sessions.length > 0;
  $("rows").closest(".table-wrap").hidden = sessions.length === 0;
}

let logNext = 0;
async function refreshLog() {
  const {lines, next} = await api(`log?since=${logNext}`);
  if (!lines.length) return;
  logNext = next;
  const pre = $("log");
  const atEnd = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 4;
  pre.textContent += lines
    .map(([t, text]) => `${new Date(t * 1000).toLocaleTimeString()}  ${text}\n`).join("");
  if (atEnd) pre.scrollTop = pre.scrollHeight;
}

// The station's own post office's users (design 10 §5): asked every five seconds while the
// gateway runs one, and at once after a change.
let usersAsked = 0;
let users = null;
async function refreshUsers() {
  usersAsked = Date.now();
  try {
    users = await api("users");
  } catch {
    return;
  }
  renderUsers(users);
  refreshBackup();
}

// the station's backups to a folder (design 10 §7)
const bytes = (n) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1e3))} kB`);
let backupFilled = false;
async function refreshBackup() {
  let b;
  try {
    b = await api("backup");
  } catch {
    return;
  }
  const f = $("backup-form").elements;
  if (!backupFilled && document.activeElement?.form !== $("backup-form")) {
    f.folder.value = b.folder || "";
    backupFilled = true;
  }
  const line = $("backup-state");
  if (!b.folder || !b.passphrase_set) {
    line.textContent = "No backups yet: name a folder on a USB stick or a second disk, and a passphrase.";
    line.className = "bad";
  } else if (b.failed && (!b.last || b.failed.at > b.last.at)) {
    line.textContent = `The last backup failed ${when(b.failed.at)}: ${b.failed.why}. It is tried again every hour.`;
    line.className = "bad";
  } else if (b.last) {
    line.textContent = `Last backup ${when(b.last.at)}, ${bytes(b.last.bytes)}: ${b.last.path}. `
      + `The next goes a day after it; the folder keeps the newest ${b.kept}.`;
    line.className = "";
  } else {
    line.textContent = `Backups go to ${b.folder} once a day, the first within the hour.`;
    line.className = "";
  }
}
$("backup-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const f = e.target.elements;
  if (f.passphrase.value !== f.again.value) {
    toast("The two passphrases differ.", true);
    return;
  }
  act("backup", {folder: f.folder.value.trim(), passphrase: f.passphrase.value || null}, () => {
    f.passphrase.value = "";
    f.again.value = "";
    toast("Backups go to that folder once a day. Write the passphrase down.");
    refreshBackup();
  });
});
$("backup-now").addEventListener("click", () => {
  $("backup-now").disabled = true;
  act("backup/now", {}, () => toast("Backed up."))
    .finally(() => { $("backup-now").disabled = false; refreshBackup(); });
});

// Start with the computer (design 10 §7): only the desktop window can set it
let startAtLogin = null;
async function refreshStartAtLogin() {
  try {
    startAtLogin = await api("start-at-login");
  } catch {
    startAtLogin = {available: false};
  }
  $("login-row").hidden = !startAtLogin.available;
  $("station-login-row").hidden = !startAtLogin.available;
  if (startAtLogin.available) $("start-at-login").checked = Boolean(startAtLogin.on);
}
$("start-at-login").addEventListener("change", (e) => {
  act("start-at-login", {on: e.target.checked}, (a) => { e.target.checked = a.on; })
    .then((a) => { if (!a) refreshStartAtLogin(); });
});
refreshStartAtLogin();

const cell = (text, className) => {
  const td = document.createElement("td");
  td.textContent = text == null ? "" : text;
  if (className) td.className = className;
  return td;
};
const button = (text, title, onClick, className) => {
  const b = document.createElement("button");
  b.type = "button";
  b.textContent = text;
  b.title = title;
  if (className) b.className = className;
  b.addEventListener("click", onClick);
  return b;
};

function renderUsers(u) {
  const people = u.accounts.length;
  const waiting = u.applications.length;
  $("users-count").textContent = `${people} account${people === 1 ? "" : "s"}; `
    + (waiting ? `${waiting} application${waiting === 1 ? "" : "s"} waiting for you.`
      : "no application waiting.");
  $("users-count").className = waiting ? "bad" : "";
  $("users-where").textContent = `The post office ${u.domain} answers at ${u.base_url}. `
    + `Its key's fingerprint is ${u.fingerprint}.`;
  $("at-domain").textContent = `@${u.domain}`;

  $("application-rows").replaceChildren(...u.applications.map((a) => {
    const tr = document.createElement("tr");
    const how = a.by_radio ? `by radio, through ${a.by_radio}` : "on the network";
    const actions = document.createElement("td");
    actions.className = "nowrap";
    const decide = (decision) => act("users/decide", {application: a.application, decision},
      (list) => {
        toast(decision === "approve"
          ? `${a.address} is approved: the credential goes on their next call or check.`
          : `${a.address}'s application is declined.`);
        users = list;
        renderUsers(list);
      });
    actions.append(
      button("Approve", `Give ${a.address} an account for ${a.operator}`, () => decide("approve"), "primary"),
      " ",
      button("Decline", `Refuse ${a.address}'s application`, () => decide("decline"), "quiet"));
    tr.append(cell(when(a.received)), cell(a.address, "mono"), cell(a.operator, "mono"),
      cell(a.name), cell(how), actions);
    return tr;
  }));
  $("application-rows").closest(".table-wrap").hidden = waiting === 0;
  $("applications-empty").hidden = waiting > 0;

  const rows = [];
  for (const a of u.accounts) {
    const creds = a.credentials.length ? a.credentials : [null];
    creds.forEach((c, i) => {
      const tr = document.createElement("tr");
      tr.append(cell(i ? "" : a.address, "mono"), cell(i ? "" : a.name));
      if (!c) {
        tr.append(cell("no device enrolled", "warn"), cell(""), cell(""), cell(""));
      } else {
        const short = c.device.slice(0, 8);
        const td = document.createElement("td");
        if (!c.gateway) {
          td.append(button("Revoke", `Revoke every credential of device ${short}…: it can no longer send or pick up mail here`,
            () => {
              if (!window.confirm(`Revoke device ${short}… of ${a.address}? It can no longer send or pick up mail here, until it enrolls again with a new code.`)) return;
              act("users/revoke", {device: c.device}, (list) => {
                toast(`Device ${short}… of ${a.address} is revoked.`);
                users = list;
                renderUsers(list);
              });
            }, "quiet danger"));
        }
        tr.append(cell(c.gateway ? `${c.operator} (the gateway)` : c.operator, "mono"),
          cell(`${short}…`, "mono"), cell(day(c.expires)), td);
      }
      rows.push(tr);
    });
  }
  $("account-rows").replaceChildren(...rows);

  $("code-rows").replaceChildren(...u.codes.map((c) => {
    const tr = document.createElement("tr");
    tr.append(cell(c.address, "mono"), cell(c.operator, "mono"), cell(when(c.expires)));
    return tr;
  }));
  $("code-rows").closest(".table-wrap").hidden = u.codes.length === 0;
  $("codes-empty").hidden = u.codes.length > 0;
}

function showUserCard(made, name) {
  $("uc-station").textContent = `${name ? `${name}: ` : ""}RadioPost at ${made.domain}`;
  $("uc-address").textContent = made.address;
  $("uc-operator").textContent = made.operator;
  $("uc-code").textContent = made.code;
  $("uc-base").textContent = made.base_url;
  $("uc-fingerprint").textContent = made.fingerprint;
  $("user-card").hidden = false;
}

let lastLogged = -1;
async function tick() {
  try {
    const s = await api("state");
    render(s);
    if (s.station && Date.now() - usersAsked > 5000) await refreshUsers();
    if (s.status.logged !== lastLogged) {
      lastLogged = s.status.logged;
      await refreshLog();
      await refreshSessions();
      await refreshHeld();
      await refreshRefused();
      await refreshPartners();
      if (!$("partners-view").hidden) await refreshWindows();
    } else if (shownSessions < 0) {
      await refreshSessions();
    }
  } catch (e) {
    $("state").textContent = "No answer";
    $("state").dataset.state = "problem";
    $("state").title = `The gateway's panel does not answer: ${e.message}`;
  }
}

// the session card's button, ending this session while the gateway goes on answering: Stop
// calling while a call it placed to a partner goes out, Disconnect in a session, then Abort once
// Disconnect has been asked and the modem is still sending what it holds
function showSessionStop(session, stopping) {
  const b = $("s-stop");
  const calling = Boolean(session.unlinked);
  b.classList.toggle("danger", !calling && Boolean(stopping));
  b.disabled = stopping === "abort" || (calling && Boolean(stopping));
  if (calling) {
    b.textContent = stopping ? "Stopping the call…" : "Stop calling";
    b.dataset.how = "abort";
    b.title = `Stop the call to ${session.remote} now. The gateway goes on answering`;
  } else if (!stopping) {
    b.textContent = "Disconnect";
    b.dataset.how = "disconnect";
    b.title = `End the session with ${session.remote} in order: what the modem holds goes out `
      + "first, then the link ends. What did not cross is offered again on the station's next "
      + "call, and a message sent in part goes on from where it stopped. The gateway goes on "
      + "answering";
  } else {
    b.textContent = stopping === "abort" ? "Aborting…" : "Abort";
    b.dataset.how = "abort";
    b.title = "End the link now, without waiting for the modem to send what it holds. What did "
      + "not cross is kept as with Disconnect";
  }
}

$("s-stop").addEventListener("click", () => act("hang-up", {how: $("s-stop").dataset.how}, render));
$("start").addEventListener("click", () => act("start", {}, render));
$("stop").addEventListener("click", async () => {
  if (state && state.status.session
      && !window.confirm(`A session with ${state.status.session.remote} is under way. Stop it?`)) {
    return;
  }
  $("stop").disabled = true;
  await act("stop", {}, render);
  $("stop").disabled = false;
});
$("updates-check").addEventListener("click", () => act("update/check", {}, render));
// the window opens no other page: the program opens the installed copy in the system's viewer
for (const doc of ["manual", "licences"]) {
  $(`doc-${doc}`).addEventListener("click", () => act("doc", {doc}));
}
$("update-go").addEventListener("click", () => {
  if (state && state.update.can_install && state.running
      && !window.confirm("The gateway stops answering while it updates, and starts again after. Update now?")) {
    return;
  }
  act("update", {}, render);
});
$("check").addEventListener("click", async () => {
  $("check").disabled = true;
  await act("check", {}, render);
  $("check").disabled = false;
});
$("refused-open").addEventListener("click", () => {
  $("refused-view").hidden = !$("refused-view").hidden;
  $("refused-open").textContent = $("refused-view").hidden ? "Show" : "Hide";
  if (!$("refused-view").hidden) $("refuse-form").caller.focus();
});
$("refuse-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const f = e.currentTarget;
  const typed = f.caller.value.trim();
  act("refused", {caller: typed, note: f.note.value.trim()}, (list) => {
    const kept = list.find((r) => r.caller.toLowerCase() === typed.toLowerCase());
    toast(`Refusing ${kept ? kept.caller : typed} from its next call on.`);
    f.reset();
    refreshRefused();
  });
});
$("partners-open").addEventListener("click", () => {
  $("partners-view").hidden = !$("partners-view").hidden;
  $("partners-open").textContent = $("partners-view").hidden ? "Show" : "Hide";
  if (!$("partners-view").hidden) {
    refreshPartners();
    refreshWindows();
  }
});
$("window-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const f = e.currentTarget;
  const every = Number(f.every.value);
  const [h, m] = f.at.value.split(":").map(Number);
  const add = {
    dial_hz: Math.round(Number(f.dial.value.replace(",", ".")) * 1e6),
    mode: "USB",
    modem: "aether",
    bandwidth_hz: Number(f.bandwidth.value),
    every_s: every,
    at_s: (h * 3600 + m * 60) % every,
    length_s: Number(f.length.value) * 60,
  };
  act("windows", {add}, () => {
    toast("Window added. Register again in Setup to publish it.");
    refreshWindows();
  });
});
$("partner-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const f = e.currentTarget;
  const typed = f.callsign.value.trim().toUpperCase();
  act("partners", {add: typed}, () => {
    toast(`${typed} is a partner. Name this gateway on ${typed} too.`);
    f.reset();
    refreshPartners();
  });
});
$("held-open").addEventListener("click", () => {
  $("held-view").hidden = !$("held-view").hidden;
  $("held-open").textContent = $("held-view").hidden ? "Show" : "Hide";
  refreshHeld();
});
$("users-open").addEventListener("click", () => {
  $("users-view").hidden = !$("users-view").hidden;
  $("users-open").textContent = $("users-view").hidden ? "Show" : "Hide";
  if (!$("users-view").hidden) {
    refreshUsers();
    $("user-form").operator.focus();
  }
});
$("user-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const f = e.currentTarget;
  const name = f.name.value.trim();
  const address = lowercase(`${f.local.value.trim()}@${users ? users.domain : ""}`);
  act("users/code", {address, operator: f.operator.value.trim().toUpperCase(), name}, (made) => {
    showUserCard(made, name);
    f.reset();
    refreshUsers();
  });
});
$("uc-print").addEventListener("click", () => window.print());
$("uc-close").addEventListener("click", () => { $("user-card").hidden = true; });

// the tutorial (design 10 §5): the operator's callsign suggests the domain, the address and the
// gateway's callsign until the operator types one of them
const stationForm = $("station-form");
const typedByHand = new Set();
for (const name of ["domain", "local", "callsign"]) {
  stationForm.elements[name].addEventListener("input", () => typedByHand.add(name));
}
function stationAt() {
  $("station-at").textContent = `@${stationForm.elements.domain.value.trim().toLowerCase() || "…"}`;
}
stationForm.elements.domain.addEventListener("input", stationAt);
stationForm.elements.operator.addEventListener("input", () => {
  const call = stationForm.elements.operator.value.trim();
  const f = stationForm.elements;
  if (!typedByHand.has("domain")) f.domain.value = call ? `field.${call.toLowerCase()}.org` : "";
  if (!typedByHand.has("local")) f.local.value = call.toLowerCase();
  if (!typedByHand.has("callsign")) f.callsign.value = call ? `${call.toUpperCase()}-10` : "";
  stationAt();
});
stationForm.addEventListener("submit", (e) => {
  e.preventDefault();
  const f = stationForm.elements;
  const domain = f.domain.value.trim().toLowerCase();
  const operator = f.operator.value.trim().toUpperCase();
  const address = lowercase(`${f.local.value.trim()}@${domain}`);
  $("station-make").disabled = true;
  act("station", {
    domain,
    station_name: f.station_name.value.trim(),
    operator,
    operator_name: f.operator_name.value.trim(),
    operator_address: address,
    callsign: f.callsign.value.trim().toUpperCase(),
    country: f.country.value.trim().toUpperCase() || "US",
    grid: f.grid.value.trim(),
    modem: f.modem.value.trim(),
    operator_checks_rules: f.operator_checks_rules.checked,
  }, (made) => {
    $("sm-address").textContent = address;
    $("sm-operator").textContent = operator;
    $("sm-code").textContent = made.code;
    $("sm-base").textContent = made.base_url;
    $("sm-fingerprint").textContent = made.fingerprint;
    stationForm.hidden = true;
    $("station-made").hidden = false;
    if (startAtLogin?.available && f.start_at_login.checked) {
      act("start-at-login", {on: true}, (a) => { $("start-at-login").checked = a.on; });
    }
    formsFilled = false;
    tick();
  }).finally(() => { $("station-make").disabled = false; });
});
$("station-go").addEventListener("click", () => {
  stationForm.hidden = false;
  $("station-made").hidden = true;
  $("restore-form").hidden = true;
  show("station-setup");
  stationForm.elements.operator.focus();
});
$("station-back").addEventListener("click", () => show("station"));
$("restore-go").addEventListener("click", () => {
  stationForm.hidden = true;
  $("station-made").hidden = true;
  $("restore-form").hidden = false;
  show("station-setup");
});
// the file goes whole, in base64url, to the panel on this computer
const base64url = (buffer) => {
  const b = new Uint8Array(buffer);
  let text = "";
  for (let i = 0; i < b.length; i += 0x8000) text += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
};
$("restore-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const f = e.target.elements;
  const file = f.file.files[0];
  if (!file) return;
  $("restore-make").disabled = true;
  const data = base64url(await file.arrayBuffer());
  act("restore", {data, passphrase: f.passphrase.value}, (station) => {
    f.passphrase.value = "";
    toast(`The station ${station.domain} is back. Its key's fingerprint is ${station.fingerprint}.`);
    formsFilled = false;
    show("station");
    tick();
  }).finally(() => { $("restore-make").disabled = false; });
});
$("station-done").addEventListener("click", () => show("station"));

$("setup-open").addEventListener("click", () => show("setup"));
$("setup-go").addEventListener("click", () => show("setup"));
$("back").addEventListener("click", () => show("station"));
$("add-channel").addEventListener("click", () => addChannel());
$("gateway-form").elements.country.addEventListener("input", renderRules);
$("gateway-form").elements.modem.addEventListener("input", () => {
  $("token-row").hidden = !aetherElsewhere($("gateway-form").elements.modem.value);
});

$("gateway-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const f = e.target.elements;
  act("setup", {
    callsign: f.callsign.value, modem: f.modem.value, country: f.country.value,
    token: $("token-row").hidden ? "" : f.token.value,
    more_modems: f.more_modems.value.split("\n").map((m) => m.trim()).filter(Boolean),
    operator_checks_rules: f.operator_checks_rules.checked,
    answer_at_start: f.answer_at_start.checked,
    report_status: f.report_status.checked,
    copies: f.copies_on.checked
      ? {users: Number(f.copies_users.value), days: Number(f.copies_days.value),
         max_air_bytes: Math.round(Number(f.copies_kb.value) * 1024)}
      : null,
  }, (s) => {
    render(s);
    tokenKept = s.token === true;
    showToken();
    toast(s.credential ? "Saved. Register again so the post office knows." : "Saved.");
  });
});

// a record's daily listening windows (RP-5 §4.4) as the form types them: 18:00-02:00, 08:00-10:00
function listensText(windows) {
  const clock = (s) => `${String(Math.floor(s / 3600)).padStart(2, "0")}:${String(Math.floor(s % 3600 / 60)).padStart(2, "0")}`;
  return (windows || []).filter((w) => w.every_s === 86400)
    .map((w) => `${clock(w.at_s)}-${clock((w.at_s + w.length_s) % 86400)}`).join(", ");
}

$("register-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const f = e.target.elements;
  const channels = [...$("channel-rows").querySelectorAll("tr.channel")].map((tr) => {
    const [dial, modem, bw] = [".ch-dial", ".ch-modem", ".ch-bw"].map((c) => tr.querySelector(c));
    const station = Object.fromEntries([...tr.stationRow.querySelectorAll("[data-k]")]
      .map((i) => [i.dataset.k, i.value.trim()]));
    return {dial_hz: Math.round(Number(dial.value) * 1e6), mode: modemNamed(modem.value).mode,
            modem: modem.value, bandwidth_hz: Number(bw.value), station};
  }).filter((c) => c.dial_hz > 0);
  act("register", {home: f.home.value, account: f.account.value, grid: f.grid.value, place: f.place.value,
                   hours: f.hours.value, listens: f.listens.value, channels,
                   site: {lat: f.site_lat.value, lon: f.site_lon.value, agl_m: f.site_agl.value},
                   scan: f.scan.checked ? scanDials(channels) : []},
      (a) => { render(a.state); scanWarnings(a.warnings); toast(a.said); });
});

// what the first modem's rules said of the channels to scan (RP-4 1.15.0 §4.5): saved all the
// same, so the operator can fix a channel and register again
function scanWarnings(warnings) {
  const list = $("scan-warning-list");
  list.replaceChildren(...(warnings || []).map((w) => {
    const li = document.createElement("li");
    li.textContent = w;
    return li;
  }));
  $("scan-warnings").hidden = !(warnings && warnings.length);
}

// the dials the first modem scans (W50): its channels' dials, once each; Mercury's and Data2G's
// channels on the same radio share them, and a channel on another radio is not scanned. An FM
// channel is never scanned: Aether scans only on its HF air (ADR-0129)
function scanDials(channels) {
  const hf = channels.filter((c) => c.mode !== "FM");
  const first = hf.filter((c) => c.modem === "aether");
  return [...new Set((first.length ? first : hf).map((c) => c.dial_hz))];
}

$("register-form").elements.account.addEventListener("change", planLine);
$("register-form").elements.home.addEventListener("change", (e) => {
  act("accounts", {home: e.target.value}, (a) => fillAccounts(a.accounts, state && state.registration));
});

// a second click within four seconds unregisters
$("unregister").addEventListener("click", (e) => {
  const b = e.currentTarget;
  if (!b.dataset.armed) {
    b.dataset.armed = "1";
    b.textContent = "Click again to unregister";
    setTimeout(() => { delete b.dataset.armed; b.textContent = "Unregister"; }, 4000);
    return;
  }
  delete b.dataset.armed;
  b.textContent = "Unregister";
  act("unregister", {}, (a) => { render(a.state); toast(a.said); });
});

$("keep-credential").addEventListener("click", () => {
  const hex = $("register-form").elements.credential.value;
  act("credential", {hex}, (s) => { render(s); toast("Credential kept."); });
});

$("po-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const f = e.target.elements;
  act("post-office", {domain: f.domain.value, url: f.url.value}, (s) => {
    render(s);
    f.domain.value = "";
    f.url.value = "";
  });
});

// The log's top edge moves (style.css, .grip): dragged, or by the arrow keys once it has the focus
// (10 px a press, 50 with Shift; Home and End for its least and most), and a double click puts it
// back. The height asked for is kept in this browser; what shows is that height held inside the
// window, so a window made smaller and then larger again gets it back. The log runs from 36 px up
// to 160 px under the top bar.
function wireGrip() {
  const USUAL = 102;
  const KEY = "radiopost-gateway.logHeight";
  const root = document.documentElement;
  const grip = $("log-grip");
  const least = () => 36;
  const most = () => Math.max(36, innerHeight - document.querySelector(".top").offsetHeight - 160);
  let asked = USUAL;
  try { asked = Number(localStorage.getItem(KEY)) || USUAL; } catch { /* not kept */ }
  let shown = 0;
  const show = (px) => {
    shown = Math.round(Math.min(Math.max(px, least()), most()));
    root.style.setProperty("--log-h", `${shown}px`);
    grip.setAttribute("aria-valuenow", String(shown));
    grip.setAttribute("aria-valuemin", String(least()));
    grip.setAttribute("aria-valuemax", String(most()));
  };
  const settle = (px) => {
    show(px);
    asked = shown;
    try { localStorage.setItem(KEY, String(asked)); } catch { /* not kept */ }
  };
  show(asked);
  window.addEventListener("resize", () => show(asked));
  grip.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    grip.focus();
    grip.setPointerCapture(e.pointerId);
    const from = shown;
    const start = e.clientY;
    grip.dataset.dragging = "";
    root.dataset.dragging = "";
    // the log grows as its top edge goes up
    const move = (m) => show(from - (m.clientY - start));
    const end = () => {
      grip.removeEventListener("pointermove", move);
      grip.removeEventListener("pointerup", end);
      grip.removeEventListener("pointercancel", end);
      delete grip.dataset.dragging;
      delete root.dataset.dragging;
      settle(shown);
    };
    grip.addEventListener("pointermove", move);
    grip.addEventListener("pointerup", end);
    grip.addEventListener("pointercancel", end);
  });
  grip.addEventListener("dblclick", () => settle(USUAL));
  grip.addEventListener("keydown", (e) => {
    const step = {ArrowUp: 1, ArrowDown: -1}[e.key];
    if (step) settle(shown + step * (e.shiftKey ? 50 : 10));
    else if (e.key === "Home") settle(least());
    else if (e.key === "End") settle(most());
    else return;
    e.preventDefault();
  });
}

wireGrip();
show("station");
await tick();
setInterval(tick, 1000);
