<script lang="ts">
  // [history] Usage history: on/off (shows the "Usage" tab), retention, CSV export and delete.
  // Recording happens in the backend (history.rs); the data never leaves this PC.
  import * as api from "../../api";
  import { historyData, historySettings, RETENTION_OPTIONS, updateHistorySettings } from "../../history.svelte";
  import { t } from "../../i18n/index.svelte";
  import { toasts } from "../../stores.svelte";
  import Icon from "../Icon.svelte";
  import Toggle from "../Toggle.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const cfg = $derived(historySettings());
  const options = $derived(
    (RETENTION_OPTIONS as readonly number[]).includes(cfg.retentionDays)
      ? [...RETENTION_OPTIONS]
      : [...RETENTION_OPTIONS, cfg.retentionDays].sort((a, b) => a - b),
  );
  let exporting = $state(false);
  let confirming = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);

  const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function exportCsv() {
    exporting = true;
    error = null;
    notice = null;
    try {
      const path = await api.exportUsageHistoryCsv();
      notice = t("history.exported", { path });
      toasts.push(notice, "info", 6000);
    } catch (e) {
      error = message(e);
    } finally {
      exporting = false;
    }
  }

  async function clearAll() {
    busy = true;
    error = null;
    notice = null;
    try {
      await api.clearUsageHistory();
      historyData.revision++;
      notice = t("history.cleared");
      confirming = false;
    } catch (e) {
      error = message(e);
    } finally {
      busy = false;
    }
  }

  const btn =
    "inline-flex items-center gap-2 rounded-xl border border-line-strong px-3 py-1.5 text-sm text-fg-soft hover:bg-surface-2 disabled:opacity-50";
</script>

<SettingsSection
  title={t("history.title")}
  description={t("history.description")}
  icon="chart"
>
  <!-- The switch lives inside (not in the header) so export/delete stay usable while recording is off. -->
  <div class="space-y-3 text-sm">
    <div class="flex items-center justify-between gap-3">
      <span class="text-fg-soft">{t("history.enable")}</span>
      <Toggle checked={cfg.enabled} label={t("history.enable")} onchange={(v) => void updateHistorySettings({ enabled: v })} />
    </div>
    <p class="flex items-start gap-2 rounded-xl bg-surface-0/60 px-3 py-2 text-xs text-fg-muted">
      <Icon name="shield" class="mt-px size-3.5 shrink-0 text-success-fg" />{t("history.privacyNote")}
    </p>

    <label class="flex items-center justify-between gap-3">
      <span class="text-fg-soft">{t("history.retention")}</span>
      <select
        class="rounded-xl border border-line-strong bg-surface-0 px-3 py-1.5 text-sm text-fg focus:border-accent focus:outline-none"
        value={cfg.retentionDays}
        onchange={(e) => void updateHistorySettings({ retentionDays: Number(e.currentTarget.value) })}
      >
        {#each options as d (d)}
          <option value={d}>{d === 365 ? t("history.retentionYear") : t("history.retentionDays", { days: d })}</option>
        {/each}
      </select>
    </label>

    <div class="flex flex-wrap items-center gap-3">
      <button class={btn} disabled={exporting} onclick={exportCsv}>
        <Icon name="down" class="size-4" />{exporting ? t("history.exporting") : t("history.export")}
      </button>
      {#if !confirming}
        <button class="{btn} hover:border-danger-line-strong hover:text-danger-fg" onclick={() => (confirming = true)}>
          <Icon name="trash" class="size-4" />{t("history.clear")}
        </button>
      {/if}
    </div>
    <p class="text-xs text-fg-subtle">{t("history.exportHint")} {t("history.offNote")}</p>

    {#if confirming}
      <div class="rounded-xl border border-danger-line/60 bg-danger-deep/30 p-3" role="alertdialog" aria-labelledby="history-clear-q">
        <p id="history-clear-q" class="text-sm text-danger-fg-strong">{t("history.clearConfirm")}</p>
        <div class="mt-2 flex gap-2">
          <button
            class="rounded-xl bg-danger-strong px-3 py-1.5 text-sm font-medium text-on-accent hover:bg-danger disabled:opacity-50"
            disabled={busy}
            onclick={clearAll}
          >
            {t("history.clearYes")}
          </button>
          <button class={btn} onclick={() => (confirming = false)}>{t("history.cancel")}</button>
        </div>
      </div>
    {/if}

    <p aria-live="polite" class="text-xs break-all">
      {#if error}
        <span class="text-danger-fg">{t("history.failed", { error })}</span>
      {:else if notice}
        <span class="text-success-fg">{notice}</span>
      {/if}
    </p>
  </div>
</SettingsSection>
