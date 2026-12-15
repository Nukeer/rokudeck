// Servidor ECP falso para os testes de ponta a ponta (issue #19).
// Responde como um Roku TV fictício, só em 127.0.0.1, e registra cada requisição
// num log inspecionável. Sem dependências: só `node:http`.
//
//   node e2e/fake-roku/server.mjs [--port 18060]
//
// Rotas de inspeção (não existem num Roku de verdade):
//   GET  /__log    -> JSON [{ method, path, at }]
//   POST /__reset  -> limpa o log e volta ao estado inicial
//   GET  /__state  -> JSON do estado atual (app ativo, player)
import http from "node:http";
import { pathToFileURL } from "node:url";

export const DEFAULT_PORT = 18060;

/** Identidade fictícia: serial/MAC inventados (MAC localmente administrado). */
export const DEVICE = {
  serial: "E2E000000001",
  name: "TV de Teste E2E",
  model: "Roku TV Simulada",
  modelNumber: "E2E-1",
};

export const APPS = [
  { id: "tvinput.dtv", type: "tvin", version: "1.0.0", name: "TV ao vivo" },
  { id: "tvinput.hdmi1", type: "tvin", version: "1.0.0", name: "HDMI 1" },
  { id: "2213", type: "appl", version: "1.2.3", name: "Filmes Fictícios" },
  { id: "8378", type: "appl", version: "4.5.6", name: "Canal de Teste" },
];

/** Estado inicial: app "Filmes Fictícios" com um filme pausado em 12:34 de 1:30:00. */
function initialState() {
  return {
    activeAppId: "2213",
    player: { state: "pause", title: "Filme de Teste", positionMs: 754000, durationMs: 5400000 },
  };
}

// PNG 1x1 (violeta) para /query/icon/<id>.
const ICON_PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
);

const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const XML_HEAD = '<?xml version="1.0" encoding="UTF-8" ?>\n';

function deviceInfoXml() {
  return `${XML_HEAD}<device-info>
  <udn>e2e00000-0000-1000-8000-000000000001</udn>
  <serial-number>${DEVICE.serial}</serial-number>
  <device-id>E2E0000000001</device-id>
  <vendor-name>RokuDeck E2E</vendor-name>
  <model-name>${esc(DEVICE.model)}</model-name>
  <model-number>${DEVICE.modelNumber}</model-number>
  <friendly-device-name>${esc(DEVICE.name)}</friendly-device-name>
  <user-device-name>${esc(DEVICE.name)}</user-device-name>
  <wifi-mac>02:00:5e:00:00:01</wifi-mac>
  <is-tv>true</is-tv>
  <power-mode>PowerOn</power-mode>
  <supports-ecs-textedit>true</supports-ecs-textedit>
</device-info>`;
}

function appXml(app) {
  return `<app id="${esc(app.id)}" type="${app.type}" version="${app.version}">${esc(app.name)}</app>`;
}

function activeAppXml(state) {
  const app = APPS.find((a) => a.id === state.activeAppId);
  return `${XML_HEAD}<active-app>\n  ${app ? appXml(app) : "<app>Roku</app>"}\n</active-app>`;
}

function mediaPlayerXml(state) {
  const p = state.player;
  if (!p) return `${XML_HEAD}<player error="false" state="close"/>`;
  const app = APPS.find((a) => a.id === state.activeAppId);
  return `${XML_HEAD}<player error="false" state="${p.state}">
  <plugin bandwidth="25000000 bps" id="${esc(app?.id ?? "")}" name="${esc(app?.name ?? "")}"/>
  <format audio="aac" captions="none" drm="none" video="hevc"/>
  <content title="${esc(p.title)}"/>
  <position>${p.positionMs} ms</position>
  <duration>${p.durationMs} ms</duration>
  <is_live>false</is_live>
</player>`;
}

const TV_CHANNELS_XML = `${XML_HEAD}<tv-channels>
  <channel><number>7.1</number><name>Canal Sete Fictício</name><type>air-digital</type><user-hidden>false</user-hidden></channel>
  <channel><number>13.1</number><name>Treze Teste</name><type>air-digital</type><user-hidden>false</user-hidden></channel>
</tv-channels>`;

const TV_ACTIVE_CHANNEL_XML = `${XML_HEAD}<tv-channel>
  <channel>
    <number>7.1</number><name>Canal Sete Fictício</name><type>air-digital</type>
    <program-title>Programa de Teste</program-title><program-description>Só um teste.</program-description>
    <program-ratings>L</program-ratings><signal-quality>90</signal-quality>
  </channel>
</tv-channel>`;

/**
 * Inicia o servidor. Retorna { port, url, close(), log, reset() }.
 * @param {{ port?: number, quiet?: boolean }} [opts]
 */
export function startFakeRoku({ port = DEFAULT_PORT, quiet = true } = {}) {
  let state = initialState();
  const log = [];

  const server = http.createServer((req, res) => {
    const url = new URL(req.url ?? "/", "http://127.0.0.1");
    const path = decodeURIComponent(url.pathname);
    const method = req.method ?? "GET";
    const send = (status, body = "", type = 'text/xml; charset="utf-8"') => {
      res.writeHead(status, { "Content-Type": type, "Content-Length": Buffer.byteLength(body) });
      res.end(body);
    };

    // Inspeção.
    if (path === "/__log" && method === "GET") return send(200, JSON.stringify(log), "application/json");
    if (path === "/__state" && method === "GET") return send(200, JSON.stringify(state), "application/json");
    if (path === "/__reset" && method === "POST") {
      log.length = 0;
      state = initialState();
      return send(204);
    }

    log.push({ method, path: path + url.search, at: Date.now() });
    if (!quiet) console.log(`[fake-roku] ${method} ${path}${url.search}`);

    if (method === "GET") {
      switch (path) {
        case "/":
          return send(200, `${XML_HEAD}<root><device><friendlyName>${esc(DEVICE.name)}</friendlyName></device></root>`);
        case "/query/device-info":
          return send(200, deviceInfoXml());
        case "/query/active-app":
          return send(200, activeAppXml(state));
        case "/query/media-player":
          return send(200, mediaPlayerXml(state));
        case "/query/apps":
          return send(200, `${XML_HEAD}<apps>\n  ${APPS.map(appXml).join("\n  ")}\n</apps>`);
        case "/query/tv-channels":
          return send(200, TV_CHANNELS_XML);
        case "/query/tv-active-channel":
          return send(200, TV_ACTIVE_CHANNEL_XML);
      }
      if (path.startsWith("/query/icon/")) {
        res.writeHead(200, { "Content-Type": "image/png", "Content-Length": ICON_PNG.length });
        return res.end(ICON_PNG);
      }
      return send(404);
    }

    if (method === "POST") {
      const [, cmd, arg] = path.split("/");
      switch (cmd) {
        case "keypress":
        case "keydown":
        case "keyup":
        case "search":
        case "input":
          return send(200);
        case "launch":
          if (APPS.some((a) => a.id === arg)) {
            state.activeAppId = arg;
            state.player = null; // app recém-aberto: nada tocando
          }
          return send(200);
      }
      return send(404);
    }

    return send(405);
  });

  // ECP-2 (WebSocket): não simulado; o app cai no modo por consulta.
  server.on("upgrade", (_req, socket) => socket.destroy());

  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => {
      const actual = server.address().port;
      resolve({
        port: actual,
        url: `http://127.0.0.1:${actual}`,
        log,
        reset() {
          log.length = 0;
          state = initialState();
        },
        close: () => new Promise((r) => server.close(() => r())),
      });
    });
  });
}

// Execução direta: `node e2e/fake-roku/server.mjs --port 18060`
if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const i = process.argv.indexOf("--port");
  const port = i > 0 ? Number(process.argv[i + 1]) : Number(process.env.FAKE_ROKU_PORT ?? DEFAULT_PORT);
  const srv = await startFakeRoku({ port, quiet: false });
  console.log(`[fake-roku] ouvindo em ${srv.url} (Ctrl+C para sair)`);
}
