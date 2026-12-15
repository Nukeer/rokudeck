<script lang="ts">
  // [history] Stacked columns: usage per day, one segment per app (top apps + "Others").
  // Colors come from CSS variables set by UsagePanel (--usage-series-N / --usage-other), so a light
  // theme only has to redefine them. Hover or keyboard focus on a day shows every app of that day;
  // the table view (toggle) carries the same numbers without hovering.
  import type { DayStack, Series } from "../history.svelte";
  import { formatDuration, formatTick, parseDayKey, tickStep } from "../history.svelte";
  import { locale, t } from "../i18n/index.svelte";

  let { series, stacks }: { series: Series[]; stacks: DayStack[] } = $props();

  const H = 190;
  const PAD = { top: 10, right: 6, bottom: 22, left: 42 };
  const GAP = 2;
  const RADIUS = 4;

  let width = $state(480);
  let active = $state<number | null>(null);

  const max = $derived(Math.max(1, ...stacks.map((s) => s.total)));
  const step = $derived(tickStep(max));
  const yMax = $derived(Math.ceil(max / step) * step);
  const ticks = $derived(Array.from({ length: Math.round(yMax / step) + 1 }, (_, i) => i * step));
  const plotW = $derived(Math.max(10, width - PAD.left - PAD.right));
  const plotH = H - PAD.top - PAD.bottom;
  const band = $derived(plotW / Math.max(1, stacks.length));
  const barW = $derived(Math.max(3, Math.min(24, band * 0.62)));
  const labelEvery = $derived(Math.max(1, Math.ceil(stacks.length / Math.max(1, Math.floor(plotW / 38)))));
  const short = $derived(stacks.length <= 7);

  const y = (v: number) => PAD.top + plotH * (1 - v / yMax);
  const color = (s: Series) => (s.slot < 0 ? "var(--usage-other)" : `var(--usage-series-${s.slot + 1})`);

  function dayLabel(day: string): string {
    const d = parseDayKey(day);
    return short ? d.toLocaleDateString(locale(), { weekday: "short" }).replace(".", "") : String(d.getDate());
  }

  function longDay(day: string): string {
    return parseDayKey(day).toLocaleDateString(locale(), { weekday: "long", day: "numeric", month: "long" });
  }

  /** Segments bottom-up; only the top one gets rounded corners (square at the baseline). */
  function segments(stack: DayStack, x: number) {
    const out: { path: string; fill: string }[] = [];
    let acc = 0;
    let lastIdx = -1;
    stack.values.forEach((v, i) => v > 0 && (lastIdx = i));
    stack.values.forEach((v, i) => {
      if (v <= 0) return;
      const y0 = y(acc);
      const y1 = y(acc + v);
      acc += v;
      const h = y0 - y1 - (i === lastIdx ? 0 : GAP);
      if (h <= 0.5) return;
      out.push({ path: rectPath(x, y1 + (i === lastIdx ? 0 : GAP), h, i === lastIdx), fill: color(series[i]) });
    });
    return out;
  }

  function rectPath(l: number, top: number, h: number, round: boolean): string {
    const w = barW;
    const r = round ? Math.min(RADIUS, h, w / 2) : 0;
    const b = top + h;
    return `M${l},${b}V${top + r}Q${l},${top} ${l + r},${top}H${l + w - r}Q${l + w},${top} ${l + w},${top + r}V${b}Z`;
  }

  const barX = (i: number) => PAD.left + band * i + (band - barW) / 2;

  const tooltip = $derived(active == null ? null : stacks[active]);
  const tipLeft = $derived(active == null ? 0 : PAD.left + band * (active + 0.5));
</script>

<div class="relative" bind:clientWidth={width}>
  <svg {width} height={H} role="img" aria-label={t("history.panel.chartLabel")} class="block overflow-visible">
    <!-- gridlines + y ticks -->
    {#each ticks as v (v)}
      <line
        x1={PAD.left}
        x2={width - PAD.right}
        y1={y(v)}
        y2={y(v)}
        stroke={v === 0 ? "var(--usage-axis)" : "var(--usage-grid)"}
        stroke-width="1"
        shape-rendering="crispEdges"
      />
      <text x={PAD.left - 6} y={y(v)} dy="0.32em" text-anchor="end" class="fill-fg-subtle text-[10px] tabular-nums">{formatTick(v)}</text>
    {/each}

    {#each stacks as stack, i (stack.day)}
      {@const bx = barX(i)}
      <g class="transition-opacity" opacity={active == null || active === i ? 1 : 0.55}>
        {#each segments(stack, bx) as seg, k (k)}
          <path d={seg.path} fill={seg.fill} />
        {/each}
      </g>
      {#if i % labelEvery === 0 || stacks.length <= 7}
        <text x={bx + barW / 2} y={H - 6} text-anchor="middle" class="fill-fg-subtle text-[10px] tabular-nums">{dayLabel(stack.day)}</text>
      {/if}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <rect
        x={PAD.left + band * i}
        y={PAD.top}
        width={band}
        height={plotH}
        fill="transparent"
        tabindex="0"
        role="img"
        aria-label="{longDay(stack.day)}: {formatDuration(stack.total)}"
        class="cursor-default outline-none focus-visible:stroke-focus"
        stroke-width="1.5"
        onpointerenter={() => (active = i)}
        onpointerleave={() => (active = null)}
        onfocus={() => (active = i)}
        onblur={() => (active = null)}
        onkeydown={(e) => {
          // [a11y] Esc hides the tooltip (WCAG 1.4.13) without reaching the TV.
          if (e.key === "Escape" && active != null) {
            e.preventDefault();
            active = null;
          }
        }}
      />
    {/each}
  </svg>

  {#if tooltip}
    <div
      class="pointer-events-none absolute top-0 z-10 w-max max-w-56 rounded-lg border border-line-strong bg-surface-0/95 px-3 py-2 text-xs shadow-xl"
      style="left: {tipLeft}px; transform: translateX({tipLeft > width / 2 ? 'calc(-100% - 12px)' : '12px'});"
      role="tooltip"
    >
      <div class="text-fg-muted">{longDay(tooltip.day)}</div>
      <div class="mt-0.5 text-sm font-semibold text-fg-strong">{formatDuration(tooltip.total)}</div>
      {#if tooltip.total > 0}
        <ul class="mt-1.5 space-y-1">
          {#each series as s, k (s.key)}
            {#if tooltip.values[k] > 0}
              <li class="flex items-center gap-2">
                <span class="h-0.5 w-3 shrink-0 rounded-full" style="background: {color(s)}"></span>
                <span class="font-medium text-fg tabular-nums">{formatDuration(tooltip.values[k])}</span>
                <span class="truncate text-fg-muted">{s.name}</span>
              </li>
            {/if}
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
</div>
