<script lang="ts">
  import { remote } from "../stores.svelte";
  import Icon from "./Icon.svelte";

  let keyword = $state("");
  let providerId = $state("");
  let launch = $state(false);
  let busy = $state(false);

  // Search providers: installed channels only (inputs and menus can't be searched).
  const providers = $derived(
    remote.appsFor === remote.selectedSerial ? remote.apps.filter((a) => a.kind !== "tvin" && a.kind !== "menu") : [],
  );

  $effect(() => {
    if (remote.selectedSerial) remote.loadApps();
  });

  // Forget an app that is not installed on the newly selected device.
  $effect(() => {
    if (providerId && !remote.appsLoading && !providers.some((a) => a.id === providerId)) providerId = "";
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!keyword.trim() || busy) return;
    busy = true;
    await remote.search(keyword, providerId || null, providerId !== "" && launch);
    busy = false;
  }
</script>

<section class="rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4">
  <h3 class="mb-1 text-xs font-semibold tracking-wider text-zinc-400 uppercase">Buscar na TV</h3>
  <p class="mb-3 text-xs text-zinc-500">Abre a busca da Roku com o termo já preenchido, em todos os apps ou em um só.</p>
  <form class="flex flex-col gap-2" onsubmit={submit}>
    <div class="flex gap-2">
      <input
        bind:value={keyword}
        placeholder="Filme, série, ator…"
        class="min-w-0 flex-1 rounded-xl border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-600 focus:border-violet-500 focus:outline-none"
        disabled={!remote.selected}
      />
      <button
        type="submit"
        class="flex items-center gap-1.5 rounded-xl bg-violet-600 px-3 text-sm font-medium text-white hover:bg-violet-500 disabled:opacity-40"
        disabled={!remote.selected || !keyword.trim() || busy}
      >
        <Icon name="search" class="size-4" />Buscar
      </button>
    </div>
    <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
      <label class="flex min-w-0 items-center gap-2 text-xs text-zinc-400">
        Abrir em
        <select
          bind:value={providerId}
          class="max-w-48 min-w-0 rounded-lg border border-zinc-700 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-200 focus:border-violet-500 focus:outline-none"
          disabled={!remote.selected}
        >
          <option value="">Todos os apps</option>
          {#each providers as app (app.id)}
            <option value={app.id}>{app.name}</option>
          {/each}
        </select>
      </label>
      {#if providerId}
        <label class="flex cursor-pointer items-center gap-2 text-xs text-zinc-400" title="Pula a tela de resultados e abre o conteúdo no app escolhido">
          <input type="checkbox" bind:checked={launch} class="size-3.5 accent-violet-500" />
          Abrir direto no app
        </label>
      {/if}
    </div>
  </form>
</section>
