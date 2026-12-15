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

<section class="flex min-h-0 flex-col rounded-2xl border border-line bg-surface-1/70">
  {#snippet title()}
    <h3 class="text-xs font-semibold tracking-wider text-fg-muted uppercase">
      {t("apps.title")} {#if remote.apps.length && remote.appsFor === remote.selectedSerial}<span class="text-fg-subtle">({remote.apps.length})</span>{/if}
    </h3>
  {/snippet}
  <!-- [a11y] Only a real (focusable) toggle when the section can collapse. -->
  {#if collapsible}
    <button class="flex items-center justify-between px-4 py-3 text-left" onclick={() => (open = !open)} aria-expanded={open}>
      {@render title()}
      <Icon name="chevron" class="size-4 text-fg-subtle transition-transform {open ? 'rotate-180' : ''}" />
    </button>
  {:else}
    <div class="flex items-center justify-between px-4 py-3">{@render title()}</div>
  {/if}
  {#if open}
    <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4">
      {#if remote.appsLoading}
        <div class="grid grid-cols-[repeat(auto-fill,minmax(96px,1fr))] gap-3">
          {#each Array(8) as _, i (i)}
            <div class="aspect-[4/3] animate-pulse rounded-lg bg-surface-2"></div>
          {/each}
        </div>
      {:else if remote.appsError}
        <div class="flex items-center justify-between gap-2 rounded-xl bg-danger/10 p-3 text-sm text-danger-fg">
          <span>{remote.appsError}</span>
          <button class="rounded-lg bg-surface-2 px-2 py-1 text-xs text-fg-soft hover:bg-surface-3" onclick={() => remote.loadApps(true)}
            >{t("common.retry")}</button
          >
        </div>
      {:else if remote.apps.length === 0}
        <p class="text-sm text-fg-subtle">{t("apps.none")}</p>
      {:else}
        <div class="grid grid-cols-[repeat(auto-fill,minmax(96px,1fr))] gap-3">
          {#each remote.apps as app (app.id)}
            <button
              class="group flex flex-col items-center gap-1.5 rounded-xl p-1.5 text-center transition-colors hover:bg-surface-2 {app.id ===
              activeId
                ? 'bg-accent/10 ring-1 ring-accent/50'
                : ''}"
              title={t("apps.open", { name: app.name })}
              data-app-id={app.id}
              aria-current={app.id === activeId ? "true" : undefined}
              onclick={() => remote.launch(app)}
            >
              <AppIcon {ip} appId={app.id} name={app.name} class="aspect-[4/3] w-full" decorative />
              <span class="w-full truncate text-[11px] text-fg-muted group-hover:text-fg-soft">{app.name}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</section>
