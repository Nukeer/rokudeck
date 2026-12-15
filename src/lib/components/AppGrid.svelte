<script lang="ts">
  import { remote } from "../stores.svelte";
  import AppIcon from "./AppIcon.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n/index.svelte";

  let { collapsible = true }: { collapsible?: boolean } = $props();
  let open = $state(true);

  // Reload the app list whenever the selected device changes (and the section is open).
  $effect(() => {
    if (open && remote.selectedSerial) remote.loadApps();
  });

  const activeId = $derived(remote.selectedEntry?.status?.activeApp?.id ?? null);
  const ip = $derived(remote.selected?.ip ?? "");
</script>

<section class="flex min-h-0 flex-col rounded-2xl border border-zinc-800 bg-zinc-900/70">
  <button
    class="flex items-center justify-between px-4 py-3 text-left {collapsible ? '' : 'pointer-events-none'}"
    onclick={() => (open = !open)}
    aria-expanded={open}
    tabindex={collapsible ? 0 : -1}
  >
    <h3 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
      {t("apps.title")} {#if remote.apps.length && remote.appsFor === remote.selectedSerial}<span class="text-zinc-600">({remote.apps.length})</span>{/if}
    </h3>
    {#if collapsible}
      <Icon name="chevron" class="size-4 text-zinc-500 transition-transform {open ? 'rotate-180' : ''}" />
    {/if}
  </button>
  {#if open}
    <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4">
      {#if remote.appsLoading}
        <div class="grid grid-cols-[repeat(auto-fill,minmax(96px,1fr))] gap-3">
          {#each Array(8) as _, i (i)}
            <div class="aspect-[4/3] animate-pulse rounded-lg bg-zinc-800"></div>
          {/each}
        </div>
      {:else if remote.appsError}
        <div class="flex items-center justify-between gap-2 rounded-xl bg-red-500/10 p-3 text-sm text-red-300">
          <span>{remote.appsError}</span>
          <button class="rounded-lg bg-zinc-800 px-2 py-1 text-xs text-zinc-200 hover:bg-zinc-700" onclick={() => remote.loadApps(true)}
            >{t("common.retry")}</button
          >
        </div>
      {:else if remote.apps.length === 0}
        <p class="text-sm text-zinc-500">{t("apps.none")}</p>
      {:else}
        <div class="grid grid-cols-[repeat(auto-fill,minmax(96px,1fr))] gap-3">
          {#each remote.apps as app (app.id)}
            <button
              class="group flex flex-col items-center gap-1.5 rounded-xl p-1.5 text-center transition-colors hover:bg-zinc-800 {app.id ===
              activeId
                ? 'bg-violet-500/10 ring-1 ring-violet-500/50'
                : ''}"
              title={t("apps.open", { name: app.name })}
              data-app-id={app.id}
              onclick={() => remote.launch(app)}
            >
              <AppIcon {ip} appId={app.id} name={app.name} class="aspect-[4/3] w-full" />
              <span class="w-full truncate text-[11px] text-zinc-400 group-hover:text-zinc-200">{app.name}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</section>
