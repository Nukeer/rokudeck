<script lang="ts">
  import { onMount } from "svelte";
  import type { RokuKey } from "./lib/api";
  import { HOLD_KEYS, remote } from "./lib/stores.svelte";
  import DeviceList from "./lib/components/DeviceList.svelte";
  import NowPlaying from "./lib/components/NowPlaying.svelte";
  import Remote from "./lib/components/Remote.svelte";
  import AppGrid from "./lib/components/AppGrid.svelte";
  import TextInput from "./lib/components/TextInput.svelte";
  import Toast from "./lib/components/Toast.svelte";
  import BackgroundAlerts from "./lib/components/BackgroundAlerts.svelte"; // [sleepTimer] [parental]
  import ShortcutsHelp from "./lib/components/ShortcutsHelp.svelte";
  import Icon from "./lib/components/Icon.svelte";
  import SearchPanel from "./lib/components/SearchPanel.svelte";
  import LinkPanel from "./lib/components/LinkPanel.svelte";
  import ChannelList from "./lib/components/ChannelList.svelte";
  import OfflinePanel from "./lib/components/OfflinePanel.svelte";
  import SettingsView from "./lib/components/settings/SettingsView.svelte";
  import UpdateBanner from "./lib/components/UpdateBanner.svelte";
  import MacroPanel from "./lib/components/MacroPanel.svelte"; // [macros]
  import MacroRecordBar from "./lib/components/MacroRecordBar.svelte"; // [macros]
  import { macrosSettings } from "./lib/macros.svelte"; // [macros]
  import UsagePanel from "./lib/components/UsagePanel.svelte"; // [history]
  import { historySettings } from "./lib/history.svelte"; // [history]
  import OnboardingWizard from "./lib/components/OnboardingWizard.svelte"; // [onboarding]
  import { onboarding } from "./lib/onboarding.svelte"; // [onboarding]
  import { t } from "./lib/i18n/index.svelte";
  import { settings } from "./lib/settings.svelte";
  import { trackShortcutTarget } from "./lib/shortcuts.svelte";
  import { focusedByKeyboard, shouldForwardKey, trackFocusModality } from "./lib/keys"; // [a11y]

  type Tab = "now" | "apps" | "search" | "channels" | "macros" | "usage";
  let tab = $state<Tab>("now");
  const tabs = $derived(
    [
      { id: "now", label: t("app.tabNow"), icon: "play" },
      { id: "apps", label: t("app.tabApps"), icon: "grid" },
      { id: "search", label: t("app.tabSearch"), icon: "search" },
      ...(remote.selected?.isTv ? [{ id: "channels", label: t("app.tabChannels"), icon: "antenna" }] : []),
      ...(macrosSettings().enabled ? [{ id: "macros", label: t("macros.tab"), icon: "bolt" }] : []), // [macros]
      ...(historySettings().enabled ? [{ id: "usage", label: t("history.tab"), icon: "chart" }] : []), // [history]
    ] as { id: Tab; label: string; icon: string }[],
  );
  // The "Channels" tab only exists for TVs.
  const activeTab = $derived(tabs.some((t) => t.id === tab) ? tab : "now");

  onMount(() => {
    void remote.discover();
    const stopModality = trackFocusModality(); // [a11y] mouse vs keyboard focus, for keys.ts
    const stopSettings = settings.init();
    return () => {
      stopModality();
      stopSettings();
    };
  });

  $effect(() => remote.startPolling());
  // Global shortcuts act on the TV selected here.
  trackShortcutTarget();

  const shortcutMap: Record<string, RokuKey> = {
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
    Enter: "Select",
    Backspace: "Back",
    Escape: "Back",
    h: "Home",
    " ": "Play",
    ",": "Rev",
    ".": "Fwd",
    "+": "VolumeUp",
    "=": "VolumeUp",
    "-": "VolumeDown",
    m: "VolumeMute",
    r: "InstantReplay",
    i: "Info",
  };

  const arrows: Record<string, RokuKey> = { ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right" };

  // [a11y] Main tabs: WAI-ARIA tablist with roving tabindex (one tab stop; ←/→/Home/End move and select).
  let tablistEl: HTMLElement | undefined = $state();
  // Only for keyboard focus: after a mouse click on a tab, arrows keep driving the TV (see keys.ts).
  function onTabKeydown(e: KeyboardEvent) {
    if (e.ctrlKey || e.metaKey || e.altKey || !focusedByKeyboard()) return;
    const ids = tabs.map((x) => x.id);
    let i = ids.indexOf(activeTab);
    if (e.key === "ArrowRight") i = (i + 1) % ids.length;
    else if (e.key === "ArrowLeft") i = (i - 1 + ids.length) % ids.length;
    else if (e.key === "Home") i = 0;
    else if (e.key === "End") i = ids.length - 1;
    else return;
    e.preventDefault();
    tab = ids[i];
    tablistEl?.querySelector<HTMLElement>(`#tab-${ids[i]}`)?.focus();
  }

  /** Keyboard holds, keyed by e.code so the release matches even if Shift changed e.key ("+" vs "="). */
  const keyboardHolds = new Map<string, RokuKey>();

  function onKeyup(e: KeyboardEvent) {
    const key = keyboardHolds.get(e.code);
    if (!key) return;
    keyboardHolds.delete(e.code);
    remote.holdEnd(key);
  }

  function releaseAll() {
    keyboardHolds.clear();
    remote.releaseAll();
  }

  function onKeydown(e: KeyboardEvent) {
    // [onboarding] The setup guide handles its own keys (Esc = skip); nothing reaches the TV.
    if (onboarding.open) return;
    // While the Settings panel is open, keys belong to it (Esc closes it) and never reach the TV.
    if (settings.panelOpen) {
      if (e.key === "Escape") {
        e.preventDefault();
        settings.panelOpen = false;
      }
      return;
    }
    if (!remote.selected) return;
    // [a11y] Text fields, dialogs/popovers and keyboard-focused controls keep their keys (see keys.ts).
    if (!shouldForwardKey(e, focusedByKeyboard())) return;

    // Press-and-hold keys (outside typing mode): key_down now, key_up on keyup; OS auto-repeat ignored.
    const holdKey = !remote.typingMode ? shortcutMap[e.key.length === 1 ? e.key.toLowerCase() : e.key] : undefined;
    if (holdKey && HOLD_KEYS.has(holdKey)) {
      e.preventDefault();
      if (e.repeat || keyboardHolds.has(e.code)) return;
      keyboardHolds.set(e.code, holdKey);
      remote.holdStart(holdKey);
      return;
    }
    if (e.repeat && e.key.length === 1) return;

    let handled = true;
    if (remote.typingMode) {
      if (e.key === "Escape") remote.typingMode = false;
      else if (e.key === "Backspace") void remote.press("Backspace");
      else if (e.key === "Enter") void remote.press("Enter");
      else if (arrows[e.key]) void remote.press(arrows[e.key]);
      else if (e.key.length === 1) void remote.sendText(e.key);
      else handled = false;
    } else {
      const key = shortcutMap[e.key.length === 1 ? e.key.toLowerCase() : e.key];
      if (key) void remote.press(key);
      else handled = false;
    }

    if (handled) {
      e.preventDefault();
      // Keep Enter/Space from also "clicking" a focused button.
      if (document.activeElement instanceof HTMLButtonElement) document.activeElement.blur();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} onkeyup={onKeyup} onblur={releaseAll} />
<svelte:document onvisibilitychange={() => document.hidden && releaseAll()} />

<div class="grid h-screen min-h-[600px] min-w-[900px] grid-cols-[230px_minmax(0,1fr)_300px] max-[1000px]:grid-cols-[200px_minmax(0,1fr)_272px] overflow-hidden bg-surface-0 text-fg">
  <DeviceList />

  {#if remote.devices.length === 0 && remote.offline.length === 0}
    <main class="col-span-2 flex items-center justify-center p-8">
      {#if remote.scanning || !remote.hasScanned}
        <div class="flex flex-col items-center gap-4 text-center">
          <div class="relative flex size-20 items-center justify-center">
            <span class="absolute inset-0 animate-ping rounded-full bg-accent/20"></span>
            <span class="relative flex size-14 items-center justify-center rounded-full bg-accent-strong/20 text-accent-fg">
              <Icon name="wifi" class="size-7" />
            </span>
          </div>
          <div>
            <h2 class="text-lg font-semibold">{t("app.scanningTitle")}</h2>
            <p class="mt-1 text-sm text-fg-subtle">{t("app.scanningSubtitle")}</p>
          </div>
        </div>
      {:else}
        <div class="max-w-md rounded-2xl border border-line bg-surface-1/70 p-6 text-center">
          <div class="mx-auto mb-4 flex size-12 items-center justify-center rounded-full bg-surface-2 text-fg-muted">
            <Icon name="tv" class="size-6" />
          </div>
          <h2 class="text-lg font-semibold">{t("app.notFound")}</h2>
          {#if remote.scanError}
            <p class="mt-2 text-sm text-danger-fg">{remote.scanError}</p>
          {/if}
          <ul class="mt-4 space-y-2 text-left text-sm text-fg-muted">
            <li>• {@html t("app.tipNetworkHtml")}</li>
            <li>• {@html t("app.tipPowerHtml")}</li>
            <li>• {@html t("app.tipControlHtml")}</li>
          </ul>
          <button
            class="mt-5 inline-flex items-center gap-2 rounded-xl bg-accent-strong px-4 py-2 text-sm font-medium text-on-accent hover:bg-accent"
            onclick={() => remote.discover()}
          >
            <Icon name="refresh" class="size-4" />{t("common.rescan")}
          </button>
        </div>
      {/if}
    </main>
  {:else if remote.selectedOffline}
    <main class="flex min-h-0 flex-col overflow-y-auto p-4">
      <OfflinePanel device={remote.selectedOffline} />
    </main>
    <div class="min-h-0 overflow-y-auto border-l border-line p-4">
      <Remote />
    </div>
  {:else}
    <main class="flex min-h-0 flex-col">
      <div class="flex items-center gap-2 border-b border-line px-4 pt-3">
        <div
          bind:this={tablistEl}
          class="flex min-w-0 flex-1 gap-1 overflow-x-auto overflow-y-hidden [scrollbar-width:none]"
          role="tablist"
          aria-label={t("app.sections")}
          tabindex="-1"
          onkeydown={onTabKeydown}
        >
          {#each tabs as t (t.id)}
            <button
              role="tab"
              id="tab-{t.id}"
              aria-selected={activeTab === t.id}
              data-tab={t.id}
              aria-controls="main-tabpanel"
              tabindex={activeTab === t.id ? 0 : -1}
              class="flex focus-visible:-outline-offset-2 shrink-0 items-center gap-1.5 border-b-2 px-3 pt-1 pb-2.5 text-sm max-[1000px]:px-2 {tabs.length > 4 ? 'max-[1200px]:px-2' : ''} transition-colors {activeTab === t.id
                ? 'border-accent text-fg-strong'
                : 'border-transparent text-fg-muted hover:text-fg-soft'}"
              title={tabs.length > 5 ? t.label : undefined}
              onclick={() => (tab = t.id)}
            >
              <!-- [macros] with 5 tabs, icons hide earlier so every tab fits -->
              <!-- [history] with 6 tabs, under 1000px only the active tab shows its label (the others keep it for screen readers + tooltip) -->
              {#if tabs.length > 5}
                <Icon name={t.icon} class="size-4 min-[1000px]:max-[1200px]:hidden" /><span class={activeTab === t.id ? "" : "max-[1000px]:sr-only"}>{t.label}</span>
              {:else}
                <Icon name={t.icon} class="size-4 max-[1000px]:hidden {tabs.length > 4 ? 'max-[1200px]:hidden' : ''}" />{t.label}
              {/if}
            </button>
          {/each}
        </div>
        <div class="-mt-2 shrink-0"><ShortcutsHelp /></div>
      </div>
      <div
        class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4"
        role="tabpanel"
        id="main-tabpanel"
        aria-labelledby="tab-{activeTab}"
      >
        {#if activeTab === "now"}
          <NowPlaying />
          <TextInput />
        {:else if activeTab === "apps"}
          <div class="flex min-h-[220px] flex-1 flex-col">
            <AppGrid collapsible={false} />
          </div>
        {:else if activeTab === "search"}
          <SearchPanel />
          <LinkPanel />
        {:else if activeTab === "macros"}
          <MacroPanel /><!-- [macros] -->
        {:else if activeTab === "usage"}
          <UsagePanel /><!-- [history] -->
        {:else}
          <ChannelList />
        {/if}
      </div>
    </main>
    <div class="min-h-0 overflow-y-auto border-l border-line p-4">
      <Remote />
    </div>
  {/if}
</div>

<Toast />
<BackgroundAlerts /><!-- [sleepTimer] [parental] -->
<UpdateBanner />
<OnboardingWizard /><!-- [onboarding] -->
<MacroRecordBar onStop={() => (tab = "macros")} /><!-- [macros] -->

{#if settings.panelOpen}
  <SettingsView />
{/if}
