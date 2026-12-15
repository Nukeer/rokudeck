<script lang="ts">
  import type { KnownDevice } from "../api";
  import { remote } from "../stores.svelte";
  import Icon from "./Icon.svelte";
  import { formatDateTime } from "../format";
  import { t } from "../i18n/index.svelte";
  import DeviceNameHeading from "./DeviceNameHeading.svelte"; // [devices]

  let { device }: { device: KnownDevice } = $props();

  const waking = $derived(remote.waking.has(device.serial));
  // formatDateTime reads the current language, so this also updates when it changes.
  const lastSeen = $derived(device.lastSeen > 0 ? formatDateTime(device.lastSeen * 1000) : null);
</script>

<section class="rounded-2xl border border-line bg-surface-1/70 p-5">
  <div class="mb-4 flex items-start justify-between gap-3">
    <div class="min-w-0 flex-1">
      <DeviceNameHeading {device} /><!-- [devices] -->
      <p class="truncate text-xs text-fg-subtle">{device.model} · {t("offline.lastIp", { ip: device.lastIp })}</p>
    </div>
    <span class="flex shrink-0 items-center gap-1.5 rounded-full bg-surface-2 px-2.5 py-1 text-xs text-fg-muted">
      <Icon name="power" class="size-3.5 text-fg-subtle" />{t("devices.off")}
    </span>
  </div>

  <div class="flex items-center gap-4">
    <div class="flex h-[72px] w-24 shrink-0 items-center justify-center rounded-lg bg-surface-2 text-fg-faint">
      <Icon name={device.isTv ? "tv" : "box"} class="size-8" />
    </div>
    <div class="min-w-0 flex-1 text-sm text-fg-muted">
      <p>{device.isTv ? t("offline.tvOff") : t("offline.boxOff")}</p>
      {#if lastSeen}<p class="mt-1 text-xs text-fg-subtle">{t("offline.lastSeen", { date: lastSeen })}</p>{/if}
    </div>
  </div>

  <div class="mt-5 flex flex-wrap items-center gap-3">
    <button
      class="inline-flex items-center gap-2 rounded-xl bg-accent-strong px-4 py-2 text-sm font-medium text-on-accent hover:bg-accent disabled:opacity-60"
      disabled={waking}
      onclick={() => remote.wake(device.serial)}
    >
      {#if waking}
        <Icon name="refresh" class="size-4 animate-spin" />{t("common.turningOn")}
      {:else}
        <Icon name="power" class="size-4" />{t("common.powerOn")}
      {/if}
    </button>
    <button
      class="inline-flex items-center gap-2 rounded-xl bg-surface-2 px-4 py-2 text-sm text-fg-soft hover:bg-surface-3 disabled:opacity-50"
      disabled={remote.scanning}
      onclick={() => remote.discover()}
    >
      <Icon name="refresh" class="size-4 {remote.scanning ? 'animate-spin' : ''}" />{t("common.rescan")}
    </button>
  </div>

  <p class="mt-4 rounded-xl bg-surface-2/60 p-3 text-xs text-fg-muted">{@html t("offline.tipHtml")}</p>
</section>
