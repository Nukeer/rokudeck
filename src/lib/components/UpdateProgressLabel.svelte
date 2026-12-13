<script lang="ts">
  // Text for the update download/install progress ("Downloading… 42%").
  import { t } from "../i18n/index.svelte";
  import { updater } from "../updater.svelte";

  function size(bytes: number): string {
    return bytes >= 1_048_576 ? `${(bytes / 1_048_576).toFixed(1)} MB` : `${Math.round(bytes / 1024)} KB`;
  }
</script>

{#if updater.status === "installing"}
  {t("updater.installing")}
{:else if updater.percent != null}
  {t("updater.downloading", { percent: updater.percent })}
{:else}
  {t("updater.downloadingSize", { size: size(updater.progress?.downloaded ?? 0) })}
{/if}
