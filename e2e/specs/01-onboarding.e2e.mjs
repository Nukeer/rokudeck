// Primeira execução: o guia abre, encontra a TV falsa e, ao concluir, fica gravado.
import assert from "node:assert/strict";
import { after, before } from "node:test";
import { DEVICE } from "../fake-roku/server.mjs";
import { click, e2eTest, find, gone, launchApp, waitFor, waitText } from "../harness.mjs";

let app;
before(async () => {
  // Sem guia concluído; só desliga a checagem de atualização (sem rede no teste).
  app = await launchApp({ name: "01-onboarding", seed: { language: "pt-BR", updater: { checkOnStartup: false } } });
});
after(() => app?.quit());

e2eTest(() => app, "o guia de primeira execução abre", async ({ driver }) => {
  await find(driver, '[data-testid="onboarding"]', 30000);
});

e2eTest(() => app, "o passo 'Encontrar TVs' lista a TV do servidor falso", async ({ driver }) => {
  for (let i = 0; i < 3; i++) await click(driver, '[data-testid="onboarding-next"]');
  await waitText(driver, '[data-testid="onboarding"]', new RegExp(DEVICE.name), 20000);
});

e2eTest(() => app, "concluir fecha o guia, grava e mostra a TV na lista", async ({ driver, settings }) => {
  await click(driver, '[data-testid="onboarding-next"]');
  await click(driver, '[data-testid="onboarding-finish"]');
  await gone(driver, '[data-testid="onboarding"]');
  await find(driver, `[data-card="${DEVICE.serial}"]`);
  await waitFor(() => settings().onboarding?.completed === true, "settings.json com onboarding.completed");
  assert.equal(settings().onboarding.completed, true);
});
