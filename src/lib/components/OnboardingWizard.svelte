<script lang="ts">
  // [onboarding] First-run setup guide (issue #7): modal with 5 steps. State in onboarding.svelte.ts.
  // Keys typed here never reach the TV (App.svelte ignores them while the guide is open).
  import { tick, untrack } from "svelte";
  import { t, tn } from "../i18n/index.svelte";
  import { LAST_STEP, ONBOARDING_STEPS, onboarding } from "../onboarding.svelte";
  import { settings } from "../settings.svelte";
  import { remote } from "../stores.svelte";
  import Icon from "./Icon.svelte";
  import { displayName } from "../devices.svelte"; // [devices]
  import LanguageSection from "./settings/LanguageSection.svelte";

  let dialog = $state<HTMLElement | null>(null);
  let confirmingSkip = $state(false);

  const steps = $derived([
    { icon: "globe", title: t("onboarding.welcomeTitle") },
    { icon: "wifi", title: t("onboarding.networkTitle") },
    { icon: "tv", title: t("onboarding.tvTitle") },
    { icon: "search", title: t("onboarding.findTitle") },
    { icon: "play", title: t("onboarding.doneTitle") },
  ]);
  const current = $derived(steps[onboarding.step]);

  // Opens on first launch once the settings are known.
  $effect(() => {
    if (settings.loaded) untrack(() => void onboarding.showOnFirstLaunch());
  });

  // Step "Find TVs": reuse the main discovery (no parallel scan); refresh statuses for the `limited` check.
  $effect(() => {
    if (!onboarding.open || onboarding.step !== 3) return;
    untrack(() => {
      if (remote.scanning) return;
      if (!remote.hasScanned || remote.devices.length === 0) void remote.discover();
      else for (const d of remote.devices) void remote.poll(d);
    });
  });

  // Move focus into the dialog whenever it opens or the step changes.
  $effect(() => {
    if (!onboarding.open) return;
    void onboarding.step;
    void confirmingSkip;
    void tick().then(() => dialog?.querySelector<HTMLElement>("[data-autofocus]")?.focus());
  });

  function go(step: number) {
    onboarding.step = Math.min(Math.max(step, 0), LAST_STEP);
  }

  function finish() {
    confirmingSkip = false;
    void onboarding.finish();
  }

  function focusables(): HTMLElement[] {
    if (!dialog) return [];
    return [...dialog.querySelectorAll<HTMLElement>("button, select, input, [href], [tabindex]:not([tabindex='-1'])")].filter(
      (el) => !el.hasAttribute("disabled") && !el.closest("[inert]") && el.offsetParent !== null,
    );
  }

  function onkeydown(e: KeyboardEvent) {
    if (!onboarding.open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      confirmingSkip = !confirmingSkip;
    } else if (e.key === "Tab") {
      // Keep the focus inside the dialog.
      const els = focusables();
      if (els.length === 0) return;
      const first = els[0];
      const last = els[els.length - 1];
      const active = document.activeElement;
      if (e.shiftKey && (active === first || !dialog?.contains(active))) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && (active === last || !dialog?.contains(active))) {
        e.preventDefault();
        first.focus();
      }
    }
  }

  const btn = "inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-sm font-medium";
  const primary = `${btn} bg-accent-strong text-on-accent hover:bg-accent`;
  const secondary = `${btn} text-fg-secondary hover:bg-surface-2 hover:text-fg`;
</script>

<svelte:window {onkeydown} />

{#if onboarding.open}
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-6 backdrop-blur-sm">
    <div
      bind:this={dialog}
      role="dialog"
      data-testid="onboarding"
      aria-modal="true"
      aria-labelledby="onboarding-title"
      class="relative flex max-h-full w-full max-w-xl flex-col overflow-hidden rounded-2xl border border-line bg-surface-0 shadow-2xl"
    >
      <header class="flex items-center gap-3 border-b border-line px-5 py-3.5">
        <span class="flex size-9 shrink-0 items-center justify-center rounded-xl bg-accent-strong/20 text-accent-fg">
          <Icon name={current.icon} class="size-5" />
        </span>
        <div class="min-w-0 flex-1">
          <p class="text-[11px] font-medium tracking-wider text-fg-subtle uppercase">
            {t("onboarding.title")} · {t("onboarding.stepOf", { current: onboarding.step + 1, total: ONBOARDING_STEPS })}
          </p>
          <h2 id="onboarding-title" class="truncate text-base font-semibold text-fg-strong">{current.title}</h2>
        </div>
        {#if onboarding.step < LAST_STEP}
          <button class={secondary} data-testid="onboarding-skip" onclick={() => (confirmingSkip = true)} inert={confirmingSkip}>
            {t("onboarding.skip")}
          </button>
        {/if}
      </header>

      <div class="min-h-0 flex-1 overflow-y-auto p-5 text-sm text-fg-secondary" inert={confirmingSkip}>
        {#if onboarding.step === 0}
          <div class="space-y-4">
            <div class="flex items-center gap-3">
              <img src="/favicon.svg" alt="" class="size-12 shrink-0" />
              <p>{t("onboarding.welcomeText")}</p>
            </div>
            <p class="text-fg-muted">{t("onboarding.welcomeLanguage")}</p>
            <LanguageSection />
          </div>
        {:else if onboarding.step === 1}
          <div class="space-y-4">
            <p>{@html t("onboarding.networkTextHtml")}</p>
            <div class="rounded-2xl border border-line bg-surface-1/70 p-4">
              <h3 class="mb-1.5 flex items-center gap-2 font-semibold text-fg">
                <Icon name="shield" class="size-4 text-accent-fg" />{t("onboarding.firewallTitle")}
              </h3>
              <p>{@html t("onboarding.firewallTextHtml")}</p>
              <p class="mt-2 text-xs text-fg-subtle">{t("onboarding.firewallHint")}</p>
            </div>
          </div>
        {:else if onboarding.step === 2}
          <div class="space-y-4">
            <p>{t("onboarding.tvText")}</p>
            <div class="rounded-2xl border border-accent/30 bg-accent/10 p-4">{@html t("onboarding.tvPathHtml")}</div>
            <ul class="space-y-2 text-fg-muted">
              <li class="flex gap-2">
                <Icon name="warn" class="mt-0.5 size-4 shrink-0 text-warn-fg-muted" />{t("onboarding.tvLimitedNote")}
              </li>
              <li class="flex gap-2">
                <Icon name="warn" class="mt-0.5 size-4 shrink-0 text-fg-subtle" />{t("onboarding.tvDisabledNote")}
              </li>
            </ul>
          </div>
        {:else if onboarding.step === 3}
          <div class="space-y-3" aria-live="polite">
            <div class="flex items-center justify-between gap-3">
              <p class="font-medium text-fg-soft">
                {#if remote.scanning}
                  {t("onboarding.findSearching")}
                {:else if remote.devices.length > 0}
                  {tn("onboarding.findFound", remote.devices.length)}
                {:else if remote.hasScanned}
                  {t("onboarding.noneTitle")}
                {/if}
              </p>
              <button
                class="{secondary} shrink-0 border border-line-strong disabled:opacity-50"
                disabled={remote.scanning}
                onclick={() => remote.discover()}
              >
                <Icon name="refresh" class="size-4 {remote.scanning ? 'animate-spin' : ''}" />{t("common.rescan")}
              </button>
            </div>

            {#if remote.scanning && remote.devices.length === 0}
              <div class="animate-pulse rounded-xl bg-surface-2/50 p-4">
                <div class="mb-2 h-3 w-32 rounded bg-surface-3/60"></div>
                <div class="h-3 w-48 rounded bg-surface-3/40"></div>
              </div>
            {/if}

            {#if remote.devices.length > 0}
              <ul class="space-y-2">
                {#each remote.devices as device (device.serial)}
                  {@const entry = remote.statuses.get(device.serial)}
                  <li class="rounded-xl border border-line bg-surface-1/70 p-3">
                    <div class="flex items-center gap-2.5">
                      <Icon name={device.isTv ? "tv" : "box"} class="size-5 shrink-0 text-accent-fg" />
                      <div class="min-w-0 flex-1">
                        <div class="truncate font-medium text-fg">{displayName(device)}</div>
                        <div class="truncate text-xs text-fg-subtle">{device.model} · {device.ip}</div>
                      </div>
                      {#if entry?.status?.limited}
                        <span class="flex shrink-0 items-center gap-1.5 text-xs text-warn-fg">
                          <span class="size-2 rounded-full bg-warn-solid"></span>{t("devices.limited")}
                        </span>
                      {:else if entry?.error && !entry.status}
                        <span class="flex shrink-0 items-center gap-1.5 text-xs text-danger-fg">
                          <span class="size-2 rounded-full bg-danger"></span>{t("devices.noResponse")}
                        </span>
                      {:else if entry?.status}
                        <span class="flex shrink-0 items-center gap-1.5 text-xs text-success-fg-strong">
                          <span class="size-2 rounded-full bg-success"></span>{t("onboarding.deviceReady")}
                        </span>
                      {:else}
                        <span class="shrink-0 text-xs text-fg-subtle">{t("onboarding.deviceChecking")}</span>
                      {/if}
                    </div>
                    {#if entry?.status?.limited}
                      <p class="mt-2 flex gap-2 text-xs text-warn-fg-strong/90">
                        <Icon name="warn" class="size-4 shrink-0 text-warn-fg-muted" />{t("onboarding.deviceLimited")}
                      </p>
                    {:else if entry?.error && !entry.status}
                      <p class="mt-2 text-xs text-fg-subtle">{t("onboarding.deviceNoResponse")}</p>
                    {/if}
                  </li>
                {/each}
              </ul>
            {:else if remote.hasScanned && !remote.scanning}
              {#if remote.scanError}<p class="text-danger-fg">{remote.scanError}</p>{/if}
              <ul class="space-y-1.5 text-fg-muted">
                <li>• {@html t("app.tipNetworkHtml")}</li>
                <li>• {@html t("app.tipPowerHtml")}</li>
                <li>• {@html t("onboarding.tipVpnHtml")}</li>
                <li>• {@html t("onboarding.tipGuestHtml")}</li>
                <li>• {@html t("onboarding.tipFirewallHtml")}</li>
              </ul>
              <p class="text-xs text-fg-subtle">{t("onboarding.findLater")}</p>
            {/if}
          </div>
        {:else}
          <div class="space-y-3">
            <p>{t("onboarding.doneText")}</p>
            <ul class="space-y-2.5">
              {#each [["keyboard", "onboarding.tipShortcutsHtml"], ["x", "onboarding.tipTrayHtml"], ["gear", "onboarding.tipSettingsHtml"]] as const as [icon, key] (key)}
                <li class="flex gap-3 rounded-xl border border-line bg-surface-1/70 p-3">
                  <Icon name={icon} class="mt-0.5 size-4 shrink-0 text-accent-fg" />
                  <span>{@html t(key)}</span>
                </li>
              {/each}
            </ul>
          </div>
        {/if}
      </div>

      <footer class="flex items-center gap-3 border-t border-line px-5 py-3" inert={confirmingSkip}>
        <div class="flex-1">
          {#if onboarding.step > 0}
            <button class={secondary} onclick={() => go(onboarding.step - 1)}>
              <Icon name="left" class="size-4" />{t("onboarding.back")}
            </button>
          {/if}
        </div>
        <!-- [a11y] The dots stay small; each button has a 24px hit area around its dot. -->
        <div class="flex items-center">
          {#each steps as s, i (i)}
            <button
              class="group flex h-6 min-w-6 items-center justify-center rounded-full"
              aria-label={t("onboarding.goToStep", { step: i + 1 })}
              aria-current={i === onboarding.step ? "step" : undefined}
              title={s.title}
              onclick={() => go(i)}
            >
              <span
                class="h-2 rounded-full transition-all {i === onboarding.step
                  ? 'w-5 bg-accent'
                  : 'w-2 bg-surface-3 group-hover:bg-surface-4'}"
              ></span>
            </button>
          {/each}
        </div>
        <div class="flex flex-1 justify-end">
          {#if onboarding.step < LAST_STEP}
            <button class={primary} data-testid="onboarding-next" data-autofocus={!confirmingSkip || undefined} onclick={() => go(onboarding.step + 1)}>
              {t("onboarding.next")}<Icon name="right" class="size-4" />
            </button>
          {:else}
            <button class={primary} data-testid="onboarding-finish" data-autofocus={!confirmingSkip || undefined} onclick={finish}>
              {t("onboarding.start")}
            </button>
          {/if}
        </div>
      </footer>

      {#if confirmingSkip}
        <div class="absolute inset-0 flex items-center justify-center bg-surface-0/80 p-6">
          <div
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="onboarding-skip-title"
            aria-describedby="onboarding-skip-text"
            class="w-full max-w-sm rounded-2xl border border-line-strong bg-surface-1 p-5 shadow-2xl"
          >
            <h3 id="onboarding-skip-title" class="text-base font-semibold text-fg-strong">{t("onboarding.skipConfirmTitle")}</h3>
            <p id="onboarding-skip-text" class="mt-1.5 text-sm text-fg-muted">{t("onboarding.skipConfirmText")}</p>
            <div class="mt-4 flex justify-end gap-2">
              <button class={secondary} data-autofocus onclick={() => (confirmingSkip = false)}>
                {t("onboarding.skipConfirmNo")}
              </button>
              <button class={primary} data-testid="onboarding-skip-confirm" onclick={finish}>{t("onboarding.skipConfirmYes")}</button>
            </div>
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}
