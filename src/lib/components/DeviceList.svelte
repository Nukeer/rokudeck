<script lang="ts">
  import { remote } from "../stores.svelte";
  import { appLabel, normalizeState, stateLabel } from "../format";
  import { t, tn } from "../i18n/index.svelte";
  import { settings } from "../settings.svelte";
  import Icon from "./Icon.svelte";
  import AppIcon from "./AppIcon.svelte";
  import ProgressBar from "./ProgressBar.svelte";
  import SleepTimerBadge from "./SleepTimerBadge.svelte"; // [sleepTimer]
  import RealtimeBadge from "./RealtimeBadge.svelte"; // [realtime]
</script>

<aside class="flex h-full min-h-0 flex-col border-r border-zinc-800 bg-zinc-900/60">
  <div class="flex items-center justify-between gap-2 px-4 pt-4 pb-3">
    <div class="flex min-w-0 items-center gap-2.5">
      <img src="/favicon.svg" alt="" class="size-8 shrink-0" />
      <div class="min-w-0">
        <h1 class="text-sm font-semibold tracking-wide text-zinc-100">RokuDeck</h1>
        <p class="text-xs text-zinc-500">
          {#if remote.scanning}{t("devices.scanning")}{:else}{tn("devices.count", remote.devices.length)}{/if}
        </p>
      </div>
    </div>
    <div class="flex shrink-0 items-center">
      <button
        class="flex size-8 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100 disabled:opacity-50"
        title={t("common.rescan")}
        aria-label={t("common.rescan")}
        disabled={remote.scanning}
        onclick={() => remote.discover()}
      >
        <Icon name="refresh" class="size-4 {remote.scanning ? 'animate-spin' : ''}" />
      </button>
      <button
        class="flex size-8 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
        title={t("devices.settings")}
        aria-label={t("devices.settings")}
        aria-haspopup="dialog"
        onclick={() => (settings.panelOpen = true)}
      >
        <Icon name="gear" class="size-4" />
      </button>
    </div>
  </div>

  <div class="min-h-0 flex-1 space-y-1.5 overflow-y-auto px-2 pb-3">
    {#if remote.scanning && remote.devices.length === 0}
      {#each [0, 1] as i (i)}
        <div class="animate-pulse rounded-xl bg-zinc-800/50 p-3">
          <div class="mb-2 h-3 w-24 rounded bg-zinc-700/60"></div>
          <div class="flex gap-2">
            <div class="h-8 w-11 rounded bg-zinc-700/60"></div>
            <div class="h-3 flex-1 rounded bg-zinc-700/40"></div>
          </div>
        </div>
      {/each}
    {/if}

    {#each remote.devices as device (device.serial)}
      {@const entry = remote.statuses.get(device.serial)}
      {@const status = entry?.status}
      {@const player = status?.player}
      {@const active = device.serial === remote.selectedSerial}
      {@const st = normalizeState(player?.state)}
      <button
        class="group w-full rounded-xl border p-3 text-left transition-colors {active
          ? 'border-violet-500/60 bg-violet-500/10'
          : 'border-transparent hover:bg-zinc-800/70'}"
        onclick={() => remote.select(device.serial)}
      >
        <div class="mb-2 flex items-center gap-2">
          <Icon name={device.isTv ? "tv" : "box"} class="size-4 shrink-0 {active ? 'text-violet-400' : 'text-zinc-500'}" />
          <span class="truncate text-sm font-medium text-zinc-100">{device.name}</span>
          <SleepTimerBadge serial={device.serial} /><!-- [sleepTimer] -->
          <RealtimeBadge serial={device.serial} /><!-- [realtime] -->
          {#if entry?.error}
            <span class="ml-auto size-2 shrink-0 rounded-full bg-red-500" title={entry.error}></span>
          {:else if status?.limited}
            <span class="ml-auto size-2 shrink-0 rounded-full bg-amber-400" title={t("devices.limited")}></span>
          {:else if status}
            <span class="ml-auto size-2 shrink-0 rounded-full bg-emerald-500"></span>
          {/if}
        </div>
        <div class="flex items-center gap-2.5">
          <AppIcon ip={device.ip} appId={status?.activeApp?.id} name={appLabel(status?.activeApp) ?? "?"} class="h-8 w-11" />
          <div class="min-w-0 flex-1">
            <div class="truncate text-xs text-zinc-300">
              {appLabel(status?.activeApp) ?? (entry?.error ? t("devices.noResponse") : "…")}
            </div>
            {#if player && st !== "stop"}
              <div class="mt-1 flex items-center gap-1.5">
                <span class="text-[10px] {st === 'play' ? 'text-violet-300' : 'text-zinc-500'}">
                  {st === "play" ? "▶" : st === "pause" ? "❚❚" : "…"}
                </span>
                {#if player.isLive}
                  <span class="rounded bg-red-500/20 px-1 text-[9px] font-bold text-red-300">{t("common.live")}</span>
                {:else}
                  <ProgressBar value={remote.positionOf(entry)} max={player.durationMs} class="h-1" />
                {/if}
              </div>
            {:else}
              <div class="mt-0.5 truncate text-[11px] text-zinc-500">{player ? stateLabel(player.state) : device.model}</div>
            {/if}
          </div>
        </div>
      </button>
    {/each}

    {#if remote.offline.length > 0}
      <h2 class="px-2 pt-3 pb-1 text-[10px] font-semibold tracking-wider text-zinc-500 uppercase">{t("devices.offlineHeader")}</h2>
      {#each remote.offline as known (known.serial)}
        {@const active = known.serial === remote.selectedSerial}
        {@const waking = remote.waking.has(known.serial)}
        <div
          class="flex items-center gap-2 rounded-xl border p-2 pl-3 transition-colors {active
            ? 'border-zinc-600 bg-zinc-800/60'
            : 'border-transparent hover:bg-zinc-800/50'}"
        >
          <button class="flex min-w-0 flex-1 items-center gap-2 text-left opacity-60" onclick={() => remote.select(known.serial)}>
            <Icon name={known.isTv ? "tv" : "box"} class="size-4 shrink-0 text-zinc-500" />
            <span class="min-w-0">
              <span class="block truncate text-sm text-zinc-300">{known.name}</span>
              <span class="block truncate text-[11px] text-zinc-500">{waking ? t("devices.waiting") : t("devices.off")}</span>
            </span>
          </button>
          <button
            class="flex h-7 shrink-0 items-center gap-1 rounded-lg bg-zinc-800 px-2 text-[11px] font-medium text-zinc-200 hover:bg-violet-600 hover:text-white disabled:pointer-events-none disabled:opacity-70"
            title={t("devices.wakeTitle")}
            disabled={waking}
            onclick={() => remote.wake(known.serial)}
          >
            <Icon name={waking ? "refresh" : "power"} class="size-3.5 {waking ? 'animate-spin' : ''}" />
            {waking ? t("common.turningOn") : t("common.powerOn")}
          </button>
        </div>
      {/each}
    {/if}
  </div>
</aside>
