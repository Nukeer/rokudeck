<script lang="ts">
  import { remote } from "../stores.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n/index.svelte";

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

<section class="rounded-2xl border border-line bg-surface-1/70 p-4">
  <h3 class="mb-1 text-xs font-semibold tracking-wider text-fg-muted uppercase">{t("search.title")}</h3>
  <p class="mb-3 text-xs text-fg-subtle">{t("search.description")}</p>
  <form class="flex flex-col gap-2" onsubmit={submit}>
    <div class="flex gap-2">
      <input
        bind:value={keyword}
        placeholder={t("search.placeholder")}
        class="min-w-0 flex-1 rounded-xl border border-line-strong bg-surface-0 px-3 py-2 text-sm text-fg placeholder:text-fg-faint focus:border-accent focus:outline-none"
        disabled={!remote.selected}
      />
      <button
        type="submit"
        class="flex items-center gap-1.5 rounded-xl bg-accent-strong px-3 text-sm font-medium text-on-accent hover:bg-accent disabled:opacity-40"
        disabled={!remote.selected || !keyword.trim() || busy}
      >
        <Icon name="search" class="size-4" />{t("search.submit")}
      </button>
    </div>
    <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
      <label class="flex min-w-0 items-center gap-2 text-xs text-fg-muted">
        {t("search.openIn")}
        <select
          bind:value={providerId}
          class="max-w-48 min-w-0 rounded-lg border border-line-strong bg-surface-0 px-2 py-1.5 text-xs text-fg-soft focus:border-accent focus:outline-none"
          disabled={!remote.selected}
        >
          <option value="">{t("search.allApps")}</option>
          {#each providers as app (app.id)}
            <option value={app.id}>{app.name}</option>
          {/each}
        </select>
      </label>
      {#if providerId}
        <label class="flex cursor-pointer items-center gap-2 text-xs text-fg-muted" title={t("search.launchHint")}>
          <input type="checkbox" bind:checked={launch} class="size-3.5 accent-accent" />
          {t("search.launch")}
        </label>
      {/if}
    </div>
  </form>
</section>
