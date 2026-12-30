// SPDX-License-Identifier: MIT OR Apache-2.0
// The client's main views at the window sizes and display scales operators run it at, in light
// and dark, for a design review: the same example world as the manual's screenshots.
//
//     NODE_PATH=$(npm root -g) node tools/manual/look.mjs OUT_DIR [VIEW…]
//
// Each picture is OUT_DIR/<view>-<size>-<scheme>.png. The sizes are a 1280 × 800 window at 100 %,
// a full-screen 1920 × 1080 display at 125 % (1536 × 864 in CSS pixels, Windows' default for
// such a screen) and a full-screen 1920 × 1080 at 100 %.

import {mkdirSync} from "node:fs";
import {join} from "node:path";
import {createRequire} from "node:module";
import {CLIENT_UI, T, clientApi, clientWorld, open, spreadLog} from "./screens.mjs";

const require = createRequire(import.meta.url);
const {chromium} = require("playwright");

const SIZES = [
  {name: "1280", width: 1280, height: 800, scale: 1},
  {name: "1920at125", width: 1536, height: 864, scale: 1.25},
  {name: "1920", width: 1920, height: 1080, scale: 1},
];

const operator = () => clientWorld({state: {me: {address: "facundo@radiopost.org",
  operator: "KK4ODA", expires: T + 63 * 86400}}, operator: true, hf: true});

// each view: the world it needs, and how to get there from the window as it opens
const VIEWS = {
  inbox: {world: () => clientWorld({hf: true}), go: async () => {}},
  reader: {world: () => clientWorld(), go: async (p) => { await p.locator("#rows tr").first().click(); }},
  compose: {world: () => clientWorld(), go: async (p) => { await p.click("#write"); }},
  gateways: {world: () => clientWorld({hf: true}), go: async (p) => {
    await p.click("#gateways-open");
    await p.evaluate(() => { document.getElementById("map-card").open = false; });
  }},
  "gateways-vhf": {world: () => clientWorld({vhf: true}), go: async (p) => {
    await p.click("#gateways-open");
    await p.evaluate(() => {
      document.getElementById("map-card").open = false;
      document.getElementById("area-card").open = false;
    });
  }},
  "gateways-map": {world: () => clientWorld({hf: true}), go: async (p) => { await p.click("#gateways-open"); }},
  recent: {world: () => clientWorld(), go: async (p) => {
    await p.click("#gateways-open");
    await p.click("[data-gview=recent]");
  }},
  waiting: {world: () => clientWorld(), go: async (p) => { await p.click("[data-folder=waiting]"); }},
  outbox: {world: () => clientWorld(), go: async (p) => { await p.click("[data-folder=outbox]"); }},
  addresses: {world: () => clientWorld(), go: async (p) => { await p.click("[data-folder=addresses]"); }},
  alerts: {world: () => clientWorld({hf: true}), go: async (p) => { await p.click("[data-folder=alerts]"); }},
  reports: {world: () => clientWorld(), go: async (p) => { await p.click("[data-folder=reports]"); }},
  setup: {world: () => clientWorld(), go: async (p) => { await p.click("#setup-open"); }},
  desk: {world: operator, go: async (p) => { await p.click("#office-open"); }},
};

const [out, ...wanted] = process.argv.slice(2);
if (!out) throw new Error("usage: look.mjs OUT_DIR [VIEW…]");
mkdirSync(out, {recursive: true});
const sizes = (process.env.LOOK_SIZES || "").split(",").filter(Boolean);
const schemes = (process.env.LOOK_SCHEMES || "light,dark").split(",");
const browser = await chromium.launch();
try {
  for (const [name, view] of Object.entries(VIEWS)) {
    if (wanted.length && !wanted.includes(name)) continue;
    for (const size of SIZES) {
      if (sizes.length && !sizes.includes(size.name)) continue;
      for (const scheme of schemes) {
        const {page, context} = await open(browser, {ui: CLIENT_UI, api: clientApi(view.world()),
          width: size.width, height: size.height, scale: size.scale, scheme});
        await spreadLog(page, "log", T - 1300, 19);
        await view.go(page);
        await page.waitForTimeout(500);
        const path = join(out, `${name}-${size.name}-${scheme}.png`);
        await page.screenshot({path});
        console.log(path);
        await context.close();
      }
    }
  }
} finally {
  await browser.close();
}
