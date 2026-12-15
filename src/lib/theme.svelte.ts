// [theme] Light/dark theme (#18). The preference lives in settings (`theme`); this module applies it
// to <html data-theme="dark|light"> and, for "system", follows `prefers-color-scheme` live.
// index.html applies the cached preference before the first paint (no flash); `applyThemePref`
// reconciles it with the settings once they load. Colors themselves are tokens in src/app.css.
// The native title bar follows the same preference (backend: settings::apply_window_theme).

export type ThemePref = "system" | "dark" | "light";
export type Theme = "dark" | "light";

export const THEME_PREFS: readonly ThemePref[] = ["system", "dark", "light"];
/** localStorage key read by the inline script in index.html: keep both in sync. */
export const THEME_CACHE_KEY = "rokudeck:theme";

export function normalizeThemePref(v: unknown): ThemePref {
  return THEME_PREFS.includes(v as ThemePref) ? (v as ThemePref) : "system";
}

export function resolveTheme(pref: ThemePref, systemDark: boolean): Theme {
  return pref === "system" ? (systemDark ? "dark" : "light") : pref;
}

const media = typeof window !== "undefined" && window.matchMedia ? window.matchMedia("(prefers-color-scheme: dark)") : null;

class ThemeState {
  pref = $state<ThemePref>("system");
  systemDark = $state(media?.matches ?? true);
  effective = $derived<Theme>(resolveTheme(this.pref, this.systemDark));
}

export const theme = new ThemeState();

media?.addEventListener("change", (e) => {
  theme.systemDark = e.matches;
  paint();
});

function paint() {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  const next = theme.effective;
  if (root.dataset.theme !== next) root.dataset.theme = next;
}

/** Applies a preference (from settings) and caches it for the next start. */
export function applyThemePref(value: unknown) {
  theme.pref = normalizeThemePref(value);
  paint();
  try {
    localStorage.setItem(THEME_CACHE_KEY, theme.pref);
  } catch {
    // Storage unavailable: only the pre-paint cache is lost.
  }
}
