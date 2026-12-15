// Infra dos testes E2E (issue #19): sobe o servidor ECP falso, inicia o app via
// tauri-driver (WebDriver) com os ganchos ROKUDECK_E2E_* e oferece helpers.
// Ver e2e/README.md.
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { Builder, By, Capabilities, until } from "selenium-webdriver";
import { startFakeRoku } from "./fake-roku/server.mjs";

const ROOT = path.resolve(fileURLToPath(new URL(".", import.meta.url)), "..");
const EXE = process.platform === "win32" ? ".exe" : "";

/** Binário do app (build de debug com o frontend embutido: `npm run test:e2e:build`). */
export const APP_PATH = process.env.ROKUDECK_E2E_APP ?? path.join(ROOT, "src-tauri", "target", "debug", `rokudeck${EXE}`);
const TAURI_DRIVER = process.env.TAURI_DRIVER ?? path.join(os.homedir(), ".cargo", "bin", `tauri-driver${EXE}`);
const DRIVER_PORT = Number(process.env.TAURI_DRIVER_PORT ?? 4444);
/** Pasta com capturas de tela, HTML e logs do app (enviada como artefato no CI). */
export const ARTIFACTS = path.join(ROOT, "e2e", "artifacts");

/** Configurações de teste: guia concluído, sem checar atualização, em português. */
export const SEED_READY = {
  language: "pt-BR",
  onboarding: { completed: true, completedVersion: "e2e" },
  updater: { checkOnStartup: false },
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function killTree(child) {
  if (!child || child.exitCode !== null) return;
  if (process.platform === "win32") spawnSync("taskkill", ["/pid", String(child.pid), "/T", "/F"], { stdio: "ignore" });
  else child.kill();
}

async function waitForDriver(child, timeoutMs = 20000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (child.spawnError) throw new Error(`não foi possível iniciar o tauri-driver (${TAURI_DRIVER}): ${child.spawnError.message}`);
    if (child.exitCode !== null) throw new Error(`tauri-driver encerrou com código ${child.exitCode}`);
    try {
      await fetch(`http://127.0.0.1:${DRIVER_PORT}/status`);
      return;
    } catch {
      await sleep(250);
    }
  }
  throw new Error(`tauri-driver não respondeu na porta ${DRIVER_PORT}`);
}

/**
 * Sobe um servidor ECP falso e o app apontado para ele, com pasta de dados temporária.
 * @param {{ name: string, seed?: object | null }} opts `seed` vira o settings.json inicial (null = primeira execução).
 */
export async function launchApp({ name, seed = SEED_READY }) {
  if (!fs.existsSync(APP_PATH)) throw new Error(`App não encontrado em ${APP_PATH}. Rode "npm run test:e2e:build".`);
  const fake = await startFakeRoku({ port: 0 });
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), `rokudeck-e2e-${name}-`));
  if (seed) fs.writeFileSync(path.join(dataDir, "settings.json"), JSON.stringify(seed, null, 2));

  const args = ["--port", String(DRIVER_PORT)];
  if (process.env.MSEDGEDRIVER) args.push("--native-driver", process.env.MSEDGEDRIVER);
  // O app herda o ambiente do tauri-driver (tauri-driver -> msedgedriver -> app).
  const driverProc = spawn(TAURI_DRIVER, args, {
    stdio: ["ignore", "inherit", "inherit"],
    env: {
      ...process.env,
      ROKUDECK_E2E_DEVICES: `127.0.0.1:${fake.port}`,
      ROKUDECK_E2E_DATA_DIR: dataDir,
      // NÃO definir WEBVIEW2_USER_DATA_FOLDER nem WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      // o msedgedriver usa esse mecanismo para ligar a depuração remota e procura o
      // DevToolsActivePort na pasta dele ("DevToolsActivePort file doesn't exist").
    },
  });
  driverProc.on("error", (e) => (driverProc.spawnError = e));

  let driver;
  try {
    await waitForDriver(driverProc);
    const caps = new Capabilities();
    caps.setBrowserName("wry");
    caps.set("tauri:options", { application: APP_PATH });
    driver = await new Builder().withCapabilities(caps).usingServer(`http://127.0.0.1:${DRIVER_PORT}/`).build();
  } catch (e) {
    killTree(driverProc);
    await fake.close();
    saveLaunchDiagnostics(name, dataDir);
    throw e;
  }

  const app = {
    driver,
    fake,
    dataDir,
    name,
    /** settings.json atual (gravado pelo backend). */
    settings: () => JSON.parse(fs.readFileSync(path.join(dataDir, "settings.json"), "utf8")),
    /** Requisições recebidas pelo servidor falso ("POST /keypress/Home"...). */
    commands: () => fake.log.filter((e) => e.method === "POST").map((e) => `${e.method} ${e.path}`),
    async snapshot(label) {
      const dir = path.join(ARTIFACTS, name);
      fs.mkdirSync(dir, { recursive: true });
      const safe = label.replace(/[^\w.-]+/g, "_").slice(0, 80);
      try {
        fs.writeFileSync(path.join(dir, `${safe}.png`), await driver.takeScreenshot(), "base64");
        fs.writeFileSync(path.join(dir, `${safe}.html`), await driver.getPageSource());
      } catch (e) {
        console.error("[e2e] falha ao capturar tela:", e.message);
      }
      fs.writeFileSync(path.join(dir, `${safe}.fake-roku-log.json`), JSON.stringify(fake.log, null, 2));
    },
    async quit() {
      try {
        await driver.quit();
      } catch {
        /* sessão já caiu */
      }
      killTree(driverProc);
      await fake.close();
      // Guarda o log do app junto dos artefatos e apaga a pasta temporária.
      const logs = path.join(dataDir, "logs");
      if (fs.existsSync(logs)) fs.cpSync(logs, path.join(ARTIFACTS, name, "app-logs"), { recursive: true });
      await sleep(500);
      fs.rmSync(dataDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
    },
  };
  return app;
}

/** Sessão não abriu: guarda o log do app e a lista de arquivos da pasta de dados. */
function saveLaunchDiagnostics(name, dataDir) {
  try {
    const dir = path.join(ARTIFACTS, name, "launch-failure");
    fs.mkdirSync(dir, { recursive: true });
    const files = fs.readdirSync(dataDir, { recursive: true }).map(String);
    fs.writeFileSync(path.join(dir, "data-dir-files.txt"), files.join("\n"));
    const logs = path.join(dataDir, "logs");
    if (fs.existsSync(logs)) fs.cpSync(logs, path.join(dir, "app-logs"), { recursive: true });
    console.error(`[e2e] sessão não abriu; pasta de dados: ${files.length} arquivo(s); detalhes em ${dir}`);
  } catch (err) {
    console.error("[e2e] falha ao salvar diagnóstico:", err.message);
  }
}

/** `test()` que salva captura de tela + HTML + log do servidor falso quando falha. */
export function e2eTest(getApp, name, fn) {
  test(name, async () => {
    try {
      await fn(getApp());
    } catch (e) {
      await getApp()?.snapshot(`FALHA-${name}`);
      throw e;
    }
  });
}

// ---------------------------------------------------------------------------
// Helpers de WebDriver
// ---------------------------------------------------------------------------

const DEFAULT_WAIT = 15000;

/** Espera o elemento existir e estar visível. */
export async function find(driver, css, timeout = DEFAULT_WAIT) {
  const el = await driver.wait(until.elementLocated(By.css(css)), timeout, `elemento não apareceu: ${css}`);
  await driver.wait(until.elementIsVisible(el), timeout, `elemento não ficou visível: ${css}`);
  return el;
}

export async function click(driver, css, timeout = DEFAULT_WAIT) {
  const el = await find(driver, css, timeout);
  await driver.wait(until.elementIsEnabled(el), timeout, `elemento desabilitado: ${css}`);
  await el.click();
  return el;
}

/** Espera o texto de `css` casar com `re`. */
export async function waitText(driver, css, re, timeout = DEFAULT_WAIT) {
  let last = "";
  await driver.wait(
    async () => {
      const els = await driver.findElements(By.css(css));
      for (const el of els) {
        last = await el.getText().catch(() => "");
        if (re.test(last)) return true;
      }
      return false;
    },
    timeout,
    `texto de ${css} não casou com ${re} (último: ${JSON.stringify(last)})`,
  );
}

/** Espera até `cond()` ser verdadeiro (polling). */
export async function waitFor(cond, message, timeout = DEFAULT_WAIT) {
  const deadline = Date.now() + timeout;
  for (;;) {
    if (await cond()) return;
    if (Date.now() > deadline) throw new Error(`tempo esgotado: ${message}`);
    await sleep(200);
  }
}

export async function gone(driver, css, timeout = DEFAULT_WAIT) {
  await waitFor(async () => (await driver.findElements(By.css(css))).length === 0, `${css} ainda presente`, timeout);
}

export { By, until };
