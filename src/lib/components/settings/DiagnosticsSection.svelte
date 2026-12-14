<script lang="ts">
  // [diagnostics] Log folder, log export (zip in Downloads) and the "detailed logs" toggle.
  import * as api from "../../api";
  import { t } from "../../i18n/index.svelte";
  import { settings, updateSettings } from "../../settings.svelte";
  import { toasts } from "../../stores.svelte";
  import Icon from "../Icon.svelte";
  import Toggle from "../Toggle.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const verbose = $derived(settings.value.diagnostics?.verboseLogs ?? false);
  let exporting = $state(false);
  let exportedPath = $state<string | null>(null);
  let error = $state<string | null>(null);

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function openFolder() {
    error = null;
    try {
      await api.openLogFolder();
    } catch (e) {
      error = message(e);
    }
  }

  async function exportLogs() {
    exporting = true;
    error = null;
    exportedPath = null;
    try {
      exportedPath = await api.exportLogs();
      toasts.push(t("diagnostics.exported", { path: exportedPath }), "info", 6000);
    } catch (e) {
      error = message(e);
    } finally {
      exporting = false;
    }
  }
</script>

<SettingsSection title={t("diagnostics.title")} description={t("diagnostics.description")} icon="fileText">
  <div class="space-y-3 text-sm">
    <div class="flex items-center justify-between gap-3">
      <div class="min-w-0">
        <span class="text-zinc-200">{t("diagnostics.verboseLogs")}</span>
        <p class="text-xs text-zinc-500">{t("diagnostics.verboseLogsHint")}</p>
      </div>
      <Toggle
        checked={verbose}
        label={t("diagnostics.verboseLogs")}
        onchange={(v) => void updateSettings({ diagnostics: { verboseLogs: v } })}
      />
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <button
        class="inline-flex items-center gap-2 rounded-xl border border-zinc-700 px-3 py-1.5 text-sm text-zinc-200 hover:bg-zinc-800"
        onclick={openFolder}
      >
        <Icon name="folder" class="size-4" />{t("diagnostics.openFolder")}
      </button>
      <button
        class="inline-flex items-center gap-2 rounded-xl border border-zinc-700 px-3 py-1.5 text-sm text-zinc-200 hover:bg-zinc-800 disabled:opacity-50"
        disabled={exporting}
        onclick={exportLogs}
      >
        <Icon name="down" class="size-4" />{exporting ? t("diagnostics.exporting") : t("diagnostics.export")}
      </button>
    </div>
    <p class="text-xs text-zinc-500">{t("diagnostics.exportHint")}</p>
    <p aria-live="polite" class="text-xs break-all">
      {#if error}
        <span class="text-red-300">{t("diagnostics.failed", { error })}</span>
      {:else if exportedPath}
        <span class="text-emerald-400">{t("diagnostics.exported", { path: exportedPath })}</span>
      {/if}
    </p>
  </div>
</SettingsSection>
