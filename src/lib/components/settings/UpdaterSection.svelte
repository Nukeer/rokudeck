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
      <span class="text-zinc-200">{t("updater.checkOnStartup")}</span>
      <Toggle
        checked={checkOnStartup}
        label={t("updater.checkOnStartup")}
        onchange={(v) => void updateSettings({ updater: { checkOnStartup: v } })}
      />
    </label>

    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-zinc-500">
      {#if updater.version}<span>{t("updater.currentVersion", { version: updater.version })}</span>{/if}
      {#if lastCheck}<span>{t("updater.lastCheck", { date: formatDateTime(lastCheck * 1000) })}</span>{/if}
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <button
        class="inline-flex items-center gap-2 rounded-xl border border-zinc-700 px-3 py-1.5 text-sm text-zinc-200 hover:bg-zinc-800 disabled:opacity-50"
        disabled={updater.busy}
        onclick={() => updater.check()}
      >
        <Icon name="refresh" class="size-4 {updater.status === 'checking' ? 'animate-spin' : ''}" />
        {updater.status === "checking" ? t("updater.checking") : t("updater.checkNow")}
      </button>
      <span aria-live="polite" class="text-xs">
        {#if updater.status === "upToDate"}
          <span class="text-emerald-400">{t("updater.upToDate")}</span>
        {:else if updater.status === "error" && updater.error}
          <span class="text-red-300">{updater.error}</span>
        {/if}
      </span>
    </div>

    {#if updater.info && updater.status !== "upToDate"}
      <div class="space-y-2 rounded-xl border border-violet-500/30 bg-violet-950/30 p-3">
        <div class="flex flex-wrap items-baseline justify-between gap-2">
          <p class="font-medium text-violet-200">{t("updater.available", { version: updater.info.version })}</p>
          {#if updater.info.date}
            <p class="text-xs text-zinc-500">{t("updater.publishedOn", { date: formatDateTime(Date.parse(updater.info.date)) })}</p>
          {/if}
        </div>
        {#if updater.info.notes}
          <details class="text-xs text-zinc-400">
            <summary class="cursor-pointer text-zinc-300">{t("updater.notes")}</summary>
            <p class="mt-1 max-h-40 overflow-y-auto whitespace-pre-wrap">{updater.info.notes}</p>
          </details>
        {/if}
        {#if installing}
          <ProgressBar value={updater.progress?.downloaded ?? 0} max={updater.progress?.total ?? null} />
          <p class="text-xs text-zinc-400" aria-live="polite"><UpdateProgressLabel /></p>
        {:else}
          <button
            class="inline-flex items-center gap-2 rounded-xl bg-violet-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-violet-500 disabled:opacity-50"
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
