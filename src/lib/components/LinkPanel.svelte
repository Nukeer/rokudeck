<script lang="ts">
  import type { MediaType } from "../api";
  import { MEDIA_TYPES, YOUTUBE_APP_ID, parseYouTubeId } from "../links";
  import { favorites, remote, type Favorite } from "../stores.svelte";
  import AppIcon from "./AppIcon.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n/index.svelte";

  const ip = $derived(remote.selected?.ip ?? "");
  const apps = $derived(
    remote.appsFor === remote.selectedSerial ? remote.apps.filter((a) => a.kind !== "tvin" && a.kind !== "menu") : [],
  );

  $effect(() => {
    if (remote.selectedSerial) remote.loadApps();
  });

  function appName(appId: string): string {
    if (appId === YOUTUBE_APP_ID && !apps.some((a) => a.id === appId)) return "YouTube";
    return apps.find((a) => a.id === appId)?.name ?? t("favorites.appFallback", { id: appId });
  }

  function mediaLabel(type: MediaType | null): string {
    return type && MEDIA_TYPES.includes(type) ? t(`mediaType.${type}`) : "";
  }

  // --- YouTube link --------------------------------------------------------
  let link = $state("");
  let linkError = $state<string | null>(null);
  const videoId = $derived(parseYouTubeId(link));

  function parseOrComplain(): string | null {
    if (!link.trim()) return null;
    if (!videoId) {
      linkError = t("links.invalid");
      return null;
    }
    linkError = null;
    return videoId;
  }

  async function openLink(e: SubmitEvent) {
    e.preventDefault();
    const id = parseOrComplain();
    if (id) await remote.launchContent(YOUTUBE_APP_ID, id, "live", t("links.youtubeVideo"));
  }

  function saveLink() {
    const id = parseOrComplain();
    if (!id) return;
    form = { name: `YouTube ${id}`, appId: YOUTUBE_APP_ID, contentId: id, mediaType: "live" };
    formOpen = true;
  }

  // --- Favorites -----------------------------------------------------------
  type Draft = { name: string; appId: string; contentId: string; mediaType: MediaType | "" };
  const emptyDraft = (): Draft => ({ name: "", appId: "", contentId: "", mediaType: "" });
  let formOpen = $state(false);
  let form = $state<Draft>(emptyDraft());
  const formValid = $derived(form.name.trim() !== "" && form.appId !== "" && form.contentId.trim() !== "");

  function saveFavorite(e: SubmitEvent) {
    e.preventDefault();
    if (!formValid) return;
    favorites.add({
      name: form.name.trim(),
      appId: form.appId,
      contentId: form.contentId.trim(),
      mediaType: form.mediaType || null,
    });
    form = emptyDraft();
    formOpen = false;
  }

  function launchFavorite(f: Favorite) {
    void remote.launchContent(f.appId, f.contentId, f.mediaType, f.name);
  }

  const inputClass =
    "min-w-0 rounded-xl border border-line-strong bg-surface-0 px-3 py-2 text-sm text-fg placeholder:text-fg-faint focus:border-accent focus:outline-none";
</script>

<section class="rounded-2xl border border-line bg-surface-1/70 p-4">
  <h3 class="mb-1 text-xs font-semibold tracking-wider text-fg-muted uppercase">{t("links.title")}</h3>
  <p class="mb-3 text-xs text-fg-subtle">{t("links.description")}</p>
  <form class="flex gap-2" onsubmit={openLink}>
    <input
      bind:value={link}
      oninput={() => (linkError = null)}
      placeholder={t("links.placeholder")}
      class="{inputClass} flex-1"
      aria-invalid={linkError != null}
      disabled={!remote.selected}
    />
    <button
      type="submit"
      class="flex items-center gap-1.5 rounded-xl bg-accent-strong px-3 text-sm font-medium text-on-accent hover:bg-accent disabled:opacity-40"
      disabled={!remote.selected || !link.trim()}
    >
      <Icon name="play" class="size-4" />{t("links.open")}
    </button>
    <button
      type="button"
      class="flex items-center rounded-xl bg-surface-2 px-3 text-fg-secondary hover:bg-surface-3 disabled:opacity-40"
      title={t("links.saveFavorite")}
      aria-label={t("links.saveFavorite")}
      disabled={!link.trim()}
      onclick={saveLink}
    >
      <Icon name="heart" class="size-4" />
    </button>
  </form>
  {#if linkError}
    <p class="mt-2 text-xs text-danger-fg">{linkError}</p>
  {:else if videoId}
    <p class="mt-2 text-xs text-fg-subtle">{t("links.video")} <code class="text-fg-secondary">{videoId}</code></p>
  {/if}
</section>

<section class="rounded-2xl border border-line bg-surface-1/70 p-4">
  <div class="mb-3 flex items-center justify-between">
    <h3 class="text-xs font-semibold tracking-wider text-fg-muted uppercase">
      {t("favorites.title")} {#if favorites.items.length}<span class="text-fg-faint">({favorites.items.length})</span>{/if}
    </h3>
    <button
      class="flex items-center gap-1 rounded-lg px-2 py-1 text-xs text-fg-muted hover:bg-surface-2 hover:text-fg"
      aria-expanded={formOpen}
      onclick={() => {
        if (formOpen) form = emptyDraft();
        formOpen = !formOpen;
      }}
    >
      <Icon name={formOpen ? "x" : "plus"} class="size-3.5" />{formOpen ? t("favorites.cancel") : t("favorites.add")}
    </button>
  </div>

  {#if formOpen}
    <form class="mb-3 grid grid-cols-2 gap-2 rounded-xl bg-surface-0/60 p-3" onsubmit={saveFavorite}>
      <input bind:value={form.name} placeholder={t("favorites.name")} class="{inputClass} col-span-2" />
      <select bind:value={form.appId} class="{inputClass}" aria-label={t("favorites.app")}>
        <option value="" disabled>{t("favorites.chooseApp")}</option>
        {#if form.appId && !apps.some((a) => a.id === form.appId)}
          <option value={form.appId}>{appName(form.appId)}</option>
        {/if}
        {#each apps as app (app.id)}
          <option value={app.id}>{app.name}</option>
        {/each}
      </select>
      <select bind:value={form.mediaType} class="{inputClass}" aria-label={t("favorites.mediaType")}>
        <option value="">{t("favorites.mediaTypeOptional")}</option>
        {#each MEDIA_TYPES as m (m)}
          <option value={m}>{t(`mediaType.${m}`)}</option>
        {/each}
      </select>
      <input bind:value={form.contentId} placeholder={t("favorites.contentId")} class="{inputClass} col-span-2" />
      <button
        type="submit"
        class="col-span-2 rounded-xl bg-accent-strong py-2 text-sm font-medium text-on-accent hover:bg-accent disabled:opacity-40"
        disabled={!formValid}>{t("favorites.save")}</button
      >
    </form>
  {/if}

  {#if favorites.items.length === 0}
    {#if !formOpen}
      <p class="text-sm text-fg-subtle">{t("favorites.empty")}</p>
    {/if}
  {:else}
    <ul class="space-y-1.5">
      {#each favorites.items as f (f.id)}
        <li class="group flex items-center gap-2 rounded-xl p-1.5 hover:bg-surface-2/70">
          <button
            class="flex min-w-0 flex-1 items-center gap-3 text-left disabled:opacity-50"
            title={t("favorites.open", { name: f.name })}
            disabled={!remote.selected}
            onclick={() => launchFavorite(f)}
          >
            <AppIcon {ip} appId={f.appId} name={appName(f.appId)} class="h-8 w-11" />
            <span class="min-w-0 flex-1">
              <span class="block truncate text-sm text-fg">{f.name}</span>
              <span class="block truncate text-[11px] text-fg-subtle">
                {appName(f.appId)}{#if f.mediaType} · {mediaLabel(f.mediaType)}{/if} · {f.contentId}
              </span>
            </span>
          </button>
          <button
            class="flex size-8 shrink-0 items-center justify-center rounded-lg text-fg-subtle opacity-0 group-hover:opacity-100 focus:opacity-100 hover:bg-danger/15 hover:text-danger-fg"
            title={t("favorites.remove")}
            aria-label={t("favorites.removeNamed", { name: f.name })}
            onclick={() => favorites.remove(f.id)}
          >
            <Icon name="trash" class="size-4" />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>
