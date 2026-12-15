<script lang="ts">
  import { remote } from "../stores.svelte";
  import { appLabel, formatTime, normalizeState, powerLabel, stateLabel } from "../format";
  import { t } from "../i18n/index.svelte";
  import AppIcon from "./AppIcon.svelte";
  import ProgressBar from "./ProgressBar.svelte";
  import Icon from "./Icon.svelte";
  import SleepTimerButton from "./SleepTimerButton.svelte"; // [sleepTimer]
  import DeviceNameHeading from "./DeviceNameHeading.svelte"; // [devices]

  const device = $derived(remote.selected);
  const entry = $derived(remote.selectedEntry);
  const status = $derived(entry?.status ?? null);
  const player = $derived(status?.player ?? null);
  const st = $derived(normalizeState(player?.state));
  const position = $derived(remote.positionOf(entry));
  const duration = $derived(player?.durationMs && player.durationMs > 0 ? player.durationMs : null);
  const remaining = $derived(position != null && duration != null ? Math.max(0, duration - position) : null);
  const showPlayer = $derived(player != null && st !== "stop");
  const live = $derived(remote.liveChannel);
  const signal = $derived(live?.signalQuality != null ? Math.max(0, Math.min(100, live.signalQuality)) : null);
  const signalColor = $derived(signal == null ? "" : signal >= 60 ? "bg-success" : signal >= 30 ? "bg-warn-solid" : "bg-danger");

  const badge: Record<string, string> = {
    play: "bg-success/15 text-success-fg-strong",
    pause: "bg-warn/15 text-warn-fg",
    buffer: "bg-info/15 text-info-fg-strong",
    stop: "bg-surface-3/50 text-fg-muted",
    other: "bg-surface-3/50 text-fg-secondary",
  };
</script>

{#if device}
  <section class="rounded-2xl border border-line bg-surface-1/70 p-5" data-testid="now-playing">
    <div class="mb-4 flex items-start justify-between gap-3">
      <div class="min-w-0 flex-1">
        <DeviceNameHeading {device} /><!-- [devices] -->
        <p class="truncate text-xs text-fg-subtle">{device.model} · {device.ip}</p>
      </div>
      <SleepTimerButton serial={device.serial} /><!-- [sleepTimer] -->
      <span class="flex shrink-0 items-center gap-1.5 rounded-full bg-surface-2 px-2.5 py-1 text-xs text-fg-secondary">
        <Icon name="power" class="size-3.5 {(status?.powerMode ?? device.powerMode) === 'PowerOn' ? 'text-success-fg' : 'text-fg-subtle'}" />
        {powerLabel(status?.powerMode ?? device.powerMode)}
      </span>
    </div>

    {#if status?.limited}
      <div class="mb-4 flex gap-2.5 rounded-xl border border-warn/30 bg-warn/10 p-3 text-xs text-warn-fg-strong">
        <Icon name="warn" class="size-4 shrink-0 text-warn-fg-muted" />
        <p>{@html t("nowPlaying.limitedHtml")}</p>
      </div>
    {/if}

    {#if entry?.error && !status}
      <div class="flex items-center gap-2 rounded-xl bg-danger/10 p-3 text-sm text-danger-fg">
        <Icon name="warn" class="size-4" />{entry.error}
      </div>
    {:else if !status}
      <div class="flex animate-pulse items-center gap-4">
        <div class="h-[72px] w-24 rounded-lg bg-surface-2"></div>
        <div class="h-4 w-40 rounded bg-surface-2"></div>
      </div>
    {:else if remote.onLiveTv}
      <div class="flex items-center gap-4">
        <AppIcon ip={device.ip} appId={status.activeApp?.id} name={appLabel(status.activeApp) ?? "TV"} class="h-[72px] w-24" />
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            {#if live}
              <span class="rounded-md bg-accent-strong px-1.5 py-0.5 font-mono text-xs font-semibold text-on-accent tabular-nums">{live.number}</span>
              <span class="truncate text-sm font-medium text-fg-soft">{live.name || t("nowPlaying.unnamedChannel")}</span>
            {:else}
              <span class="truncate text-sm font-medium text-fg-soft">{status.activeApp?.name ?? t("nowPlaying.liveTv")}</span>
            {/if}
            <span class="rounded-full bg-danger/20 px-2 py-0.5 text-[11px] font-bold tracking-wide text-danger-fg">{t("common.live")}</span>
            {#if live?.programRating}
              <span class="rounded border border-line-stronger px-1.5 text-[11px] font-semibold text-fg-secondary" title={t("nowPlaying.rating")}
                >{live.programRating}</span
              >
            {/if}
          </div>
          {#if live?.programTitle}
            <p class="mt-1 truncate text-base font-semibold text-fg-strong" title={live.programTitle}>{live.programTitle}</p>
          {:else if live}
            <p class="mt-1 text-xs text-fg-subtle italic">{t("nowPlaying.noProgramInfo")}</p>
          {:else}
            <p class="mt-1 text-xs text-fg-subtle">{t("nowPlaying.loadingChannel")}</p>
          {/if}
        </div>
      </div>
      {#if live?.programDescription}
        <p class="mt-3 line-clamp-2 text-xs leading-relaxed text-fg-muted" title={live.programDescription}>{live.programDescription}</p>
      {/if}
      {#if signal != null}
        <div class="mt-4 flex items-center gap-2 text-xs text-fg-muted">
          <Icon name="signal" class="size-4 shrink-0 text-fg-subtle" />
          <span class="shrink-0">{t("nowPlaying.signal")}</span>
          <div class="h-1.5 flex-1 overflow-hidden rounded-full bg-surface-2" role="meter" aria-label={t("nowPlaying.signalQuality")} aria-valuemin={0} aria-valuemax={100} aria-valuenow={signal}>
            <div class="h-full rounded-full transition-[width] duration-300 {signalColor}" style="width: {signal}%"></div>
          </div>
          <span class="w-9 shrink-0 text-right tabular-nums text-fg-secondary">{signal}%</span>
        </div>
      {/if}
    {:else}
      <div class="flex items-center gap-4">
        <AppIcon ip={device.ip} appId={status.activeApp?.id} name={appLabel(status.activeApp) ?? "?"} class="h-[72px] w-24" decorative />
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <span class="truncate text-base font-medium text-fg">{appLabel(status.activeApp) ?? t("nowPlaying.noApp")}</span>
            {#if showPlayer}
              <span class="rounded-full px-2 py-0.5 text-[11px] font-medium {badge[st]}">{stateLabel(player?.state)}</span>
            {/if}
            {#if player?.isLive}
              <span class="rounded-full bg-danger/20 px-2 py-0.5 text-[11px] font-bold tracking-wide text-danger-fg">{t("common.live")}</span>
            {/if}
          </div>
          {#if showPlayer}
            {#if player?.title}
              <p class="mt-1 truncate text-sm text-fg-secondary" title={player.title}>{player.title}</p>
            {:else}
              <p class="mt-1 text-xs text-fg-subtle italic">{t("nowPlaying.noTitle")}</p>
            {/if}
          {:else}
            <p class="mt-1 text-xs text-fg-subtle">
              {status.activeApp?.kind === "menu" || !status.activeApp?.id ? t("nowPlaying.onHome") : t("nowPlaying.nothingPlaying")}
            </p>
          {/if}
        </div>
      </div>

      {#if showPlayer && (position != null || player?.isLive)}
        <div class="mt-4">
          <ProgressBar value={position} max={duration} live={player?.isLive && duration == null} />
          <div class="mt-1.5 flex items-center justify-between text-xs tabular-nums text-fg-muted">
            <span class="text-fg-soft">{formatTime(position)}</span>
            {#if remaining != null}
              <span>{t("common.remaining", { time: formatTime(remaining) })}</span>
            {/if}
            <span>{duration != null ? formatTime(duration) : player?.isLive ? t("common.liveLower") : "--:--"}</span>
          </div>
        </div>
      {/if}
    {/if}
  </section>
{/if}
