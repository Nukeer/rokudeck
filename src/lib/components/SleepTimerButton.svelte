<script lang="ts">
  // Sleep timer button (NowPlaying header) + popover: presets, custom minutes, "when the video
  // ends", and the countdown with Cancel while a timer is running.
  import {
    formatCountdown,
    SLEEP_TIMER_MAX_MINUTES,
    SLEEP_TIMER_PRESETS,
    sleepTimers,
    sleepTimerSettings,
  } from "../sleepTimer.svelte";
  import { remote } from "../stores.svelte";
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let { serial }: { serial: string } = $props();

  let open = $state(false);
  let custom = $state<number | null>(null);
  let busy = $state(false);
  let root = $state<HTMLElement | null>(null);

  const cfg = $derived(sleepTimerSettings());
  const timer = $derived(sleepTimers.bySerial(serial));
  const remaining = $derived(timer?.endsAt != null ? timer.endsAt - remote.now : null);
  const customValid = $derived(
    custom != null && Number.isInteger(custom) && custom >= 1 && custom <= SLEEP_TIMER_MAX_MINUTES,
  );
  const customInvalid = $derived(custom != null && !customValid);
  const activeLabel = $derived.by(() => {
    if (!timer) return "";
    const home = timer.action === "home";
    if (timer.mode.kind === "endOfVideo") {
      return home ? t("sleepTimer.activeEndOfVideoHome") : t("sleepTimer.activeEndOfVideoPowerOff");
    }
    return home ? t("sleepTimer.activeHome") : t("sleepTimer.activePowerOff");
  });

  // Close when the selected device changes.
  $effect(() => {
    void serial;
    open = false;
  });

  async function start(minutes: number | null) {
    busy = true;
    const ok = await sleepTimers.start(serial, minutes == null ? { kind: "endOfVideo" } : { kind: "minutes", minutes });
    busy = false;
    if (ok) {
      custom = null;
      open = false;
    }
  }

  async function cancel() {
    busy = true;
    await sleepTimers.cancel(serial);
    busy = false;
  }

  function onWindowPointerDown(e: PointerEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }

  // Keys inside the popover must not reach App.svelte's global handler (it would send them to the TV).
  function onKeydown(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Escape") open = false;
  }
</script>

<svelte:window onpointerdown={onWindowPointerDown} />

{#if cfg.enabled}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="relative ml-auto shrink-0" bind:this={root} onkeydown={onKeydown}>
    <button
      class="flex h-7 items-center gap-1.5 rounded-full px-2.5 text-xs transition-colors {timer
        ? 'bg-amber-500/15 text-amber-300 hover:bg-amber-500/25'
        : 'bg-zinc-800 text-zinc-300 hover:bg-zinc-700 hover:text-zinc-100'}"
      title={t("sleepTimer.button")}
      aria-label={t("sleepTimer.button")}
      aria-haspopup="dialog"
      aria-expanded={open}
      onclick={() => (open = !open)}
    >
      <Icon name="timer" class="size-3.5" />
      {#if timer}
        <span class="tabular-nums">{remaining != null ? formatCountdown(remaining) : t("sleepTimer.endOfVideo")}</span>
      {/if}
    </button>

    {#if open}
      <div
        role="dialog"
        aria-label={t("sleepTimer.popoverTitle")}
        class="absolute top-full right-0 z-30 mt-2 w-72 rounded-xl border border-zinc-700 bg-zinc-900 p-3 shadow-2xl"
      >
        <h3 class="mb-2 flex items-center gap-1.5 text-xs font-semibold text-zinc-200">
          <Icon name="timer" class="size-3.5 text-violet-300" />{t("sleepTimer.popoverTitle")}
        </h3>

        {#if timer}
          <div class="mb-3 rounded-lg border border-amber-500/30 bg-amber-500/10 p-2.5">
            <p class="text-xs text-amber-200">{activeLabel}</p>
            {#if remaining != null}
              <p class="mt-0.5 text-2xl font-semibold text-zinc-50 tabular-nums">{formatCountdown(remaining)}</p>
            {:else}
              <p class="mt-0.5 text-xs text-zinc-400 italic">{t("sleepTimer.waitingVideo")}</p>
            {/if}
            <div class="mt-2 flex gap-2">
              <button
                class="flex-1 rounded-lg bg-zinc-800 px-2 py-1.5 text-xs font-medium text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
                disabled={busy}
                onclick={cancel}>{t("sleepTimer.cancel")}</button
              >
              <button
                class="flex-1 rounded-lg bg-zinc-800 px-2 py-1.5 text-xs font-medium text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
                disabled={busy}
                onclick={() => sleepTimers.extend(serial)}>{t("sleepTimer.extend")}</button
              >
            </div>
          </div>
        {/if}

        <p class="mb-1.5 text-[11px] font-medium tracking-wide text-zinc-500 uppercase">{t("sleepTimer.presets")}</p>
        <div class="grid grid-cols-5 gap-1.5">
          {#each SLEEP_TIMER_PRESETS as m (m)}
            <button
              class="rounded-lg bg-zinc-800 px-1 py-1.5 text-xs font-medium text-zinc-200 hover:bg-violet-600 hover:text-white disabled:opacity-50"
              disabled={busy}
              onclick={() => start(m)}>{t("sleepTimer.minutes", { count: m })}</button
            >
          {/each}
        </div>

        <form
          class="mt-2 flex gap-1.5"
          onsubmit={(e) => {
            e.preventDefault();
            if (customValid && custom != null) void start(custom);
          }}
        >
          <input
            type="number"
            min="1"
            max={SLEEP_TIMER_MAX_MINUTES}
            step="1"
            inputmode="numeric"
            placeholder={t("sleepTimer.custom")}
            aria-label={t("sleepTimer.custom")}
            title={customInvalid ? t("sleepTimer.invalidMinutes") : t("sleepTimer.custom")}
            bind:value={custom}
            class="min-w-0 flex-1 rounded-lg border bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 focus:outline-none {customInvalid
              ? 'border-red-500/60'
              : 'border-zinc-700 focus:border-violet-500'}"
          />
          <button
            type="submit"
            class="rounded-lg bg-violet-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-violet-500 disabled:opacity-50"
            disabled={busy || !customValid}>{t("sleepTimer.start")}</button
          >
        </form>

        <button
          class="mt-2 flex w-full items-center justify-center gap-1.5 rounded-lg bg-zinc-800 px-2 py-1.5 text-xs font-medium text-zinc-200 hover:bg-violet-600 hover:text-white disabled:opacity-50"
          disabled={busy}
          title={t("sleepTimer.endOfVideoHint")}
          onclick={() => start(null)}
        >
          <Icon name="play" class="size-3" />{t("sleepTimer.endOfVideo")}
        </button>
        <p class="mt-2 text-[11px] leading-snug text-zinc-500">{t("sleepTimer.endOfVideoHint")}</p>
        <p class="mt-1 text-[11px] leading-snug text-zinc-500">{t("sleepTimer.restartNote")}</p>
      </div>
    {/if}
  </div>
{/if}
