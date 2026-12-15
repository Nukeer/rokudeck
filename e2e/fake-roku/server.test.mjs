// Testes do servidor ECP falso: `node --test e2e/fake-roku/server.test.mjs`
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { DEVICE, startFakeRoku } from "./server.mjs";

let srv;
before(async () => {
  srv = await startFakeRoku({ port: 0 });
});
after(() => srv.close());

const get = (p) => fetch(srv.url + p);
const post = (p) => fetch(srv.url + p, { method: "POST" });

test("device-info traz o serial fictício e é TV", async () => {
  const r = await get("/query/device-info");
  assert.equal(r.status, 200);
  const xml = await r.text();
  assert.match(xml, new RegExp(`<serial-number>${DEVICE.serial}</serial-number>`));
  assert.match(xml, /<is-tv>true<\/is-tv>/);
});

test("media-player e active-app iniciais", async () => {
  await post("/__reset");
  assert.match(await (await get("/query/active-app")).text(), /<app id="2213"[^>]*>Filmes Fictícios<\/app>/);
  const player = await (await get("/query/media-player")).text();
  assert.match(player, /state="pause"/);
  assert.match(player, /<content title="Filme de Teste"\/>/);
  assert.match(player, /<position>754000 ms<\/position>/);
});

test("comandos ficam no log; launch troca o app ativo; reset limpa", async () => {
  await post("/__reset");
  assert.equal((await post("/keypress/Home")).status, 200);
  assert.equal((await post("/launch/8378")).status, 200);
  const log = await (await get("/__log")).json();
  assert.deepEqual(
    log.map((e) => `${e.method} ${e.path}`),
    ["POST /keypress/Home", "POST /launch/8378"],
  );
  assert.match(await (await get("/query/active-app")).text(), /id="8378"/);
  assert.match(await (await get("/query/media-player")).text(), /state="close"/);

  await post("/__reset");
  assert.deepEqual(await (await get("/__log")).json(), []);
  assert.match(await (await get("/query/active-app")).text(), /id="2213"/);
});

test("ícone é PNG; rota desconhecida é 404", async () => {
  const icon = await get("/query/icon/2213");
  assert.equal(icon.headers.get("content-type"), "image/png");
  assert.ok((await icon.arrayBuffer()).byteLength > 0);
  assert.equal((await get("/query/nada")).status, 404);
  assert.equal((await post("/nada")).status, 404);
});
