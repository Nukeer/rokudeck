<script lang="ts">
  // Always mounted (App.svelte): subscribes the sleep timer and parental stores to backend events
  // and shows the sleep timer warning ("A TV vai desligar em 1 min") with Cancel / +15 min.
  import { parental } from "../parental.svelte";
  import { schedules } from "../schedules.svelte"; // [schedules]
  import { formatCountdown, sleepTimers } from "../sleepTimer.svelte";
  import { remote } from "../stores.svelte";
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import { displayNameFor } from "../devices.svelte"; // [devices]

  $effect(() => sleepTimers.init());
  $effect(() => parental.init());
  $effect(() => schedules.init()); // [schedules]
</script>

{#if sleepTimers.warnings.length > 0}
  <div class="pointer-events-none fixed top-4 left-1/2 z-50 flex w-96 max-w-[calc(100vw-2rem)] -translate-x-1/2 flex-col gap-2" role="alert">
    {#each sleepTimers.warnings as w (w.serial)}
      {@const timer = sleepTimers.bySerial(w.serial)}
      {@const endsAt = timer?.endsAt ?? w.firesAt}
      {@const time = formatCountdown(endsAt - remote.now)}
      <div class="pointer-events-auto rounded-xl border border-amber-500/40 bg-zinc-900/95 p-3 text-sm text-zinc-100 shadow-2xl backdrop-blur">
        <div class="flex items-start gap-2">
          <Icon name="timer" class="mt-0.5 size-4 shrink-0 text-amber-400" />
          <p class="flex-1 font-medium">
            {(timer?.action ?? "powerOff") === "home"
              ? t("sleepTimer.warningHome", { device: displayNameFor(w.serial, w.deviceName), time })
              : t("sleepTimer.warningPowerOff", { device: displayNameFor(w.serial, w.deviceName), time })}
          </p>
          <button
            class="text-zinc-400 hover:text-zinc-100"
            aria-label={t("sleepTimer.dismiss")}
            title={t("sleepTimer.dismiss")}
            onclick={() => sleepTimers.dismissWarning(w.serial)}
          >
            <Icon name="x" class="size-4" />
          </button>
        </div>
        <div class="mt-2.5 flex justify-end gap-2">
          <button
            class="rounded-lg bg-zinc-800 px-3 py-1.5 text-xs font-medium text-zinc-200 hover:bg-zinc-700"
            onclick={() => sleepTimers.cancel(w.serial)}>{t("sleepTimer.cancel")}</button
          >
          <button
            class="rounded-lg bg-violet-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-violet-500"
            onclick={() => sleepTimers.extend(w.serial)}>{t("sleepTimer.extend")}</button
          >
        </div>
      </div>
    {/each}
  </div>
{/if}
