<script lang="ts">
  import { t } from "../../i18n/index.svelte";
  import { formatDateTime } from "../../format";
  import { settings, updateSettings } from "../../settings.svelte";
  import { updater } from "../../updater.svelte";
  import Icon from "../Icon.svelte";
  import Toggle from "../Toggle.svelte";
  import ProgressBar from "../ProgressBar.svelte";
  import UpdateProgressLabel from "../UpdateProgressLabel.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const checkOnStartup = $derived(settings.value.updater?.checkOnStartup ?? true);
  const lastCheck = $derived(settings.value.updater?.lastCheck);
  const installing = $derived(updater.status === "downloading" || updater.status === "installing");
</script>

<SettingsSection title={t("updater.title")} description={t("updater.description")} icon="refresh">
  <div class="space-y-3 text-sm">
    <label class="flex items-center justify-between gap-3">
      <span class="text-fg-soft">{t("updater.checkOnStartup")}</span>
      <Toggle
        checked={checkOnStartup}
        label={t("updater.checkOnStartup")}
        onchange={(v) => void updateSettings({ updater: { checkOnStartup: v } })}
      />
    </label>

    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-fg-subtle">
      {#if updater.version}<span>{t("updater.currentVersion", { version: updater.version })}</span>{/if}
      {#if lastCheck}<span>{t("updater.lastCheck", { date: formatDateTime(lastCheck * 1000) })}</span>{/if}
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <button
        class="inline-flex items-center gap-2 rounded-xl border border-line-strong px-3 py-1.5 text-sm text-fg-soft hover:bg-surface-2 disabled:opacity-50"
        disabled={updater.busy}
        onclick={() => updater.check()}
      >
        <Icon name="refresh" class="size-4 {updater.status === 'checking' ? 'animate-spin' : ''}" />
        {updater.status === "checking" ? t("updater.checking") : t("updater.checkNow")}
      </button>
      <span aria-live="polite" class="text-xs">
        {#if updater.status === "upToDate"}
          <span class="text-success-fg">{t("updater.upToDate")}</span>
        {:else if updater.status === "error" && updater.error}
          <span class="text-danger-fg">{updater.error}</span>
        {/if}
      </span>
    </div>

    {#if updater.info && updater.status !== "upToDate"}
      <div class="space-y-2 rounded-xl border border-accent/30 bg-accent-deep/30 p-3">
        <div class="flex flex-wrap items-baseline justify-between gap-2">
          <p class="font-medium text-accent-fg-strong">{t("updater.available", { version: updater.info.version })}</p>
          {#if updater.info.date}
            <p class="text-xs text-fg-subtle">{t("updater.publishedOn", { date: formatDateTime(Date.parse(updater.info.date)) })}</p>
          {/if}
        </div>
        {#if updater.info.notes}
          <details class="text-xs text-fg-muted">
            <summary class="cursor-pointer text-fg-secondary">{t("updater.notes")}</summary>
            <p class="mt-1 max-h-40 overflow-y-auto whitespace-pre-wrap">{updater.info.notes}</p>
          </details>
        {/if}
        {#if installing}
          <ProgressBar value={updater.progress?.downloaded ?? 0} max={updater.progress?.total ?? null} />
          <p class="text-xs text-fg-muted" aria-live="polite"><UpdateProgressLabel /></p>
        {:else}
          <button
            class="inline-flex items-center gap-2 rounded-xl bg-accent-strong px-3 py-1.5 text-sm font-medium text-on-accent hover:bg-accent disabled:opacity-50"
            disabled={updater.busy}
            onclick={() => updater.install()}
          >
            <Icon name="down" class="size-4" />{t("updater.install")}
          </button>
        {/if}
      </div>
    {/if}
  </div>
</SettingsSection>
