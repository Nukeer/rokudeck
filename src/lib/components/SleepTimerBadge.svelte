<script lang="ts">
  // Small timer badge for a device in the sidebar while its sleep timer is running.
  import { formatCountdown, sleepTimers } from "../sleepTimer.svelte";
  import { remote } from "../stores.svelte";
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let { serial }: { serial: string } = $props();

  const timer = $derived(sleepTimers.bySerial(serial));
</script>

{#if timer}
  <span
    class="flex shrink-0 items-center gap-0.5 rounded-md bg-amber-500/15 px-1 py-0.5 text-[10px] font-medium text-amber-300 tabular-nums"
    title={t("sleepTimer.badge")}
    aria-label={t("sleepTimer.badge")}
  >
    <Icon name="timer" class="size-3" />
    {#if timer.endsAt != null}{formatCountdown(timer.endsAt - remote.now)}{/if}
  </span>
{/if}
