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
      class="pointer-events-auto flex w-full max-w-md items-center gap-3 rounded-xl border border-accent/30 bg-surface-1/95 px-3 py-2 text-sm text-fg shadow-xl backdrop-blur"
    >
      <Icon name="refresh" class="size-4 shrink-0 text-accent-fg" />
      {#if installing}
        <div class="min-w-0 flex-1 space-y-1">
          <p class="truncate text-xs text-fg-secondary"><UpdateProgressLabel /></p>
          <ProgressBar value={updater.progress?.downloaded ?? 0} max={updater.progress?.total ?? null} class="h-1" />
        </div>
      {:else}
        <span class="min-w-0 flex-1 truncate">
          {#if updater.status === "error" && updater.error}
            <span class="text-danger-fg" title={updater.error}>{updater.error}</span>
          {:else}
            {t("updater.bannerText", { version: updater.info.version })}
          {/if}
        </span>
        <button
          class="shrink-0 rounded-lg bg-accent-strong px-2.5 py-1 text-xs font-medium text-on-accent hover:bg-accent disabled:opacity-50"
          disabled={updater.busy}
          onclick={() => updater.install()}
        >
          {t("updater.bannerUpdate")}
        </button>
        <button
          class="shrink-0 rounded-lg px-2 py-1 text-xs text-fg-muted hover:bg-surface-2 hover:text-fg"
          onclick={() => updater.dismissBanner()}
        >
          {t("updater.bannerLater")}
        </button>
      {/if}
    </div>
  </div>
{/if}
