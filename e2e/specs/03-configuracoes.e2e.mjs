// Configurações: troca de idioma PT -> EN e um interruptor de funcionalidade que
// persiste depois de recarregar a interface.
import assert from "node:assert/strict";
import { after, before } from "node:test";
import { Select } from "selenium-webdriver/lib/select.js";
import { By, click, e2eTest, find, gone, launchApp, waitFor, waitText } from "../harness.mjs";

let app;
before(async () => {
  app = await launchApp({ name: "03-configuracoes" });
});
after(() => app?.quit());

const MACROS_SWITCH = 'button[role="switch"][aria-label="Key macros"]';

e2eTest(() => app, "trocar o idioma de PT para EN muda os textos", async ({ driver, settings }) => {
  await waitText(driver, '[data-tab="now"]', /^Agora$/, 30000);
  await click(driver, '[data-testid="open-settings"]');
  const select = await find(driver, '[data-testid="language-select"]');
  await new Select(select).selectByValue("en");
  await click(driver, '[data-testid="close-settings"]');
  await waitText(driver, '[data-tab="now"]', /^Now$/);
  await waitFor(() => settings().language === "en", 'settings.json com language "en"');
});

e2eTest(() => app, "ativar Macros persiste depois de recarregar", async ({ driver, settings }) => {
  assert.equal((await driver.findElements(By.css('[data-tab="macros"]'))).length, 0, "aba Macros não deveria existir ainda");
  await click(driver, '[data-testid="open-settings"]');
  const sw = await click(driver, MACROS_SWITCH);
  await waitFor(async () => (await sw.getAttribute("aria-checked")) === "true", "interruptor ligado");
  await click(driver, '[data-testid="close-settings"]');
  await find(driver, '[data-tab="macros"]');
  await waitFor(() => settings().macros?.enabled === true, "settings.json com macros.enabled");

  await driver.navigate().refresh();
  await find(driver, '[data-tab="macros"]', 30000);
  await waitText(driver, '[data-tab="now"]', /^Now$/);
  await click(driver, '[data-testid="open-settings"]');
  const again = await find(driver, MACROS_SWITCH);
  assert.equal(await again.getAttribute("aria-checked"), "true");
  await click(driver, '[data-testid="close-settings"]');
  await gone(driver, MACROS_SWITCH);
});
