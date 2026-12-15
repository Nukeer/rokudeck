<script lang="ts">
  import type { KeyAction } from "../../api";
  import { t, type TKey } from "../../i18n/index.svelte";
  import { sleepTimerSettings, updateSleepTimerSettings } from "../../sleepTimer.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const cfg = $derived(sleepTimerSettings());

  const warnOptions: { secs: number; key: TKey }[] = [
    { secs: 0, key: "sleepTimer.warnNone" },
    { secs: 30, key: "sleepTimer.warn30" },
    { secs: 60, key: "sleepTimer.warn60" },
    { secs: 120, key: "sleepTimer.warn120" },
    { secs: 300, key: "sleepTimer.warn300" },
  ];

  const selectClass =
    "w-full rounded-xl border border-line-strong bg-surface-0 px-3 py-2 text-sm text-fg focus:border-accent focus:outline-none";
</script>

<SettingsSection
  title={t("sleepTimer.title")}
  description={t("sleepTimer.description")}
  icon="timer"
  enabled={cfg.enabled}
  onEnabledChange={(v) => updateSleepTimerSettings({ enabled: v })}
>
  <div class="grid grid-cols-2 gap-3">
    <label class="block">
      <span class="mb-1 block text-xs text-fg-muted">{t("sleepTimer.actionLabel")}</span>
      <select
        class={selectClass}
        value={cfg.action}
        onchange={(e) => updateSleepTimerSettings({ action: e.currentTarget.value as KeyAction })}
      >
        <option value="powerOff">{t("sleepTimer.actionPowerOff")}</option>
        <option value="home">{t("sleepTimer.actionHome")}</option>
      </select>
    </label>
    <label class="block">
      <span class="mb-1 block text-xs text-fg-muted">{t("sleepTimer.warnLabel")}</span>
      <select
        class={selectClass}
        value={String(cfg.warnBeforeSecs)}
        onchange={(e) => updateSleepTimerSettings({ warnBeforeSecs: Number(e.currentTarget.value) })}
      >
        {#if !warnOptions.some((o) => o.secs === cfg.warnBeforeSecs)}
          <option value={String(cfg.warnBeforeSecs)}>{cfg.warnBeforeSecs} s</option>
        {/if}
        {#each warnOptions as o (o.secs)}
          <option value={String(o.secs)}>{t(o.key)}</option>
        {/each}
      </select>
    </label>
  </div>
  {#if cfg.action === "powerOff"}
    <p class="mt-2 text-xs text-fg-subtle">{t("sleepTimer.actionPowerOffHint")}</p>
  {/if}
  <p class="mt-2 text-xs text-fg-subtle">{t("sleepTimer.restartNote")}</p>
</SettingsSection>
