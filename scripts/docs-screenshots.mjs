// Captures the documentation screenshots (docs/img/*.png and docs/img/en/*.png) from the frontend
// in mock mode, with headless Microsoft Edge driven over the DevTools protocol. No real TV is used:
// outside Tauri the app only talks to its built-in mock devices ("Sala", "Quarto", "Escritório").
//
// Usage (Windows, with the dev server running: `npm run dev`):
//   node scripts/docs-screenshots.mjs pt-BR [shot]   -> docs/img/
//   node scripts/docs-screenshots.mjs en [shot]      -> docs/img/en/
// Env: ROKUDECK_DOCS_URL (default http://localhost:1420), MSEDGE (path to msedge.exe).
// The mock state is set through the same localStorage keys the app reads (rokudeck:mockSettings…).
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { tmpdir } from "node:os";

const [, , LANG = "pt-BR", ONLY] = process.argv;
const BASE = process.env.ROKUDECK_DOCS_URL ?? "http://localhost:1420";
const ROOT = resolve(dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..");
const OUT = join(ROOT, "docs", "img", ...(LANG === "en" ? ["en"] : []));
const EDGE = process.env.MSEDGE ?? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe";
const PORT = 9347 + (LANG === "en" ? 1 : 0);
const PROFILE = join(tmpdir(), `rokudeck-shots-${LANG}-${Date.now()}`);
const W = 1280, H = 720;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
mkdirSync(OUT, { recursive: true });

const pt = LANG !== "en";
const L = {
  settings: pt ? "Configurações" : "Settings",
  goStep: (n) => (pt ? `Ir para o passo ${n}` : `Go to step ${n}`),
  schedules: pt ? "Agendamentos" : "Schedules",
  parental: pt ? "Controle parental" : "Parental control",
  api: pt ? "API local (HTTP)" : "Local API (HTTP)",
  office: "Escritório",
};

const macros = [
  {
    id: "m1", name: pt ? "Netflix na Sala" : "Netflix in the living room", delayMs: 500,
    steps: [{ kind: "key", key: "Home" }, { kind: "wait", ms: 1500 }, { kind: "launchApp", appId: "12", appName: "Netflix" }],
  },
  {
    id: "m2", name: pt ? "Jornal (canal 5.1)" : "News (channel 5.1)", delayMs: 500,
    steps: [{ kind: "key", key: "PowerOn" }, { kind: "wait", ms: 5000 }, { kind: "tuneChannel", channel: "5.1" }],
  },
  {
    id: "m3", name: pt ? "Buscar desenho" : "Search cartoons", delayMs: 400,
    steps: [{ kind: "searchKeyword", keyword: "Bluey", providerId: null, launch: false }],
  },
];

function baseSettings(theme) {
  return {
    language: LANG === "en" ? "en" : "pt-BR",
    theme,
    onboarding: { completed: true },
    updater: { checkOnStartup: false },
    macros: { enabled: true, items: macros },
    history: { enabled: true, retentionDays: 90 },
    schedules: {
      enabled: true,
      rules: [
        { id: "s1", name: pt ? "Ligar de manhã" : "Morning on", enabled: true, serial: "X00000AAAA01", time: "07:00", days: [1, 2, 3, 4, 5], action: { kind: "powerOn" } },
        { id: "s2", name: pt ? "Desligar à noite" : "Night off", enabled: true, serial: "*", time: "23:30", days: [0, 1, 2, 3, 4, 5, 6], action: { kind: "powerOff" } },
        { id: "s3", name: pt ? "Jornal" : "News", enabled: false, serial: "X00000AAAA01", time: "12:55", days: [1, 2, 3, 4, 5], action: { kind: "runMacro", macroId: "m2", macroName: macros[1].name } },
      ],
    },
    parental: {
      enabled: true, action: "home", resetHour: 0,
      rules: [
        { id: "p1", serial: "X00000BBBB02", appId: "837", appName: "YouTube", dailyMinutes: 90, enabled: true },
        { id: "p2", serial: "*", appId: "291097", appName: "Disney+", dailyMinutes: 120, enabled: true },
      ],
    },
    notifications: { enabled: true },
    localApi: { enabled: true, port: 8765, bindLan: false, token: "dev-mock-token-not-a-secret-0123456789abcdef" },
    mqtt: { enabled: true, host: "homeassistant.local", port: 1883, username: "rokudeck", password: "", tls: false, baseTopic: "rokudeck", haDiscovery: true },
  };
}

// Each shot: settings overrides + page actions (JS run in the page, may be async).
const shots = [
  { name: "now-dark", theme: "dark" },
  { name: "now-light", theme: "light" },
  { name: "apps", act: `click('#tab-apps')` },
  { name: "search-links", act: `click('#tab-search')` },
  { name: "channels", act: `click('#tab-channels')` },
  { name: "offline", act: `clickText('${L.office}')` },
  { name: "macros", act: `click('#tab-macros')` },
  { name: "usage", act: `click('#tab-usage'); await wait(1200)` },
  { name: "settings", act: `click('aside button[aria-label="${L.settings}"]')` },
  { name: "settings-schedules", act: `click('aside button[aria-label="${L.settings}"]'); await wait(500); section('${L.schedules}')` },
  { name: "settings-parental", act: `click('aside button[aria-label="${L.settings}"]'); await wait(500); section('${L.parental}')` },
  { name: "settings-integrations", act: `click('aside button[aria-label="${L.settings}"]'); await wait(500); section('${L.api}')` },
  { name: "onboarding", patch: { onboarding: { completed: false } }, act: `await wait(500); click('[aria-label="${L.goStep(1)}"]')` },
  { name: "onboarding-network", patch: { onboarding: { completed: false } }, act: `await wait(500); click('[aria-label="${L.goStep(2)}"]')` },
  { name: "onboarding-tv", patch: { onboarding: { completed: false } }, act: `await wait(500); click('[aria-label="${L.goStep(3)}"]')` },
  { name: "onboarding-find", patch: { onboarding: { completed: false } }, act: `await wait(500); click('[aria-label="${L.goStep(4)}"]')` },
];

const helpers = `
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  function click(sel) { const el = document.querySelector(sel); if (!el) throw new Error('no ' + sel); el.click(); }
  function clickText(text) {
    const el = [...document.querySelectorAll('aside button, aside [role=button], aside li')].find((e) => e.textContent.trim().startsWith(text));
    if (!el) throw new Error('no text ' + text); el.click();
  }
  function section(title) {
    const h = [...document.querySelectorAll('[role=dialog] h3')].find((e) => e.textContent.trim() === title);
    if (!h) throw new Error('no section ' + title + ' in ' + [...document.querySelectorAll('[role=dialog] h3')].map(e=>e.textContent.trim()).join('|'));
    const sec = h.closest('section'); const box = sec.parentElement;
    box.scrollTop = sec.offsetTop - box.offsetTop - 12;
  }
`;

const edge = spawn(EDGE, [
  "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run", "--no-default-browser-check",
  `--remote-debugging-port=${PORT}`, `--user-data-dir=${PROFILE}`, `--window-size=${W},${H}`,
  `--lang=${LANG}`, "about:blank",
], { stdio: "ignore" });

let ws, nextId = 1;
const pending = new Map();
const listeners = [];
function send(method, params = {}) {
  const id = nextId++;
  ws.send(JSON.stringify({ id, method, params }));
  return new Promise((res, rej) => pending.set(id, { res, rej }));
}
function once(method) {
  return new Promise((res) => listeners.push({ method, res }));
}

try {
  let target;
  for (let i = 0; i < 50 && !target; i++) {
    await sleep(200);
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      target = list.find((t) => t.type === "page");
    } catch {}
  }
  if (!target) throw new Error("Edge did not start");
  ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener("open", r));
  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.id && pending.has(msg.id)) {
      const p = pending.get(msg.id); pending.delete(msg.id);
      msg.error ? p.rej(new Error(msg.error.message)) : p.res(msg.result);
    } else if (msg.method) {
      if (msg.method === "Runtime.exceptionThrown") console.log("EXC", msg.params.exceptionDetails.exception?.description?.slice(0, 400));
      if (msg.method === "Runtime.consoleAPICalled" && (msg.params.type === "error" || msg.params.type === "warning")) console.log("CONSOLE", msg.params.args.map((a) => a.value ?? a.description).join(" ").slice(0, 400));
      for (let i = listeners.length - 1; i >= 0; i--) if (listeners[i].method === msg.method) { listeners[i].res(msg.params); listeners.splice(i, 1); }
    }
  });
  await send("Page.enable");
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: W, height: H, deviceScaleFactor: 1, mobile: false });
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });

  const nav = async (url) => { const l = once("Page.loadEventFired"); await send("Page.navigate", { url }); await l; };
  const evaluate = async (expr) => {
    const r = await send("Runtime.evaluate", { expression: `(async () => { ${helpers}; ${expr} })()`, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result?.value;
  };

  for (const s of shots) {
    if (ONLY && s.name !== ONLY) continue;
    const theme = s.theme ?? "dark";
    const settings = { ...baseSettings(theme), ...(s.patch ?? {}) };
    await nav(BASE + "/");
    await evaluate(`localStorage.clear(); localStorage.setItem('rokudeck:mockSettings', ${JSON.stringify(JSON.stringify(settings))}); localStorage.setItem('rokudeck:theme', '${theme}'); localStorage.setItem('rokudeck:lastSerial', 'X00000AAAA01');`);
    await nav(BASE + "/");
    await sleep(3500); // mock discovery + first status
    if (s.act) await evaluate(s.act);
    await sleep(1200);
    await evaluate(`document.activeElement && document.activeElement.blur && document.activeElement.blur()`);
    const shot = await send("Page.captureScreenshot", { format: "png" });
    const file = join(OUT, `${s.name}.png`);
    writeFileSync(file, Buffer.from(shot.data, "base64"));
    console.log("ok", file);
  }
} finally {
  try { ws?.close(); } catch {}
  edge.kill();
  await sleep(800);
  try { rmSync(PROFILE, { recursive: true, force: true }); } catch {}
}
