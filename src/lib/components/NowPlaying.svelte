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
  const signalColor = $derived(signal == null ? "" : signal >= 60 ? "bg-emerald-500" : signal >= 30 ? "bg-amber-400" : "bg-red-500");

  const badge: Record<string, string> = {
    play: "bg-emerald-500/15 text-emerald-300",
    pause: "bg-amber-500/15 text-amber-300",
    buffer: "bg-sky-500/15 text-sky-300",
    stop: "bg-zinc-700/50 text-zinc-400",
    other: "bg-zinc-700/50 text-zinc-300",
  };
</script>

{#if device}
  <section class="rounded-2xl border border-zinc-800 bg-zinc-900/70 p-5" data-testid="now-playing">
    <div class="mb-4 flex items-start justify-between gap-3">
      <div class="min-w-0 flex-1">
        <DeviceNameHeading {device} /><!-- [devices] -->
        <p class="truncate text-xs text-zinc-500">{device.model} · {device.ip}</p>
      </div>
      <SleepTimerButton serial={device.serial} /><!-- [sleepTimer] -->
      <span class="flex shrink-0 items-center gap-1.5 rounded-full bg-zinc-800 px-2.5 py-1 text-xs text-zinc-300">
        <Icon name="power" class="size-3.5 {(status?.powerMode ?? device.powerMode) === 'PowerOn' ? 'text-emerald-400' : 'text-zinc-500'}" />
        {powerLabel(status?.powerMode ?? device.powerMode)}
      </span>
    </div>

    {#if status?.limited}
      <div class="mb-4 flex gap-2.5 rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 text-xs text-amber-200">
        <Icon name="warn" class="size-4 shrink-0 text-amber-400" />
        <p>{@html t("nowPlaying.limitedHtml")}</p>
      </div>
    {/if}

    {#if entry?.error && !status}
      <div class="flex items-center gap-2 rounded-xl bg-red-500/10 p-3 text-sm text-red-300">
        <Icon name="warn" class="size-4" />{entry.error}
      </div>
    {:else if !status}
      <div class="flex animate-pulse items-center gap-4">
        <div class="h-[72px] w-24 rounded-lg bg-zinc-800"></div>
        <div class="h-4 w-40 rounded bg-zinc-800"></div>
      </div>
    {:else if remote.onLiveTv}
      <div class="flex items-center gap-4">
        <AppIcon ip={device.ip} appId={status.activeApp?.id} name={appLabel(status.activeApp) ?? "TV"} class="h-[72px] w-24" />
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            {#if live}
              <span class="rounded-md bg-violet-600 px-1.5 py-0.5 font-mono text-xs font-semibold text-white tabular-nums">{live.number}</span>
              <span class="truncate text-sm font-medium text-zinc-200">{live.name || t("nowPlaying.unnamedChannel")}</span>
            {:else}
              <span class="truncate text-sm font-medium text-zinc-200">{status.activeApp?.name ?? t("nowPlaying.liveTv")}</span>
            {/if}
            <span class="rounded-full bg-red-500/20 px-2 py-0.5 text-[11px] font-bold tracking-wide text-red-300">{t("common.live")}</span>
            {#if live?.programRating}
              <span class="rounded border border-zinc-600 px-1.5 text-[11px] font-semibold text-zinc-300" title={t("nowPlaying.rating")}
                >{live.programRating}</span
              >
            {/if}
          </div>
          {#if live?.programTitle}
            <p class="mt-1 truncate text-base font-semibold text-zinc-50" title={live.programTitle}>{live.programTitle}</p>
          {:else if live}
            <p class="mt-1 text-xs text-zinc-500 italic">{t("nowPlaying.noProgramInfo")}</p>
          {:else}
            <p class="mt-1 text-xs text-zinc-500">{t("nowPlaying.loadingChannel")}</p>
          {/if}
        </div>
      </div>
      {#if live?.programDescription}
        <p class="mt-3 line-clamp-2 text-xs leading-relaxed text-zinc-400" title={live.programDescription}>{live.programDescription}</p>
      {/if}
      {#if signal != null}
        <div class="mt-4 flex items-center gap-2 text-xs text-zinc-400">
          <Icon name="signal" class="size-4 shrink-0 text-zinc-500" />
          <span class="shrink-0">{t("nowPlaying.signal")}</span>
          <div class="h-1.5 flex-1 overflow-hidden rounded-full bg-zinc-800" role="meter" aria-label={t("nowPlaying.signalQuality")} aria-valuemin={0} aria-valuemax={100} aria-valuenow={signal}>
            <div class="h-full rounded-full transition-[width] duration-300 {signalColor}" style="width: {signal}%"></div>
          </div>
          <span class="w-9 shrink-0 text-right tabular-nums text-zinc-300">{signal}%</span>
        </div>
      {/if}
    {:else}
      <div class="flex items-center gap-4">
        <AppIcon ip={device.ip} appId={status.activeApp?.id} name={appLabel(status.activeApp) ?? "?"} class="h-[72px] w-24" />
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <span class="truncate text-base font-medium text-zinc-100">{appLabel(status.activeApp) ?? t("nowPlaying.noApp")}</span>
            {#if showPlayer}
              <span class="rounded-full px-2 py-0.5 text-[11px] font-medium {badge[st]}">{stateLabel(player?.state)}</span>
            {/if}
            {#if player?.isLive}
              <span class="rounded-full bg-red-500/20 px-2 py-0.5 text-[11px] font-bold tracking-wide text-red-300">{t("common.live")}</span>
            {/if}
          </div>
          {#if showPlayer}
            {#if player?.title}
              <p class="mt-1 truncate text-sm text-zinc-300" title={player.title}>{player.title}</p>
            {:else}
              <p class="mt-1 text-xs text-zinc-500 italic">{t("nowPlaying.noTitle")}</p>
            {/if}
          {:else}
            <p class="mt-1 text-xs text-zinc-500">
              {status.activeApp?.kind === "menu" || !status.activeApp?.id ? t("nowPlaying.onHome") : t("nowPlaying.nothingPlaying")}
            </p>
          {/if}
        </div>
      </div>

      {#if showPlayer && (position != null || player?.isLive)}
        <div class="mt-4">
          <ProgressBar value={position} max={duration} live={player?.isLive && duration == null} />
          <div class="mt-1.5 flex items-center justify-between text-xs tabular-nums text-zinc-400">
            <span class="text-zinc-200">{formatTime(position)}</span>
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
