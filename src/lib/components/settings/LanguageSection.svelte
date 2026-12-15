<script lang="ts">
  import { LANGS, LANGUAGE_NAMES, t } from "../../i18n/index.svelte";
  import { settings, updateSettings, type LanguagePref } from "../../settings.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  function onchange(e: Event) {
    void updateSettings({ language: (e.currentTarget as HTMLSelectElement).value as LanguagePref });
  }
</script>

<SettingsSection title={t("settings.languageTitle")} description={t("settings.languageDescription")} icon="globe">
  <select
    value={settings.value.language}
    {onchange}
    aria-label={t("settings.languageTitle")}
    data-testid="language-select"
    class="w-full max-w-sm rounded-xl border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 focus:border-violet-500 focus:outline-none"
  >
    <option value="auto">{t("settings.languageAuto", { lang: LANGUAGE_NAMES[settings.systemLanguage] })}</option>
    {#each LANGS as lang (lang)}
      <option value={lang} lang={lang}>{LANGUAGE_NAMES[lang]}</option>
    {/each}
  </select>
</SettingsSection>
