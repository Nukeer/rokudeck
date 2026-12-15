<script lang="ts">
  // [devices] Inline nickname editor (sidebar, NowPlaying and OfflinePanel headers).
  // Enter saves, Esc cancels; "Restaurar nome original" removes the nickname.
  import { onMount, untrack } from "svelte";
  import { MAX_ALIAS_CHARS } from "../devices";
  import { aliasOf, setAlias } from "../devices.svelte";
  import { t } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let {
    serial,
    original,
    onclose,
    size = "sm",
  }: {
    serial: string;
    /** The name the TV reports. */
    original: string;
    onclose: () => void;
    size?: "sm" | "lg";
  } = $props();

  // Initial value only (the editor is recreated for each edit).
  let value = $state(untrack(() => aliasOf(serial) ?? original));
  const hasAlias = $derived(aliasOf(serial) != null);
  let input: HTMLInputElement | undefined = $state();
  let busy = $state(false);

  onMount(() => {
    input?.focus();
    input?.select();
  });

  async function save() {
    if (busy) return;
    busy = true;
    const v = value.trim();
    // Typing the TV's own name back is the same as having no nickname.
    const ok = await setAlias(serial, v === original.trim() ? "" : v);
    busy = false;
    if (ok) onclose();
    else input?.focus();
  }

  async function restore() {
    busy = true;
    const ok = await setAlias(serial, "");
    busy = false;
    if (ok) onclose();
  }

  function onkeydown(e: KeyboardEvent) {
    // Keep the keys away from the global handlers (Esc would also close the Settings panel).
    e.stopPropagation();
    if (e.key === "Enter") {
      e.preventDefault();
      void save();
    } else if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    }
  }
</script>

<div class="min-w-0 flex-1">
  <div class="flex items-center gap-1">
    <input
      bind:this={input}
      bind:value
      {onkeydown}
      maxlength={MAX_ALIAS_CHARS}
      disabled={busy}
      aria-label={t("deviceNames.aliasLabel", { name: original })}
      placeholder={t("deviceNames.aliasPlaceholder")}
      class="min-w-0 flex-1 rounded-lg border border-violet-500/60 bg-zinc-950 px-2 text-zinc-100 focus:outline-none {size === 'lg'
        ? 'py-1 text-lg font-semibold'
        : 'py-0.5 text-sm'}"
    />
    <button
      class="flex size-7 shrink-0 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
      title={t("deviceNames.forgetCancel")}
      aria-label={t("deviceNames.forgetCancel")}
      onclick={onclose}
    >
      <Icon name="x" class="size-4" />
    </button>
  </div>
  <div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-zinc-500">
    <span>{t("deviceNames.aliasHint")}</span>
    {#if hasAlias}
      <button class="text-violet-300 hover:text-violet-200 hover:underline" title={t("deviceNames.originalName", { name: original })} onclick={restore}>
        {t("deviceNames.restore")}
      </button>
    {:else}
      <span class="truncate">{t("deviceNames.originalName", { name: original })}</span>
    {/if}
  </div>
</div>
