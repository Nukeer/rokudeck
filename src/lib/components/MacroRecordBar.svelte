<script lang="ts">
  // [macros] Always mounted (App.svelte): subscribes the macros store to backend events and, while
  // recording, shows a floating "Recording macro" bar with Stop / Discard on every tab.
  import { macroRecorder } from "../macroRecorder.svelte";
  import { macros, macrosSettings } from "../macros.svelte";
  import { t, tn } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let { onStop }: { onStop?: () => void } = $props();

  $effect(() => macros.init());

  // Turning the feature off while recording drops the recording.
  $effect(() => {
    if (!macrosSettings().enabled && macroRecorder.recording) macroRecorder.discard();
  });

  function stop() {
    macros.stopRecording();
    onStop?.();
  }
</script>

{#if macroRecorder.recording}
  <div
    class="fixed top-14 left-1/2 z-40 flex -translate-x-1/2 items-center gap-3 rounded-2xl border border-danger/40 bg-surface-1/95 py-2 pr-2 pl-3.5 text-sm text-fg shadow-2xl backdrop-blur"
    role="status"
  >
    <span class="relative flex size-2.5">
      <span class="absolute inset-0 animate-ping rounded-full bg-danger/70"></span>
      <span class="relative size-2.5 rounded-full bg-danger"></span>
    </span>
    <span class="font-medium">{t("macros.recordingBadge")}</span>
    <span class="text-xs text-fg-muted tabular-nums">{tn("macros.recordingCount", macroRecorder.count)}</span>
    <button
      class="rounded-lg px-2.5 py-1.5 text-xs font-medium text-fg-secondary hover:bg-surface-2"
      onclick={() => macroRecorder.discard()}>{t("macros.discardRecording")}</button
    >
    <button
      class="flex items-center gap-1.5 rounded-lg bg-danger-strong px-2.5 py-1.5 text-xs font-medium text-on-accent hover:bg-danger"
      onclick={stop}
    >
      <Icon name="x" class="size-3.5" />{t("macros.stopRecording")}
    </button>
  </div>
{/if}
