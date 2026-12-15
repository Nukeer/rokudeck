<script lang="ts">
  // [devices] Device name heading (NowPlaying / OfflinePanel) with an inline "Renomear" pencil.
  import { tick } from "svelte";
  import { displayName } from "../devices.svelte";
  import { t } from "../i18n/index.svelte";
  import DeviceAliasEditor from "./DeviceAliasEditor.svelte";
  import Icon from "./Icon.svelte";

  let { device }: { device: { serial: string; name: string } } = $props();

  let editing = $state(false);
  let pencil: HTMLButtonElement | undefined = $state();
  const name = $derived(displayName(device));

  // Leave edit mode when the selected device changes.
  $effect(() => {
    void device.serial;
    editing = false;
  });

  function close() {
    editing = false;
    void tick().then(() => pencil?.focus());
  }
</script>

{#if editing}
  <DeviceAliasEditor serial={device.serial} original={device.name} onclose={close} size="lg" />
{:else}
  <div class="group flex min-w-0 items-center gap-1">
    <h2 class="truncate text-lg font-semibold text-zinc-50" title={name !== device.name ? t("deviceNames.originalName", { name: device.name }) : undefined}>
      {name}
    </h2>
    <button
      bind:this={pencil}
      class="flex size-7 shrink-0 items-center justify-center rounded-lg text-zinc-500 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-zinc-800 hover:text-zinc-100 focus-visible:opacity-100"
      title={t("deviceNames.rename")}
      aria-label={t("deviceNames.rename")}
      onclick={() => (editing = true)}
    >
      <Icon name="pencil" class="size-3.5" />
    </button>
  </div>
{/if}
