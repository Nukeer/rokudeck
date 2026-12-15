<script lang="ts">
  // Settings panel (modal). Each section is its own component in this folder.
  // To add a feature section: create ONE file (e.g. SleepTimerSection.svelte, built on
  // SettingsSection.svelte), then uncomment its import line and its tag in the reserved slots
  // below. Slots are alphabetical and separated by blank lines so parallel branches merge cleanly.
  import { t } from "../../i18n/index.svelte";
  import { settings } from "../../settings.svelte";
  import Icon from "../Icon.svelte";
  import LanguageSection from "./LanguageSection.svelte";
  import AppearanceSection from "./AppearanceSection.svelte"; // [theme]
  import DevicesSection from "./DevicesSection.svelte"; // [devices]

  import HistorySection from "./HistorySection.svelte"; // [history]

  import IntegrationsSection from "./IntegrationsSection.svelte"; // [integrations]

  import MacrosSection from "./MacrosSection.svelte"; // [macros]
  import NotificationsSection from "./NotificationsSection.svelte"; // [notifications]

  import OnboardingSection from "./OnboardingSection.svelte"; // [onboarding]

  import ParentalSection from "./ParentalSection.svelte"; // [parental]

  import RealtimeSection from "./RealtimeSection.svelte"; // [realtime]

  import SchedulesSection from "./SchedulesSection.svelte"; // [schedules]

  import ShortcutsSection from "./ShortcutsSection.svelte"; // [shortcuts] (global shortcuts + start with Windows)

  import SleepTimerSection from "./SleepTimerSection.svelte"; // [sleepTimer]

  import UpdaterSection from "./UpdaterSection.svelte"; // [updater]

  import DiagnosticsSection from "./DiagnosticsSection.svelte"; // [diagnostics]

  import { focusTrap } from "../../a11y"; // [a11y]

  const close = () => (settings.panelOpen = false);
  // [a11y] Focus goes back to the gear button (or whatever opened the panel) on close.
  const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;

  function autofocus(node: HTMLElement) {
    node.focus();
  }
</script>

<!-- Escape is handled in App.svelte (it owns the global keyboard handler). -->
<div class="fixed inset-0 z-40 flex items-center justify-center bg-black/60 p-6 backdrop-blur-sm">
  <button class="absolute inset-0 cursor-default" aria-label={t("settings.close")} tabindex="-1" onclick={close}></button>
  <div
    role="dialog"
    aria-modal="true"
    aria-labelledby="settings-title"
    use:focusTrap={opener}
    class="relative flex max-h-full w-full max-w-2xl flex-col overflow-hidden rounded-2xl border border-line bg-surface-0 shadow-2xl"
  >
    <header class="flex items-center gap-2.5 border-b border-line px-5 py-3.5">
      <Icon name="gear" class="size-5 text-accent-icon" />
      <h2 id="settings-title" class="flex-1 text-base font-semibold text-fg-strong">{t("settings.title")}</h2>
      <button
        use:autofocus
        class="flex size-8 items-center justify-center rounded-lg text-fg-muted hover:bg-surface-2 hover:text-fg"
        title={t("settings.close")}
        aria-label={t("settings.close")}
        data-testid="close-settings"
        onclick={close}
      >
        <Icon name="x" class="size-4" />
      </button>
    </header>

    <div class="min-h-0 flex-1 space-y-3 overflow-y-auto p-5">
      <LanguageSection />
      <AppearanceSection /><!-- [theme] -->
      <DevicesSection /><!-- [devices] -->

      <NotificationsSection /><!-- [notifications] -->

      <SleepTimerSection /><!-- [sleepTimer] -->

      <ParentalSection /><!-- [parental] -->

      <RealtimeSection /><!-- [realtime] -->
      <HistorySection /><!-- [history] -->

      <SchedulesSection /><!-- [schedules] -->

      <ShortcutsSection /><!-- [shortcuts] -->

      <MacrosSection /><!-- [macros] -->

      <IntegrationsSection /><!-- [integrations] -->

      <UpdaterSection /><!-- [updater] -->

      <DiagnosticsSection /><!-- [diagnostics] -->
      <OnboardingSection /><!-- [onboarding] -->
    </div>
  </div>
</div>
