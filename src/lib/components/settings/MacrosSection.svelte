<script lang="ts">
  // [macros] Settings section: feature toggle, explanation and how many macros are saved.
  import { t, tn } from "../../i18n/index.svelte";
  import { macrosSettings, updateMacrosSettings } from "../../macros.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const cfg = $derived(macrosSettings());
</script>

<SettingsSection
  title={t("macros.settingsTitle")}
  description={t("macros.settingsDescription")}
  icon="bolt"
  enabled={cfg.enabled}
  onEnabledChange={(v) => updateMacrosSettings({ enabled: v })}
>
  <p class="text-xs text-zinc-400">{t("macros.settingsHowTo")}</p>
  <p class="mt-2 text-xs text-zinc-500">{t("macros.settingsNote")}</p>
  <p class="mt-2 text-xs font-medium text-zinc-300">
    {cfg.items.length > 0 ? tn("macros.settingsCount", cfg.items.length) : t("macros.settingsNone")}
  </p>
</SettingsSection>
