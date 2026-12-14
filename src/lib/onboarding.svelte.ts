// [onboarding] First-run setup guide (issue #7). The backend only stores whether it was completed
// (settings.onboarding); the wizard itself is OnboardingWizard.svelte, mounted in App.svelte.
import * as api from "./api";
import { settings, updateSettings } from "./settings.svelte";
import { remote } from "./stores.svelte";

/** Mirrors `OnboardingSettings` in src-tauri/src/onboarding.rs. */
export interface OnboardingSettings {
  completed: boolean;
  /** App version in which the guide was completed or skipped. */
  completedVersion?: string;
}

export const ONBOARDING_STEPS = 5;
export const LAST_STEP = ONBOARDING_STEPS - 1;

class OnboardingStore {
  open = $state(false);
  /** 0-based current step. */
  step = $state(0);
  #checked = false;

  /**
   * Runs once, after the settings are loaded: opens the guide if it was never completed.
   * Users upgrading from 0.1.0 (no `onboarding` yet) who already used a TV — known_devices.json
   * has entries — start at the last step (tips only), since their setup already works.
   */
  async showOnFirstLaunch() {
    if (this.#checked) return;
    this.#checked = true;
    if (settings.value.onboarding?.completed) return;
    const known = await api.getKnownDevices().catch(() => []);
    this.show(known.length > 0 ? LAST_STEP : 0);
  }

  /** Opens the guide (also from Settings). */
  show(step = 0) {
    settings.panelOpen = false;
    this.step = Math.min(Math.max(step, 0), LAST_STEP);
    this.open = true;
  }

  /** Completing or skipping: closes and remembers it. */
  async finish() {
    this.open = false;
    const version = await api.getAppVersion().catch(() => undefined);
    await updateSettings({ onboarding: { completed: true, completedVersion: version } });
    // The wizard shares the main discovery (remote store); only search again if nothing was found.
    if (!remote.scanning && remote.devices.length === 0) void remote.discover();
  }
}

export const onboarding = new OnboardingStore();
