<script lang="ts">
  // [realtime] Small per-device indicator: violet "real time" while ECP-2 is connected, dimmed while
  // falling back to polling. Hidden when the option is off.
  import { t } from "../i18n/index.svelte";
  import { realtime } from "../realtime.svelte";
  import Icon from "./Icon.svelte";

  let { serial }: { serial: string } = $props();

  const state = $derived(realtime.enabled ? (realtime.states.get(serial)?.state ?? null) : null);
  const connected = $derived(state === "connected");
</script>

{#if state}
  <span
    class="inline-flex shrink-0 items-center gap-0.5 rounded px-1 text-[9px] font-semibold tracking-wide uppercase {connected
      ? 'bg-violet-500/20 text-violet-300'
      : 'bg-zinc-800 text-zinc-500'}"
    title={connected ? t("realtime.badgeConnected") : t("realtime.badgeFallback")}
    aria-label={connected ? t("realtime.badgeConnected") : t("realtime.badgeFallback")}
  >
    <Icon name="bolt" class="size-2.5" />{t("realtime.badge")}
  </span>
{/if}
