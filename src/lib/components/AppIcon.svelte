<script lang="ts">
  import { icons, requestIcon } from "../stores.svelte";

  let {
    ip,
    appId,
    name,
    class: klass = "h-10 w-14",
  }: { ip: string; appId: string | null | undefined; name: string; class?: string } = $props();

  $effect(() => {
    if (appId) requestIcon(ip, appId);
  });

  const src = $derived(appId ? icons.get(appId) : undefined);
</script>

{#if src}
  <img {src} alt={name} class="{klass} shrink-0 rounded-md bg-surface-2 object-cover" draggable="false" />
{:else}
  <div
    class="{klass} flex shrink-0 items-center justify-center rounded-md bg-surface-2 text-sm font-semibold text-fg-muted"
    aria-label={name}
  >
    {#if !appId}
      <svg viewBox="0 0 24 24" class="size-1/2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 11 12 4l9 7 M5 10v10h5v-6h4v6h5V10" /></svg>
    {:else}
      {name.charAt(0).toUpperCase()}
    {/if}
  </div>
{/if}
