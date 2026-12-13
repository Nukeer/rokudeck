<script lang="ts">
  import { remote } from "../stores.svelte";
  import Icon from "./Icon.svelte";
  import { locale, t } from "../i18n/index.svelte";

  let filter = $state("");
  let showHidden = $state(false);

  $effect(() => {
    if (remote.selectedSerial) remote.loadChannels();
  });

  // Keep the active channel fresh even when the status poll hasn't asked for it yet.
  $effect(() => {
    if (remote.onLiveTv) void remote.pollActiveChannel();
  });

  const ready = $derived(remote.channelsFor === remote.selectedSerial);
  const hiddenCount = $derived(ready ? remote.channels.filter((c) => c.hidden).length : 0);
  const activeNumber = $derived(remote.liveChannel?.number ?? null);
  const visible = $derived.by(() => {
    if (!ready) return [];
    const loc = locale();
    const q = filter.trim().toLocaleLowerCase(loc);
    return remote.channels.filter(
      (c) =>
        (showHidden || !c.hidden) &&
        (!q || c.number.includes(q) || c.name.toLocaleLowerCase(loc).includes(q)),
    );
  });
</script>

<section class="flex min-h-[220px] flex-1 flex-col rounded-2xl border border-zinc-800 bg-zinc-900/70">
  <div class="flex flex-wrap items-center gap-x-3 gap-y-2 px-4 pt-3 pb-3">
    <h3 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
      {t("channels.title")} {#if ready && remote.channels.length}<span class="text-zinc-600">({visible.length})</span>{/if}
    </h3>
    <div class="ml-auto flex items-center gap-3">
      {#if hiddenCount > 0}
        <label class="flex cursor-pointer items-center gap-1.5 text-xs text-zinc-400">
          <input type="checkbox" bind:checked={showHidden} class="size-3.5 accent-violet-500" />
          {t("channels.showHidden", { count: hiddenCount })}
        </label>
      {/if}
      <button
        class="flex size-7 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100 disabled:opacity-50"
        title={t("channels.refresh")}
        aria-label={t("channels.refreshLabel")}
        disabled={remote.channelsLoading}
        onclick={() => remote.loadChannels(true)}
      >
        <Icon name="refresh" class="size-4 {remote.channelsLoading ? 'animate-spin' : ''}" />
      </button>
    </div>
    <input
      bind:value={filter}
      placeholder={t("channels.filter")}
      class="w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3 py-1.5 text-sm text-zinc-100 placeholder:text-zinc-600 focus:border-violet-500 focus:outline-none"
    />
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
    {#if remote.channelsLoading && !remote.channels.length}
      {#each Array(6) as _, i (i)}
        <div class="mx-2 mb-1.5 h-10 animate-pulse rounded-lg bg-zinc-800"></div>
      {/each}
    {:else if remote.channelsError}
      <div class="mx-2 flex items-center justify-between gap-2 rounded-xl bg-red-500/10 p-3 text-sm text-red-300">
        <span>{remote.channelsError}</span>
        <button class="rounded-lg bg-zinc-800 px-2 py-1 text-xs text-zinc-200 hover:bg-zinc-700" onclick={() => remote.loadChannels(true)}
          >{t("common.retry")}</button
        >
      </div>
    {:else if ready && remote.channels.length === 0}
      <p class="px-2 text-sm text-zinc-500">{t("channels.none")}</p>
    {:else if visible.length === 0}
      <p class="px-2 text-sm text-zinc-500">{t("channels.noMatch")}</p>
    {:else}
      <ul class="space-y-0.5">
        {#each visible as ch (ch.number)}
          {@const active = ch.number === activeNumber}
          <li>
            <button
              class="flex w-full items-center gap-3 rounded-lg px-2 py-2 text-left transition-colors {active
                ? 'bg-violet-500/10 ring-1 ring-violet-500/50'
                : 'hover:bg-zinc-800'} {ch.hidden ? 'opacity-60' : ''}"
              title={t("channels.tune", { number: ch.number, name: ch.name })}
              aria-current={active ? "true" : undefined}
              onclick={() => remote.tuneChannel(ch)}
            >
              <span
                class="w-12 shrink-0 rounded-md py-0.5 text-center font-mono text-xs tabular-nums {active
                  ? 'bg-violet-600 text-white'
                  : 'bg-zinc-800 text-zinc-300'}">{ch.number}</span
              >
              <span class="min-w-0 flex-1 truncate text-sm text-zinc-100">{ch.name || t("channels.unnamed")}</span>
              {#if ch.hidden}<span class="text-[10px] text-zinc-500">{t("channels.hidden")}</span>{/if}
              {#if active}
                <span class="flex items-center gap-1 text-[11px] font-medium text-violet-300">
                  <span class="size-1.5 animate-pulse rounded-full bg-violet-400"></span>{t("channels.onAir")}
                </span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</section>
