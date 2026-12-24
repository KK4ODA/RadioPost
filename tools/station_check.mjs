// SPDX-License-Identifier: MIT OR Apache-2.0
// Checks RadioPost Gateway's station window (docs/design/10-station-mode.md §6, §8, §10, §12 and §14, W1 to W14) in
// headless Chromium against a real `radiopost-gateway panel` on an empty folder, with the real
// `radiopost` client enrolling and applying at the station's post office. Nothing reaches the
// Internet: the station's name is 127.0.0.1, so no hosts line is needed.
//
//   cargo build -p radiopost-gateway -p radiopost-client   (in core/)
//   NODE_PATH=$(npm root -g) node tools/station_check.mjs [--bin core/target/debug]
//
// It prints each criterion with PASS or FAIL and exits 1 on any failure.

import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "node:net";
import { createRequire } from "node:module";

const { chromium } = createRequire(import.meta.url)("playwright");

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const binAt = process.argv.indexOf("--bin");
const bin = resolve(binAt > 0 ? process.argv[binAt + 1] : join(root, "core/target/debug"));
const gatewayBin = join(bin, "radiopost-gateway");
const clientBin = join(bin, "radiopost");
const ui = join(root, "app/gateway/ui");

const results = [];
function check(id, ok, said) {
  results.push([id, ok]);
  console.log(`${ok ? "PASS" : "FAIL"} ${id}: ${said}`);
}

const freePort = () => new Promise((done) => {
  const s = createServer();
  s.listen(0, "127.0.0.1", () => { const p = s.address().port; s.close(() => done(p)); });
});

const scratch = mkdtempSync(join(tmpdir(), "station-check-"));
const children = [];
function panel(dir, port, env = {}) {
  const child = spawn(gatewayBin, ["--dir", dir, "panel", "--port", String(port), "--ui", ui],
    {stdio: ["ignore", "pipe", "pipe"],
     env: {...process.env, RADIOPOST_HOME: join(scratch, "nohome"), ...env}});
  children.push(child);
  return new Promise((done, fail) => {
    child.stdout.on("data", (d) => { if (String(d).includes("the panel is at")) done(child); });
    child.on("exit", (c) => fail(new Error(`the panel ended (${c})`)));
    setTimeout(() => fail(new Error("the panel did not start")), 15000);
  });
}
function client(home, ...args) {
  try {
    return {ok: true, out: execFileSync(clientBin, ["--home", home, ...args],
      {encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: 60000})};
  } catch (e) {
    return {ok: false, out: `${e.stdout || ""}${e.stderr || ""}`};
  }
}

const browser = await chromium.launch();
try {
  // ---- the station ----
  const dir = join(scratch, "gateway");
  const port = await freePort();
  await panel(dir, port);
  const page = await browser.newPage();
  page.on("dialog", (d) => d.accept());
  await page.goto(`http://127.0.0.1:${port}/`);

  // W1
  await page.waitForSelector("#station-go:not([hidden])", {timeout: 10000});
  await page.click("#station-go");
  check("W1", await page.isVisible("#station-form"),
    "an empty folder offers a station with no Internet, and the tutorial opens");

  // W2: suggestions, then a refusal that makes nothing
  await page.fill("#station-form [name=operator]", "N0CALL");
  await page.dispatchEvent("#station-form [name=operator]", "input");
  const domain = await page.inputValue("#station-form [name=domain]");
  const callsign = await page.inputValue("#station-form [name=callsign]");
  const local = await page.inputValue("#station-form [name=local]");
  await page.fill("#station-form [name=station_name]", "127.0.0.1");
  await page.fill("#station-form [name=operator_name]", "Station Operator");
  await page.fill("#station-form [name=grid]", "EM73");
  await page.fill("#station-form [name=local]", "bad address");
  await page.click("#station-make");
  await page.waitForSelector("#toast:not([hidden])");
  const refusal = await page.textContent("#toast");
  const stateAfter = await (await page.request.get(`http://127.0.0.1:${port}/api/state`)).json();
  check("W2", domain === "field.n0call.org" && callsign === "N0CALL-10" && local === "n0call"
    && /address|@/i.test(refusal) && !stateAfter.settings && !stateAfter.station,
    `suggested ${domain}, ${callsign}, ${local}; a bad address refused ("${refusal}") with nothing made`);

  // W3
  await page.fill("#station-form [name=local]", "n0call");
  await page.click("#station-make");
  await page.waitForSelector("#station-made:not([hidden])", {timeout: 20000});
  const code = (await page.textContent("#sm-code")).trim();
  const base = (await page.textContent("#sm-base")).trim();
  const fingerprint = (await page.textContent("#sm-fingerprint")).trim();
  await page.click("#station-done");
  await page.waitForSelector("#users-card:not([hidden])", {timeout: 10000});
  const registration = await page.textContent("#registration");
  check("W3", code.length >= 8 && base === "http://127.0.0.1:8770/rp/v1"
    && /^[0-9a-f]{4}( [0-9a-f]{4}){3}$/i.test(fingerprint)
    && registration.includes("n0call@field.n0call.org"),
    `code ${code.length} characters, ${base}, fingerprint "${fingerprint}", "${registration}"`);

  // W4
  const opHome = join(scratch, "operator");
  const enrolled = client(opHome, "enroll", "--address", "n0call@field.n0call.org",
    "--operator", "N0CALL", "--code", code, "--post-office", base);
  await page.click("#users-open");
  await page.waitForFunction(() => document.querySelector("#account-rows")
    ?.textContent.includes("n0call@field.n0call.org"));
  await page.waitForTimeout(300);
  const opRows = await page.$$eval("#account-rows tr", (rows) => rows.map((r) => r.textContent));
  const opDevices = opRows.filter((t) => t.includes("Revoke") && t.includes("N0CALL")).length;
  check("W4", enrolled.ok && opDevices === 1,
    `the operator's client enrolled (${enrolled.ok ? "ok" : enrolled.out.trim()}); ${opDevices} device row under N0CALL`);

  // W5: a code and its card, printed alone; the code enrolls a second client and is used up
  await page.fill("#user-form [name=name]", "Ana Field");
  await page.fill("#user-form [name=operator]", "N0ANA");
  await page.fill("#user-form [name=local]", "ana");
  await page.click("#user-form button[type=submit]");
  await page.waitForSelector("#user-card:not([hidden])");
  const card = {
    code: (await page.textContent("#uc-code")).trim(),
    address: (await page.textContent("#uc-address")).trim(),
    base: (await page.textContent("#uc-base")).trim(),
    fingerprint: (await page.textContent("#uc-fingerprint")).trim(),
  };
  await page.emulateMedia({media: "print"});
  const printed = await page.evaluate(() => {
    const seen = (el) => getComputedStyle(el).visibility === "visible" && el.getClientRects().length > 0;
    const card = document.querySelector("#user-card");
    const others = [...document.querySelectorAll("body *")]
      .filter((el) => !card.contains(el) && !el.contains(card) && seen(el) && el.textContent.trim());
    return {card: seen(document.querySelector("#uc-code")), others: others.map((e) => e.id || e.tagName)};
  });
  await page.emulateMedia({media: "screen"});
  await page.waitForFunction(() => document.querySelector("#code-rows")?.textContent.includes("ana@"));
  const anaHome = join(scratch, "ana");
  const anaEnrolled = client(anaHome, "enroll", "--address", card.address, "--operator", "N0ANA",
    "--code", card.code, "--post-office", card.base);
  await page.evaluate(() => document.querySelector("#users-open").click());
  await page.evaluate(() => document.querySelector("#users-open").click());
  await page.waitForFunction(() => document.querySelector("#account-rows")?.textContent.includes("ana@field.n0call.org")
    && !document.querySelector("#code-rows")?.textContent.includes("ana@"), null, {timeout: 10000})
    .catch(() => {});
  const codeGone = !(await page.textContent("#code-rows")).includes("ana@");
  check("W5", card.address === "ana@field.n0call.org" && card.base === base
    && card.fingerprint === fingerprint && card.code.length >= 8 && printed.card
    && printed.others.length === 0 && anaEnrolled.ok && codeGone,
    `card for ${card.address}; printed alone: ${printed.card && printed.others.length === 0} (${printed.others.slice(0, 5).join(", ")}); `
    + `enrolled: ${anaEnrolled.ok ? "ok" : anaEnrolled.out.trim()}; code used up: ${codeGone}`);

  // W6: an application, approved
  const bobHome = join(scratch, "bob");
  const applied = client(bobHome, "apply", "--address", "bob@field.n0call.org", "--operator", "N0BOB",
    "--name", "Bob Field", "--contact", "bob@n0call.org", "--post-office", base);
  await page.evaluate(() => { document.querySelector("#users-open").click(); document.querySelector("#users-open").click(); });
  await page.waitForFunction(() => document.querySelector("#application-rows")?.textContent.includes("bob@"),
    null, {timeout: 10000}).catch(() => {});
  const listedApp = (await page.textContent("#application-rows")).includes("bob@");
  if (listedApp) await page.click("#application-rows button.primary");
  await page.waitForFunction(() => !document.querySelector("#application-rows")?.textContent.includes("bob@"),
    null, {timeout: 10000}).catch(() => {});
  const gone = !(await page.textContent("#application-rows")).includes("bob@");
  const kept = client(bobHome, "application");
  const bobWho = client(bobHome, "whoami");
  check("W6", applied.ok && listedApp && gone && kept.ok && bobWho.out.includes("bob@field.n0call.org"),
    `applied: ${applied.ok ? "ok" : applied.out.trim()}; listed: ${listedApp}; approved and gone: ${gone}; `
    + `whoami: ${bobWho.out.trim()}`);

  // W7: revoke Ana's device
  const anaRow = page.locator("#account-rows tr", {hasText: "N0ANA"});
  await anaRow.locator("button").click();
  await page.waitForFunction(() => !document.querySelector("#account-rows")?.textContent.includes("N0ANA"),
    null, {timeout: 10000}).catch(() => {});
  const anaGone = !(await page.textContent("#account-rows")).includes("N0ANA");
  check("W7", anaGone, `Ana's device revoked and gone from the list: ${anaGone}`);

  // W9: backups to a folder
  const stick = join(scratch, "stick");
  mkdirSync(stick);
  const passphrase = "correct horse battery";
  await page.fill("#backup-form [name=folder]", stick);
  await page.fill("#backup-form [name=passphrase]", passphrase);
  await page.fill("#backup-form [name=again]", passphrase);
  await page.click("#backup-form button[type=submit]");
  await page.waitForFunction(() => document.querySelector("#backup-state")?.textContent.includes("once a day"),
    null, {timeout: 10000}).catch(() => {});
  await page.click("#backup-now");
  await page.waitForFunction(() => document.querySelector("#backup-state")?.textContent.includes("Last backup"),
    null, {timeout: 15000}).catch(() => {});
  const backupLine = await page.textContent("#backup-state");
  const written = readdirSync(stick).filter((n) => n.endsWith(".rpbackup"));
  check("W9", written.length === 1 && backupLine.includes(stick) && backupLine.includes(written[0]),
    `files in the folder: ${written.join(", ") || "none"}; the box says: ${backupLine}`);
  const stationPrint = (await (await page.request.get(`http://127.0.0.1:${port}/api/users`)).json()).fingerprint;

  // W10: restored into an empty folder, with the first station stopped (they share a port)
  children[0].kill();
  await new Promise((done) => children[0].once("exit", done));
  const again = join(scratch, "restored");
  const port3 = await freePort();
  await panel(again, port3);
  const page3 = await browser.newPage();
  await page3.goto(`http://127.0.0.1:${port3}/`);
  await page3.waitForSelector("#restore-go:not([hidden])", {timeout: 10000});
  await page3.click("#restore-go");
  await page3.setInputFiles("#restore-form [name=file]", join(stick, written[0]));
  await page3.fill("#restore-form [name=passphrase]", "a wrong passphrase");
  await page3.click("#restore-make");
  await page3.waitForSelector("#toast.bad:not([hidden])", {timeout: 15000}).catch(() => {});
  const wrongSaid = await page3.textContent("#toast");
  await page3.fill("#restore-form [name=passphrase]", passphrase);
  await page3.click("#restore-make");
  await page3.waitForSelector("#users-card:not([hidden])", {timeout: 20000}).catch(() => {});
  const restored = await (await page3.request.get(`http://127.0.0.1:${port3}/api/users`)).json();
  check("W10", wrongSaid.includes("passphrase") && restored.fingerprint === stationPrint
    && await page3.isVisible("#users-card"),
    `a wrong passphrase: ${wrongSaid}; the fingerprint ${restored.fingerprint} against ${stationPrint}`);

  // W11: the headless panel has no Start with the computer
  const login = await (await page3.request.get(`http://127.0.0.1:${port3}/api/start-at-login`)).json();
  const rowHidden = await page3.locator("#login-row").evaluate((e) => e.hidden);
  check("W11", login.available === false && rowHidden,
    `available: ${login.available}; the box hidden: ${rowHidden}`);

  // W12: a station named .local, found by the client's Getting started (design 10 §9)
  const nearDir = join(scratch, "near");
  const nearPort = await freePort();
  await panel(nearDir, nearPort);
  const post = (path, data) => page.request.post(`http://127.0.0.1:${nearPort}${path}`,
    {headers: {"X-RadioPost": "1", "Content-Type": "application/json"}, data});
  const madeNear = await post("/api/station", {domain: "near.n0call.org", station_name: "w12-station.local",
    operator: "N0CALL", operator_address: "n0call@near.n0call.org", operator_name: "Station Operator",
    callsign: "N0CALL-12", modem: "127.0.0.1:9", operator_checks_rules: true, api_port: await freePort()});
  const nearUsers = await (await page.request.get(`http://127.0.0.1:${nearPort}/api/users`)).json();
  const nearCard = await (await post("/api/users/code",
    {address: "ruth@near.n0call.org", operator: "WD5EMA"})).json();
  const clientPort = await freePort();
  const clientHome = join(scratch, "ruth-near");
  const clientChild = spawn(clientBin, ["--home", clientHome, "panel", "--port", String(clientPort),
    "--ui", join(root, "app/ui")], {stdio: ["ignore", "pipe", "pipe"]});
  children.push(clientChild);
  await new Promise((done, fail) => {
    clientChild.stdout.on("data", (d) => { if (String(d).includes("the panel is at")) done(); });
    setTimeout(() => fail(new Error("the client's panel did not start")), 15000);
  });
  const cpage = await browser.newPage();
  await cpage.goto(`http://127.0.0.1:${clientPort}/`);
  await cpage.waitForSelector("#start:not([hidden])");
  await cpage.check('input[name=sa-join][value=near]');
  await cpage.click("#sa-near-find");
  await cpage.waitForSelector("#sa-near-list label", {timeout: 15000});
  const listedNear = await cpage.locator("#sa-near-list").innerText();
  await cpage.locator("#sa-near-list label", {hasText: "w12-station.local"}).locator("input").check();
  await cpage.fill("#sa-name", "ruth");
  await cpage.fill("#sa-call", "WD5EMA");
  await cpage.fill("#sa-code", nearCard.code || "");
  // a fingerprint that is not the card's: refused, nothing kept, the code not spent
  await cpage.fill("#sa-near-fp", "0123 4567 89ab cdef");
  await cpage.click("#sa-go");
  await cpage.waitForTimeout(2000);
  const wrongFp = await (await cpage.request.get(`http://127.0.0.1:${clientPort}/api/state`)).json();
  const refusedFp = !wrongFp.me;
  await cpage.fill("#sa-near-fp", nearUsers.fingerprint || "");
  await cpage.click("#sa-go");
  await cpage.waitForTimeout(3000);
  const enrolledNear = await (await cpage.request.get(`http://127.0.0.1:${clientPort}/api/state`)).json();
  check("W12", refusedFp && madeNear.status() === 200 && listedNear.includes("near.n0call.org at w12-station.local")
    && enrolledNear.me && enrolledNear.me.address === "ruth@near.n0call.org",
    `a wrong fingerprint refused: ${refusedFp}; station made: ${madeNear.status()}; listed: ${JSON.stringify(listedNear)}; enrolled as ${enrolledNear.me && enrolledNear.me.address}`);

  // W13: the local link on the station's Wi-Fi (design 10 §11); ports of its own, since every
  // station above holds the default ones
  const linkEnv = {RADIOPOST_LOCAL_LINK_PORT: String(await freePort()),
    RADIOPOST_STATION_LINK_PORT: String(await freePort())};
  const airPort = await freePort();
  const air = spawn(join(bin, "rpmi-loopback"), ["--station", `N0CALL-13@127.0.0.1:${airPort}`,
    "--station", `N0CALL@127.0.0.1:${await freePort()}`], {stdio: "ignore"});
  children.push(air);
  await new Promise((done) => setTimeout(done, 500));
  const wifiDir = join(scratch, "wifi");
  const wifiPort = await freePort();
  await panel(wifiDir, wifiPort, linkEnv);
  const wpost = (path, data) => page.request.post(`http://127.0.0.1:${wifiPort}${path}`,
    {headers: {"X-RadioPost": "1", "Content-Type": "application/json"}, data});
  const madeWifi = await wpost("/api/station", {domain: "wifi.n0call.org", station_name: "w13-station.local",
    operator: "N0CALL", operator_address: "n0call@wifi.n0call.org", operator_name: "Station Operator",
    callsign: "N0CALL-13", modem: `127.0.0.1:${airPort}`, operator_checks_rules: true,
    api_port: await freePort()});
  await wpost("/api/start", {});
  const wifiUsers = await (await page.request.get(`http://127.0.0.1:${wifiPort}/api/users`)).json();
  const wifiCard = await (await wpost("/api/users/code",
    {address: "lena@wifi.n0call.org", operator: "WD5EMA"})).json();
  const anaPort = await freePort();
  const anaChild = spawn(clientBin, ["--home", join(scratch, "lena-wifi"), "panel", "--port", String(anaPort),
    "--ui", join(root, "app/ui")], {stdio: ["ignore", "pipe", "pipe"],
     // a laptop: no gateway on its own computer, so the loopback end is off for it
     env: {...process.env, ...linkEnv, RADIOPOST_LOCAL_LINK_PORT: "0"}});
  children.push(anaChild);
  await new Promise((done, fail) => {
    anaChild.stdout.on("data", (d) => { if (String(d).includes("the panel is at")) done(); });
    setTimeout(() => fail(new Error("the client's panel did not start")), 15000);
  });
  const apage = await browser.newPage();
  await apage.goto(`http://127.0.0.1:${anaPort}/`);
  await apage.waitForSelector("#start:not([hidden])");
  await apage.check('input[name=sa-join][value=near]');
  await apage.click("#sa-near-find");
  await apage.waitForSelector("#sa-near-list label", {timeout: 15000});
  await apage.locator("#sa-near-list label", {hasText: "w13-station.local"}).locator("input").check();
  await apage.fill("#sa-name", "lena");
  await apage.fill("#sa-call", "WD5EMA");
  await apage.fill("#sa-code", wifiCard.code || "");
  await apage.fill("#sa-near-fp", wifiUsers.fingerprint || "");
  await apage.click("#sa-go");
  await apage.waitForTimeout(3000);
  // the page asks the modem's name, and so for the station's gateway, when it opens; the
  // question whether to listen is answered first
  await apage.request.post(`http://127.0.0.1:${anaPort}/api/asked`, {headers: {"X-RadioPost": "1"}});
  await apage.goto(`http://127.0.0.1:${anaPort}/`);
  await apage.fill("#callsign", "N0CALL-13");
  let saidWifi = "";
  for (let i = 0; i < 40 && !saidWifi.includes("Wi-Fi"); i++) {
    await apage.waitForTimeout(500);
    saidWifi = await apage.locator("#radio-at").innerText().catch(() => "");
  }
  const anaApi = (path, data) => apage.request.post(`http://127.0.0.1:${anaPort}${path}`,
    {headers: {"X-RadioPost": "1", "Content-Type": "application/json"}, data});
  const composed = await anaApi("/api/compose", {to: "n0call@wifi.n0call.org",
    subject: "Water at the school", body: "The school has drinking water until 6 pm.\n"});
  await apage.click("#call");
  let anaState = {};
  for (let i = 0; i < 60; i++) {
    await apage.waitForTimeout(500);
    anaState = await (await apage.request.get(`http://127.0.0.1:${anaPort}/api/state`)).json();
    if (anaState.counts && anaState.counts.outbox === 0 && anaState.counts.sent > 0) break;
  }
  check("W13", madeWifi.status() === 200 && composed.status() === 200 && saidWifi.includes("Wi-Fi")
    && anaState.counts && anaState.counts.outbox === 0 && anaState.counts.sent > 0,
    `station made: ${madeWifi.status()}; said: ${JSON.stringify(saidWifi)}; composed: ${composed.status()}; counts: ${JSON.stringify(anaState.counts)}`);

  // W14: accounts at the station's computer (design 10 §13): Lena shares her client, adds Ruth
  // with a code from the Users page, and each signs in with a passcode of their own
  const ruthCard = await (await wpost("/api/users/code",
    {address: "ruth@wifi.n0call.org", operator: "KK4ODA"})).json();
  await apage.goto(`http://127.0.0.1:${anaPort}/`);
  // the accounts are listed once the page has read the state
  await apage.waitForFunction(() => document.querySelector("#who").textContent.includes("@"));
  await apage.click("#setup-open");
  await apage.click("#share-open");
  await apage.fill('#share-codes input[name="p1"]', "lena-pass");
  await apage.fill('#share-codes input[name="p1again"]', "lena-pass");
  await apage.click("#share-go");
  await apage.waitForSelector("#signin:not([hidden])", {timeout: 15000});
  const listed = await apage.locator("#signin-list").innerText();
  await apage.click("#adduser-open");
  await apage.fill('#adduser input[name="name"]', "Ruth");
  await apage.fill('#adduser input[name="operator"]', "KK4ODA");
  await apage.fill('#adduser input[name="address"]', "ruth@wifi.n0call.org");
  await apage.fill('#adduser input[name="code"]', ruthCard.code || "");
  await apage.fill('#adduser input[name="passcode"]', "ruth-pass");
  await apage.fill('#adduser input[name="again"]', "ruth-pass");
  await apage.click('#adduser button[type="submit"]');
  await apage.waitForSelector("#sign-out:not([hidden])", {timeout: 30000});
  const asRuth = await (await apage.request.get(`http://127.0.0.1:${anaPort}/api/state`)).json();
  const signIn = async (who, passcode) => {
    await apage.click("#sign-out");
    await apage.waitForSelector("#signin:not([hidden])", {timeout: 15000});
    await apage.locator("#signin-list button", {hasText: who}).click();
    await apage.fill('#signin-form input[name="passcode"]', passcode);
    await apage.click('#signin-form button[type="submit"]');
    await apage.waitForSelector("#sign-out:not([hidden])", {timeout: 15000});
  };
  const callAndWait = async (done) => {
    await apage.fill("#callsign", "N0CALL-13");
    await apage.click("#call");
    let st = {};
    for (let i = 0; i < 60; i++) {
      await apage.waitForTimeout(500);
      st = await (await apage.request.get(`http://127.0.0.1:${anaPort}/api/state`)).json();
      if (st.activity && st.activity.state === "idle" && done(st)) break;
    }
    return st;
  };
  await signIn("WD5EMA", "lena-pass");
  await anaApi("/api/compose", {to: "ruth@wifi.n0call.org", subject: "Shelter list",
    body: "The shelter list is on the board by the door.\n"});
  const lenaSent = await callAndWait((st) => st.counts.outbox === 0);
  await signIn("Ruth", "ruth-pass");
  const ruthState = await callAndWait((st) => st.counts.inbox > 0);
  const ruthInbox = await (await apage.request.get(`http://127.0.0.1:${anaPort}/api/folder?name=inbox`)).json();
  const ruthSent = await (await apage.request.get(`http://127.0.0.1:${anaPort}/api/folder?name=sent`)).json();
  const menuHidden = await apage.locator("#who-pick").evaluate((e) => e.hidden);
  check("W14", listed.includes("WD5EMA") && asRuth.signed_in && asRuth.me
    && asRuth.me.address === "ruth@wifi.n0call.org" && lenaSent.counts.outbox === 0
    && Array.isArray(ruthInbox) && ruthInbox.some((m) => m.subject === "Shelter list")
    && Array.isArray(ruthSent) && ruthSent.length === 0 && menuHidden,
    `listed: ${JSON.stringify(listed)}; added as ${asRuth.me && asRuth.me.address}; Lena's outbox ${lenaSent.counts && lenaSent.counts.outbox}; Ruth's inbox ${JSON.stringify((ruthInbox || []).map?.((m) => m.subject))}, sent ${ruthSent.length}, inbox count ${ruthState.counts && ruthState.counts.inbox}; no callsign menu: ${menuHidden}`);

  // W8: a gateway without a post office of its own
  const plain = join(scratch, "plain");
  execFileSync(gatewayBin, ["--dir", plain, "init", "--callsign", "N0CALL-5", "--modem", "127.0.0.1:9"],
    {stdio: "ignore"});
  const port2 = await freePort();
  await panel(plain, port2);
  const page2 = await browser.newPage();
  await page2.goto(`http://127.0.0.1:${port2}/`);
  await page2.waitForSelector("#state:not(:empty)");
  await page2.waitForTimeout(1500);
  const noCard = !(await page2.isVisible("#users-card")) && !(await page2.isVisible("#station-go"));
  const refused = await page2.request.post(`http://127.0.0.1:${port2}/api/station`, {
    headers: {"X-RadioPost": "1", "Content-Type": "application/json"},
    data: {domain: "x.n0call.org", station_name: "127.0.0.1", operator: "N0CALL",
           operator_address: "n0call@x.n0call.org", callsign: "N0CALL-6", modem: "127.0.0.1:9"},
  });
  check("W8", noCard && refused.status() === 400,
    `no Users card or station button: ${noCard}; POST /api/station answered ${refused.status()}`);
} finally {
  await browser.close();
  for (const c of children) c.kill();
  rmSync(scratch, {recursive: true, force: true});
}
const failed = results.filter(([, ok]) => !ok).length;
console.log(failed ? `${failed} of ${results.length} failed` : `all ${results.length} pass`);
process.exit(failed ? 1 : 0);
