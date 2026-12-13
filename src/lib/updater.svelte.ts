// Auto-update state shared by the Settings section (UpdaterSection) and the main-window banner
// (UpdateBanner). The backend (src-tauri/src/updater.rs) checks on startup and emits
// `update-available`; installing streams `update-progress` and then restarts the app.
import * as api from "./api";
import { settings } from "./settings.svelte";

export type UpdaterStatus = "idle" | "checking" | "upToDate" | "available" | "downloading" | "installing" | "error";

/** Delay of the dev mock's simulated startup check (the backend uses ~10 s). */
const MOCK_STARTUP_DELAY_MS = 10_000;

class UpdaterStore {
  /** Running app version ("" until loaded). */
  version = $state("");
  status = $state<UpdaterStatus>("idle");
  /** Newer version found by the last check, if any. */
  info = $state<api.UpdateInfo | null>(null);
  progress = $state<api.UpdateProgress | null>(null);
  error = $state<string | null>(null);
  /** "Later" on the banner hides it for this session. */
  bannerDismissed = $state(false);

  busy = $derived(this.status === "checking" || this.status === "downloading" || this.status === "installing");
  /** 0–100, or null when the size is unknown. */
  percent = $derived(
    this.progress?.total ? Math.min(100, Math.floor((this.progress.downloaded / this.progress.total) * 100)) : null,
  );
  showBanner = $derived(this.info != null && !this.bannerDismissed && this.status !== "upToDate");

  /** Loads the version and subscribes to backend events. Returns a teardown function. */
  init(): () => void {
    let disposed = false;
    const unlisteners: (() => void)[] = [];
    const keep = (p: Promise<() => void>) =>
      void p.then((fn) => (disposed ? fn() : unlisteners.push(fn))).catch((e) => console.warn("[updater]", e));

    void api.getAppVersion().then((v) => (this.version = v)).catch(() => {});
    keep(api.listenEvent<api.UpdateInfo>(api.UPDATE_AVAILABLE_EVENT, (info) => this.#found(info)));
    keep(api.listenEvent<api.UpdateProgress>(api.UPDATE_PROGRESS_EVENT, (p) => this.#onProgress(p)));

    // Dev mock (no backend): simulate the startup check.
    let timer: ReturnType<typeof setTimeout> | undefined;
    if (!api.isTauri) {
      timer = setTimeout(() => {
        if (settings.value.updater?.checkOnStartup ?? true) {
          void api.checkForUpdate().then((info) => info && this.#found(info)).catch(() => {});
        }
      }, MOCK_STARTUP_DELAY_MS);
    }

    return () => {
      disposed = true;
      clearTimeout(timer);
      unlisteners.forEach((fn) => fn());
    };
  }

  /** "Check now". */
  async check() {
    if (this.busy) return;
    this.status = "checking";
    this.error = null;
    try {
      const info = await api.checkForUpdate();
      if (info) this.#found(info, true);
      else {
        this.info = null;
        this.status = "upToDate";
      }
    } catch (e) {
      this.#fail(e);
    }
  }

  /** "Download and install": on success the app restarts, so this only returns on failure. */
  async install() {
    if (this.busy) return;
    this.status = "downloading";
    this.progress = null;
    this.error = null;
    try {
      await api.installUpdate();
    } catch (e) {
      this.#fail(e);
    }
  }

  dismissBanner() {
    this.bannerDismissed = true;
  }

  /** `fromCheck`: result of our own "Check now" (which is what made us busy). */
  #found(info: api.UpdateInfo, fromCheck = false) {
    this.info = info;
    if (fromCheck || !this.busy) this.status = "available";
  }

  #onProgress(p: api.UpdateProgress) {
    this.progress = p;
    if (this.status !== "downloading" && this.status !== "installing") return;
    this.status = p.total != null && p.downloaded >= p.total ? "installing" : "downloading";
  }

  #fail(e: unknown) {
    this.error = e instanceof Error ? e.message : String(e);
    this.status = "error";
  }
}

export const updater = new UpdaterStore();
