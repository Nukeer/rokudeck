<script lang="ts">
  // Small banner at the bottom of the main window when a newer version is available
  // (`update-available` from the startup check). "Later" hides it for this session.
  // Also owns the updater store's lifetime (event listeners), since it is always mounted.
  import { onMount } from "svelte";
  import { t } from "../i18n/index.svelte";
  import { updater } from "../updater.svelte";
  import Icon from "./Icon.svelte";
  import ProgressBar from "./ProgressBar.svelte";
  import UpdateProgressLabel from "./UpdateProgressLabel.svelte";

  onMount(() => updater.init());

  const installing = $derived(updater.status === "downloading" || updater.status === "installing");
</script>

{#if updater.showBanner && updater.info}
  <div class="pointer-events-none fixed inset-x-0 bottom-4 z-30 flex justify-center px-4">
    <div
      role="status"
      class="pointer-events-auto flex w-full max-w-md items-center gap-3 rounded-xl border border-violet-500/30 bg-zinc-900/95 px-3 py-2 text-sm text-zinc-100 shadow-xl backdrop-blur"
    >
      <Icon name="refresh" class="size-4 shrink-0 text-violet-300" />
      {#if installing}
        <div class="min-w-0 flex-1 space-y-1">
          <p class="truncate text-xs text-zinc-300"><UpdateProgressLabel /></p>
          <ProgressBar value={updater.progress?.downloaded ?? 0} max={updater.progress?.total ?? null} class="h-1" />
        </div>
      {:else}
        <span class="min-w-0 flex-1 truncate">
          {#if updater.status === "error" && updater.error}
            <span class="text-red-300" title={updater.error}>{updater.error}</span>
          {:else}
            {t("updater.bannerText", { version: updater.info.version })}
          {/if}
        </span>
        <button
          class="shrink-0 rounded-lg bg-violet-600 px-2.5 py-1 text-xs font-medium text-white hover:bg-violet-500 disabled:opacity-50"
          disabled={updater.busy}
          onclick={() => updater.install()}
        >
          {t("updater.bannerUpdate")}
        </button>
        <button
          class="shrink-0 rounded-lg px-2 py-1 text-xs text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
          onclick={() => updater.dismissBanner()}
        >
          {t("updater.bannerLater")}
        </button>
      {/if}
    </div>
  </div>
{/if}
