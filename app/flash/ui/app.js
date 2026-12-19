// SPDX-License-Identifier: MIT OR Apache-2.0
// RadioPost Flash's page: Make a stick (scan, pick, check the drive, copy) and On this stick
// (an interface line, a tile per program with Start, Eject). It talks only to its own panel.

const $ = (id) => document.getElementById(id);

async function api(path, body) {
  const options = body === undefined
    ? { method: "GET" }
    : { method: "POST", headers: { "Content-Type": "application/json", "X-RadioPost": "1" },
        body: JSON.stringify(body) };
  const response = await fetch(`/api/${path}`, options);
  const text = await response.text();
  let value = null;
  try {
    value = JSON.parse(text);
  } catch {
    throw new Error(`no answer from RadioPost Flash for ${path} (HTTP ${response.status})`);
  }
  if (!response.ok) throw new Error(value.error || response.statusText);
  return value;
}

function bytes(n) {
  if (n == null) return "";
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)} GB`;
  if (n >= 1e6) return `${(n / 1e6).toFixed(0)} MB`;
  return `${Math.max(1, Math.round(n / 1e3))} kB`;
}

let scanned = null;
let drives = [];
let state = null;
let ejecting = false;

// ---- On this stick

function renderStick(s) {
  $("stick-view").hidden = !s;
  // On another computer the stick is used, not made: a stick is refreshed only at home (D7)
  $("make-view").hidden = Boolean(s && !s.home);
  if (!s) return;
  $("make-title").textContent = s.home ? "Refresh this stick from this computer" : "Make a stick";
  const box = $("interface");
  const line = $("interface-line");
  const pick = $("interface-pick");
  const c = s.choice;
  box.classList.toggle("none", c.is !== "use");
  pick.hidden = c.is !== "ask";
  if (c.is === "use") {
    line.textContent = interfaceLine(c.interface);
  } else if (c.is === "none") {
    line.textContent = "No radio interface plugged in: the programs keep the COM port and sound card they used last";
  } else {
    line.textContent = "Several radio interfaces are plugged in. Which one is on the radio?";
    if (pick.dataset.keys !== c.interfaces.map((i) => i.key).join("|")) {
      pick.dataset.keys = c.interfaces.map((i) => i.key).join("|");
      pick.replaceChildren(new Option("Pick one", ""), ...c.interfaces.map((i) => new Option(interfaceLine(i), i.key)));
    }
  }
  const stale = $("stale");
  stale.hidden = !s.stale;
  if (s.stale) {
    const days = Math.floor((Date.now() / 1000 - s.refreshed_at) / 86400);
    stale.textContent = `This stick was last refreshed ${days} days ago. Plug it into ${s.built_by} and refresh it there, so its programs match yours.`;
  }
  const tiles = s.programs.map((p, i) => {
    const t = document.createElement("div");
    t.className = "tile" + (p.running ? " running" : "");
    const name = document.createElement("div");
    name.className = "name";
    name.textContent = p.name;
    const meta = document.createElement("div");
    meta.className = "meta";
    meta.textContent = p.version ? `Version ${p.version}` : "";
    const st = document.createElement("div");
    st.className = "state";
    const opening = Date.now() - (startedAt[i] || 0) < OPENING_MS;
    st.textContent = !p.there
      ? "Not on the stick"
      : opening
        ? "Starting: its window can take up to a minute to open from the stick"
        : p.running ? "Running" : "Not running";
    const b = document.createElement("button");
    b.className = "primary";
    b.textContent = "Start";
    b.title = `Starts ${p.name} from the stick, set to this laptop's radio interface`;
    b.disabled = p.running || opening || !p.there || c.is === "ask" || ejecting;
    b.addEventListener("click", () => start(i, b));
    t.append(name, meta, st);
    if (p.note) {
      const n = document.createElement("p");
      n.className = "note";
      n.textContent = p.note;
      t.append(n);
    }
    const buttons = document.createElement("div");
    buttons.className = "buttons";
    buttons.append(b);
    if (p.page) {
      // a program whose window is a web page (Graywolf): Flash opens it once it answers
      const page = document.createElement("button");
      page.textContent = "Open its page";
      page.title = `Opens ${p.page} in your browser`;
      page.disabled = !p.running;
      page.addEventListener("click", () => api("page", { program: i }).catch((e) => alertLine(e.message)));
      buttons.append(page);
    }
    t.append(buttons);
    return t;
  });
  $("tiles").replaceChildren(...tiles);
  const anyRunning = s.programs.some((p) => p.running);
  const note = $("eject-note");
  if (s.released) {
    note.textContent = "Close this window: Windows lets the stick go once it closes. Then pull it.";
    note.className = "note ok";
    $("eject").disabled = true;
  } else if (ejecting && anyRunning) {
    note.textContent = "Waiting for the programs to close. One may ask you to save, or to end a session first.";
    note.className = "note";
  } else if (ejecting) {
    ejecting = false;
    api("release", {}).then(refresh).catch((e) => say(note, e.message, true));
  } else {
    note.textContent = "";
  }
}

function interfaceLine(i) {
  const parts = [i.label, ...i.ports.map((p) => p.name)];
  if (i.no_driver) parts.push("no driver for its serial port: ask the laptop's owner to install it");
  const audio = i.output || i.input;
  if (audio) parts.push(audio);
  return parts.join(" · ");
}

// A program read from a USB stick opens slowly: its tile says so for a minute after Start, so
// a member waits instead of pressing Start again
const OPENING_MS = 60000;
const startedAt = {};

async function start(i, button) {
  button.disabled = true;
  startedAt[i] = Date.now();
  try {
    await api("start", { program: i });
  } catch (e) {
    delete startedAt[i];
    alertLine(e.message);
  }
  setTimeout(refresh, 800);
}

function alertLine(text) {
  say($("eject-note"), text, true);
}

function say(el, text, bad) {
  el.textContent = text;
  el.className = "note" + (bad ? " bad" : "");
}

$("interface-pick").addEventListener("change", async (e) => {
  if (!e.target.value) return;
  await api("choose", { key: e.target.value }).catch((err) => alertLine(err.message));
  refresh();
});

$("eject").addEventListener("click", async () => {
  ejecting = true;
  try {
    await api("eject", {});
  } catch (e) {
    ejecting = false;
    alertLine(e.message);
  }
  refresh();
});

// ---- Make a stick

// What the scan under way is doing, and what it found so far: reading every program's
// folder and version takes a while, and a bare "Looking…" looked like nothing happening
function renderLooking(l) {
  const li = document.createElement("li");
  li.className = "looking";
  const bar = document.createElement("progress");
  bar.max = l ? l.of : 1;
  if (l) bar.value = l.done;
  const line = document.createElement("div");
  line.textContent = l ? `${l.step}… (${l.done} of ${l.of})` : "Looking…";
  const found = document.createElement("div");
  found.className = "found";
  found.textContent = l && l.found.length
    ? `Found ${l.found.length}: ${l.found.join(", ")}`
    : "Found nothing yet";
  li.append(line, bar, found);
  $("picks").replaceChildren(li);
}

async function scan() {
  renderLooking(null);
  $("scan").disabled = true;
  const watch = setInterval(() => {
    api("looking").then((l) => { if (l) renderLooking(l); }).catch(() => {});
  }, 300);
  try {
    scanned = await api("scan", {});
  } catch (e) {
    $("picks").replaceChildren(Object.assign(document.createElement("li"), { textContent: e.message }));
    return;
  } finally {
    clearInterval(watch);
    $("scan").disabled = false;
  }
  const items = scanned.found.map((f, i) => {
    const li = document.createElement("li");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.value = i;
    box.checked = !f.refused;
    box.disabled = !!f.refused;
    box.id = `pick-${i}`;
    const label = document.createElement("label");
    label.htmlFor = box.id;
    label.textContent = f.version ? `${f.name} ${f.version}` : f.name;
    label.title = f.folder;
    const size = document.createElement("span");
    size.className = f.refused ? "why" : "size";
    size.textContent = f.refused || bytes(f.bytes);
    li.append(box, label, size);
    return li;
  });
  if (items.length === 0) {
    items.push(Object.assign(document.createElement("li"), { textContent: "None of the programs Flash copies is on this computer." }));
  }
  $("picks").replaceChildren(...items);
  const nope = $("not-yet");
  nope.hidden = scanned.not_yet.length === 0;
  nope.textContent = `Not supported yet: ${scanned.not_yet.join(", ")}`;
}

async function loadDrives() {
  drives = await api("drives").catch(() => []);
  const sel = $("drive");
  const was = sel.value;
  sel.replaceChildren(...drives.map((d) => new Option(`${d.root} ${d.label || ""} (${bytes(d.size)})`.trim(), d.root)));
  if (drives.length === 0) sel.replaceChildren(new Option("No USB stick plugged in", ""));
  if (drives.some((d) => d.root === was)) sel.value = was;
  renderDrive();
}

function renderDrive() {
  const d = drives.find((x) => x.root === $("drive").value);
  const line = $("drive-line");
  const canEncrypt = state ? state.can_encrypt : true;
  $("bitlocker-row").hidden = !d || d.protection === "on" || d.protection === "locked" || !canEncrypt;
  $("unencrypted-row").hidden = !d || d.protection === "on" || canEncrypt;
  if (!d) { say(line, ""); return; }
  const parts = [`${bytes(d.free)} free`];
  if (d.built_by) parts.push(`a Flash stick from ${d.built_by} with ${d.programs.join(", ")}`);
  const words = {
    on: "BitLocker is on",
    off: "BitLocker is off",
    locked: "Locked: unlock it in File Explorer first",
    unknown: canEncrypt ? "BitLocker is off" : "Not encrypted: this Windows cannot encrypt",
  };
  parts.push(words[d.protection] || "");
  say(line, parts.join(" · "), d.protection === "locked");
}

$("drive").addEventListener("change", renderDrive);
$("drives").addEventListener("click", loadDrives);
$("scan").addEventListener("click", scan);
$("bitlocker").addEventListener("click", () => api("bitlocker", { drive: $("drive").value }).catch((e) => say($("job-line"), e.message, true)));
$("cancel").addEventListener("click", () => api("cancel", {}));

$("copy").addEventListener("click", async () => {
  const programs = [...document.querySelectorAll("#picks input:checked")].map((b) => Number(b.value));
  const why = {
    locked: "The stick is locked: unlock it in File Explorer first.",
    not_encrypted: "Turn BitLocker on for the stick first: it keeps your settings and registrations safe if the stick is lost.",
    cannot_encrypt: "This Windows cannot encrypt the stick. Tick Copy without encryption to go on.",
  };
  try {
    const r = await api("build", { drive: $("drive").value, programs, unencrypted_ok: $("unencrypted").checked });
    if (r.refused) {
      const text = r.refused.why === "too_small"
        ? `The stick is too small: these need ${bytes(r.refused.need)}, it has ${bytes(r.refused.free)}.`
        : why[r.refused.why];
      say($("job-line"), text, true);
    }
  } catch (e) {
    say($("job-line"), e.message, true);
  }
  refresh();
});

function renderJob(job) {
  const running = job && job.running;
  $("copy").disabled = running;
  $("cancel").hidden = !running;
  $("bar").hidden = !running;
  if (!job || (!running && !job.done && !job.error)) return;
  const p = job.progress;
  $("bar-fill").style.width = p.total ? `${Math.min(100, (100 * p.done) / p.total)}%` : "0";
  if (running) say($("job-line"), `${p.program}: ${p.file}`);
  else if (job.done) say($("job-line"), `Done. The stick at ${job.drive} has its programs. Eject it in File Explorer before you pull it.`);
  else if (job.error) say($("job-line"), job.error === "stopped" ? "Stopped." : job.error, job.error !== "stopped");
  const list = $("job-changes");
  const changes = job.done ? p.changes || [] : [];
  list.hidden = changes.length === 0;
  const item = (text) => {
    const li = document.createElement("li");
    li.textContent = text;
    return li;
  };
  const quiet = changes.filter((c) => !c.new && !c.was && !c.copied && !c.removed && !c.gone).map((c) => c.program);
  const items = changes.filter((c) => !quiet.includes(c.program)).map((c) => item(changeLine(c)));
  if (quiet.length) items.push(item(`Nothing changed at home: ${quiet.join(", ")}`));
  list.replaceChildren(...items);
}

// What one program's copy changed, in words: a refresh copies only what home changed
function changeLine(c) {
  const files = (n) => `${n} file${n === 1 ? "" : "s"}`;
  if (c.gone) return `${c.program}: taken off the stick`;
  const parts = [];
  if (c.new) parts.push("new on the stick");
  else if (c.was) parts.push(`updated from ${c.was}`);
  if (c.copied) parts.push(`${files(c.copied)} copied (${bytes(c.bytes)})`);
  if (c.removed) parts.push(`${files(c.removed)} removed that home no longer has`);
  return `${c.program}: ${parts.join(", ")}`;
}

// ---- Both

async function refresh() {
  const said = $("state-error");
  try {
    state = await api("state");
  } catch (e) {
    // said on the page: a failure here had left the laptop on Make a stick with no reason given
    said.textContent = `RadioPost Flash cannot read this computer or the stick yet: ${e.message}`;
    said.hidden = false;
    return;
  }
  said.hidden = true;
  const trouble = $("trouble");
  trouble.hidden = !state.trouble;
  trouble.textContent = state.trouble ? `Windows did not answer: ${state.trouble}` : "";
  $("version").textContent = state.version;
  $("who").textContent = `${state.computer} · ${state.edition}${state.runs_from ? ` · from ${state.runs_from}` : ""}`;
  renderStick(state.stick);
  renderJob(state.job);
}

// Make a stick starts only once Flash knows it is not on another computer's stick
let started = false;
async function tick() {
  await refresh();
  if (started || !state) return;
  started = true;
  if (state.stick && !state.stick.home) return;
  scan();
  loadDrives();
}
tick();
setInterval(tick, 1000);
