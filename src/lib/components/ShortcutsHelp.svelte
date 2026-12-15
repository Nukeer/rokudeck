<script lang="ts">
  import Icon from "./Icon.svelte";
  import { t } from "../i18n/index.svelte";

  let open = $state(false);

  const shortcuts: [string, string][] = $derived([
    ["← ↑ → ↓", t("keyboardHelp.arrows")],
    ["Enter", t("keyboardHelp.ok")],
    ["Backspace / Esc", t("keyboardHelp.back")],
    ["H", t("keyboardHelp.home")],
    [t("keyboardHelp.spaceKey"), t("keyboardHelp.playPause")],
    [", / .", t("keyboardHelp.revFwd")],
    ["+ / -", t("keyboardHelp.volume")],
    ["M", t("keyboardHelp.mute")],
    ["R", t("keyboardHelp.replay")],
    ["I", t("keyboardHelp.options")],
  ]);
</script>

<div class="relative">
  <button
    class="flex items-center gap-1.5 rounded-lg px-2 py-1 text-xs text-fg-muted hover:bg-surface-2 hover:text-fg"
    aria-expanded={open}
    title={t("keyboardHelp.title")}
    onclick={() => (open = !open)}
  >
    <Icon name="help" class="size-4" /><span class="max-[1000px]:hidden">{t("keyboardHelp.button")}</span>
  </button>
  {#if open}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="absolute top-9 right-0 z-30 w-64 rounded-xl border border-line-strong bg-surface-1 p-3 shadow-2xl"
      onmouseleave={() => (open = false)}
    >
      <h4 class="mb-2 text-xs font-semibold tracking-wider text-fg-muted uppercase">{t("keyboardHelp.title")}</h4>
      <dl class="space-y-1.5 text-xs">
        {#each shortcuts as [keys, action] (keys)}
          <div class="flex items-center justify-between gap-2">
            <dt><kbd class="rounded border border-line-strong bg-surface-2 px-1.5 py-0.5 font-mono text-[10px] text-fg-soft">{keys}</kbd></dt>
            <dd class="text-fg-muted">{action}</dd>
          </div>
        {/each}
      </dl>
      <p class="mt-3 text-[11px] text-fg-subtle">{t("keyboardHelp.note")}</p>
    </div>
  {/if}
</div>
