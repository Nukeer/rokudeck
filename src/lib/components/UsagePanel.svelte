<script lang="ts">
  import { displayNameFor } from "../devices.svelte"; // [devices]
  // [history] "Usage" tab: filters (period + TV) scope the stat tiles, the daily stacked chart
  // (or its table) and the app ranking. All retained rows are loaded once and filtered here, so
  // app colors follow the app (global ranking) and never change with a filter.
  import { onMount, untrack } from "svelte";
  import * as api from "../api";
  import type { KnownDevice, UsageRow } from "../api";
  import {
    addDays,
    appTotals,
    dailyStacks,
    dayKey,
    daysBetween,
    formatDuration,
    historyData,
    historySettings,
    monthLabel,
    monthOptions,
    parseDayKey,
    periodRange,
    type Period,
  } from "../history.svelte";
  import { locale, t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import UsageDailyChart from "./UsageDailyChart.svelte";

  const REFRESH_MS = 60_000;
  const RANKING_MAX = 8;

  let rows = $state<UsageRow[]>([]);
  let known = $state<KnownDevice[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let period = $state<Period>("7");
  let serial = $state("");
  let showTable = $state(false);
  let today = $state(new Date());

  const retention = $derived(historySettings().retentionDays);
  const oldest = $derived(dayKey(addDays(today, -(retention - 1))));
  const months = $derived(monthOptions(oldest, today));

  async function load() {
    loading = true;
    today = new Date();
    try {
      rows = await api.getUsageHistory(dayKey(addDays(today, -(retention - 1))), dayKey(today));
      error = null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void api
      .getKnownDevices()
      .then((list) => (known = list))
      .catch(() => (known = []));
    const id = setInterval(() => void load(), REFRESH_MS);
    return () => clearInterval(id);
  });

  // (Re)load on open, when the retention changes and after the history is deleted.
  $effect(() => {
    void retention;
    void historyData.revision;
    untrack(() => void load());
  });

  /** TVs with data or known, by name. */
  const tvs = $derived.by(() => {
    const map = new Map<string, string>();
    for (const k of known) map.set(k.serial, displayNameFor(k.serial, k.name)); // [devices]
    for (const r of rows) if (!map.has(r.serial)) map.set(r.serial, displayNameFor(r.serial, r.deviceName));
    return [...map].map(([s, name]) => ({ serial: s, name })).sort((a, b) => a.name.localeCompare(b.name));
  });

  const range = $derived(periodRange(period, today));
  const days = $derived(daysBetween(range.from, range.to));
  const slice = $derived(rows.filter((r) => r.day >= range.from && r.day <= range.to && (!serial || r.serial === serial)));
  const globalRanking = $derived(appTotals(rows).map((a) => a.appId));
  const chart = $derived(dailyStacks(slice, days, globalRanking, t("history.panel.others")));
  const ranking = $derived(appTotals(slice));
  const total = $derived(slice.reduce((a, r) => a + r.seconds, 0));
  const playing = $derived(slice.reduce((a, r) => a + r.playingSeconds, 0));
  const average = $derived(days.length ? total / days.length : 0);
  const top = $derived(ranking[0] ?? null);
  /** First load still running: tiles show a placeholder instead of "0 min". */
  const pending = $derived(loading && rows.length === 0);
  const val = (secs: number) => (pending ? "…" : formatDuration(secs));
  const rankMax = $derived(ranking[0]?.seconds ?? 1);
  const rankingShown = $derived(ranking.slice(0, RANKING_MAX));
  const rankingRest = $derived(ranking.slice(RANKING_MAX).reduce((a, r) => a + r.seconds, 0));

  function shortDay(day: string) {
    return parseDayKey(day).toLocaleDateString(locale(), { weekday: "short", day: "2-digit", month: "2-digit" });
  }

  const selectClass =
    "rounded-xl border border-line-strong bg-surface-0 px-3 py-1.5 text-sm text-fg focus:border-accent focus:outline-none";
  const color = (slot: number) => (slot < 0 ? "var(--usage-other)" : `var(--usage-series-${slot + 1})`);
</script>

<div class="usage-viz @container flex flex-col gap-4">
  <!-- Filters: one row above everything they scope. -->
  <div class="flex flex-wrap items-center gap-2" role="group" aria-label={t("history.panel.filters")}>
    <select class={selectClass} aria-label={t("history.panel.period")} bind:value={period}>
      <option value="7">{t("history.panel.last7")}</option>
      <option value="30">{t("history.panel.last30")}</option>
      {#each months as m (m)}
        <option value={m}>{monthLabel(m)}</option>
      {/each}
    </select>
    <select class="{selectClass} min-w-0 max-w-48" aria-label={t("history.panel.tv")} bind:value={serial}>
      <option value="">{t("history.panel.allTvs")}</option>
      {#each tvs as tv (tv.serial)}
        <option value={tv.serial}>{tv.name}</option>
      {/each}
    </select>
    <button
      class="ml-auto flex size-8 items-center justify-center rounded-lg text-fg-muted hover:bg-surface-2 hover:text-fg disabled:opacity-50"
      title={t("history.panel.refresh")}
      aria-label={t("history.panel.refresh")}
      disabled={loading}
      onclick={() => void load()}
    >
      <Icon name="refresh" class="size-4 {loading ? 'animate-spin' : ''}" />
    </button>
  </div>

  {#if error}
    <p class="rounded-xl border border-danger-line/60 bg-danger-deep/40 px-3 py-2 text-sm text-danger-fg">
      {t("history.panel.loadFailed", { error })}
    </p>
  {/if}

  <div class="flex flex-col gap-4 transition-opacity {loading && rows.length ? 'opacity-60' : ''}">
    <!-- Stat tiles -->
    <div class="grid grid-cols-2 gap-2 @lg:grid-cols-4">
      <div class="rounded-xl border border-line bg-surface-1/70 px-3 py-2.5">
        <div class="text-xs text-fg-subtle">{t("history.panel.total")}</div>
        <div class="mt-0.5 text-lg font-semibold text-fg-strong">{val(total)}</div>
      </div>
      <div class="rounded-xl border border-line bg-surface-1/70 px-3 py-2.5">
        <div class="text-xs text-fg-subtle">{t("history.panel.average")}</div>
        <div class="mt-0.5 text-lg font-semibold text-fg-strong">{val(average)}</div>
        <div class="text-[11px] text-fg-subtle">{t("history.panel.averageHint", { days: days.length })}</div>
      </div>
      <div class="min-w-0 rounded-xl border border-line bg-surface-1/70 px-3 py-2.5">
        <div class="text-xs text-fg-subtle">{t("history.panel.topApp")}</div>
        <div class="mt-0.5 truncate text-lg font-semibold text-fg-strong" title={top?.appName}>{pending ? "…" : (top?.appName ?? t("history.panel.none"))}</div>
        {#if top}<div class="text-[11px] text-fg-subtle">{formatDuration(top.seconds)}</div>{/if}
      </div>
      <div class="rounded-xl border border-line bg-surface-1/70 px-3 py-2.5">
        <div class="text-xs text-fg-subtle">{t("history.panel.playing")}</div>
        <div class="mt-0.5 text-lg font-semibold text-fg-strong">{val(playing)}</div>
        {#if total > 0}
          <div class="text-[11px] text-fg-subtle">{t("history.panel.playingHint", { pct: Math.round((playing / total) * 100) })}</div>
        {/if}
      </div>
    </div>

    {#if !loading && total === 0}
      <div class="rounded-2xl border border-line bg-surface-1/70 p-6 text-center">
        <div class="mx-auto mb-3 flex size-10 items-center justify-center rounded-full bg-surface-2 text-fg-muted">
          <Icon name="chart" class="size-5" />
        </div>
        <p class="text-sm text-fg-soft">{t("history.panel.empty")}</p>
        <p class="mt-1 text-xs text-fg-subtle">{t("history.panel.emptyHint")}</p>
      </div>
    {:else if total > 0}
      <!-- Daily stacked chart (or table) -->
      <section class="rounded-2xl border border-line bg-surface-1/70 p-4">
        <div class="flex items-start gap-2">
          <div class="min-w-0 flex-1">
            <h3 class="text-sm font-semibold text-fg">{t("history.panel.daily")}</h3>
            <p class="text-xs text-fg-subtle">{t("history.panel.dailyHint")}</p>
          </div>
          <button
            class="shrink-0 rounded-lg border border-line-strong px-2.5 py-1 text-xs text-fg-secondary hover:bg-surface-2"
            aria-pressed={showTable}
            onclick={() => (showTable = !showTable)}
          >
            {showTable ? t("history.panel.showChart") : t("history.panel.showTable")}
          </button>
        </div>

        <!-- Legend (rect keys, like the marks) -->
        <ul class="mt-3 flex flex-wrap gap-x-3 gap-y-1 text-xs text-fg-muted">
          {#each chart.series as s (s.key)}
            <li class="flex min-w-0 items-center gap-1.5">
              <span class="size-2.5 shrink-0 rounded-[3px]" style="background: {color(s.slot)}"></span>
              <span class="truncate">{s.name}</span>
            </li>
          {/each}
        </ul>

        <div class="mt-2">
          {#if showTable}
            <div class="max-h-72 overflow-auto">
              <table class="w-full text-left text-xs tabular-nums">
                <thead class="sticky top-0 bg-surface-1 text-fg-subtle">
                  <tr>
                    <th scope="col" class="py-1.5 pr-3 font-medium">{t("history.panel.day")}</th>
                    <th scope="col" class="py-1.5 pr-3 font-medium">{t("history.panel.totalCol")}</th>
                    <th scope="col" class="py-1.5 pr-3 font-medium">{t("history.panel.playingCol")}</th>
                    {#each chart.series as s (s.key)}
                      <th scope="col" class="py-1.5 pr-3 font-medium whitespace-nowrap">{s.name}</th>
                    {/each}
                  </tr>
                </thead>
                <tbody class="text-fg-secondary">
                  {#each chart.stacks as d (d.day)}
                    <tr class="border-t border-line">
                      <th scope="row" class="py-1.5 pr-3 font-normal whitespace-nowrap text-fg-muted">{shortDay(d.day)}</th>
                      <td class="py-1.5 pr-3 whitespace-nowrap text-fg">{formatDuration(d.total)}</td>
                      <td class="py-1.5 pr-3 whitespace-nowrap">{formatDuration(d.playing)}</td>
                      {#each d.values as v, k (k)}
                        <td class="py-1.5 pr-3 whitespace-nowrap">{v > 0 ? formatDuration(v) : "—"}</td>
                      {/each}
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {:else}
            <UsageDailyChart series={chart.series} stacks={chart.stacks} />
          {/if}
        </div>
      </section>

      <!-- Ranking: one measure, one color; value at the bar tip. -->
      <section class="rounded-2xl border border-line bg-surface-1/70 p-4">
        <h3 class="text-sm font-semibold text-fg">{t("history.panel.ranking")}</h3>
        <ol class="mt-3 space-y-2.5">
          {#each rankingShown as a (a.appId)}
            <li class="grid grid-cols-[minmax(0,7rem)_minmax(0,1fr)] items-center gap-3 text-xs">
              <span class="truncate text-fg-secondary" title={a.appName}>{a.appName}</span>
              <span class="flex min-w-0 items-center gap-2">
                <span
                  class="h-2.5 shrink-0 rounded-r-[4px] bg-(--usage-accent)"
                  style="width: calc((100% - 5.5rem) * {a.seconds / rankMax})"
                ></span>
                <span class="whitespace-nowrap text-fg-muted tabular-nums">{formatDuration(a.seconds)}</span>
              </span>
            </li>
          {/each}
          {#if rankingRest > 0}
            <li class="grid grid-cols-[minmax(0,7rem)_minmax(0,1fr)] items-center gap-3 text-xs">
              <span class="truncate text-fg-subtle">{t("history.panel.others")}</span>
              <span class="flex min-w-0 items-center gap-2">
                <span
                  class="h-2.5 shrink-0 rounded-r-[4px] bg-(--usage-other)"
                  style="width: calc((100% - 5.5rem) * {rankingRest / rankMax})"
                ></span>
                <span class="whitespace-nowrap text-fg-muted tabular-nums">{formatDuration(rankingRest)}</span>
              </span>
            </li>
          {/if}
        </ol>
      </section>
    {/if}
  </div>
</div>

