// TV encontrada, "Agora" com o app/título/posição do servidor falso, botões do
// controle e abertura de app pela aba Apps — conferindo o que chegou ao servidor.
import assert from "node:assert/strict";
import { after, before } from "node:test";
import { DEVICE } from "../fake-roku/server.mjs";
import { click, e2eTest, find, launchApp, waitFor, waitText } from "../harness.mjs";

let app;
before(async () => {
  app = await launchApp({ name: "02-controle" });
});
after(() => app?.quit());

e2eTest(() => app, "a TV do servidor falso aparece e fica selecionada", async ({ driver }) => {
  await waitText(driver, `[data-card="${DEVICE.serial}"]`, new RegExp(DEVICE.name), 30000);
  await waitText(driver, '[data-testid="now-playing"]', /127\.0\.0\.1/);
});

e2eTest(() => app, "'Agora' mostra app, título e posição", async ({ driver }) => {
  const np = '[data-testid="now-playing"]';
  await waitText(driver, np, /Filmes Fictícios/);
  await waitText(driver, np, /Filme de Teste/);
  // Pausado em 754000 ms de 5400000 ms.
  await waitText(driver, np, /12:34/);
  await waitText(driver, np, /1:30:00/);
});

e2eTest(() => app, "botões do controle enviam as teclas certas", async ({ driver, fake, commands }) => {
  fake.reset();
  for (const key of ["Home", "Select", "Back", "Play"]) {
    await click(driver, `button[data-key="${key}"]`);
    await waitFor(() => commands().includes(`POST /keypress/${key}`), `keypress/${key} no servidor falso`);
  }
  // Setas repetem enquanto seguradas: clique = keydown + keyup.
  await click(driver, 'button[data-key="Up"]');
  await waitFor(() => commands().includes("POST /keyup/Up"), "keyup/Up no servidor falso");
  const sent = commands();
  assert.ok(sent.indexOf("POST /keydown/Up") < sent.indexOf("POST /keyup/Up"), `ordem: ${sent.join(", ")}`);
  assert.deepEqual(
    sent.filter((c) => c.startsWith("POST /keypress/")),
    ["POST /keypress/Home", "POST /keypress/Select", "POST /keypress/Back", "POST /keypress/Play"],
  );
});

e2eTest(() => app, "abrir um app pela aba Apps", async ({ driver, fake, commands }) => {
  fake.reset();
  await click(driver, '[data-tab="apps"]');
  await click(driver, 'button[data-app-id="8378"]');
  await waitFor(() => commands().includes("POST /launch/8378"), "launch/8378 no servidor falso");
  await click(driver, '[data-tab="now"]');
  await waitText(driver, '[data-testid="now-playing"]', /Canal de Teste/, 20000);
  await find(driver, '[data-testid="now-playing"]');
});
