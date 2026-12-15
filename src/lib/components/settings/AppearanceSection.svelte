<script lang="ts">
  // [theme] Settings › Appearance: theme "system" | "dark" | "light" as a segmented control
  // (WAI-ARIA radio group: one tab stop, arrow keys move and select).
  import { t, type TKey } from "../../i18n/index.svelte";
  import { settings, updateSettings } from "../../settings.svelte";
  import { normalizeThemePref, THEME_PREFS, type ThemePref } from "../../theme.svelte";
  import Icon from "../Icon.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const icons: Record<ThemePref, string> = { system: "monitor", dark: "moon", light: "sun" };
  const labels: Record<ThemePref, TKey> = { system: "settings.themeSystem", dark: "settings.themeDark", light: "settings.themeLight" };
  const current = $derived(normalizeThemePref(settings.value.theme));

  function choose(pref: ThemePref) {
    if (pref !== current) void updateSettings({ theme: pref });
  }

  function onkeydown(e: KeyboardEvent) {
    const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    let i = THEME_PREFS.indexOf(current);
    if (step) i = (i + step + THEME_PREFS.length) % THEME_PREFS.length;
    else if (e.key === "Home") i = 0;
    else if (e.key === "End") i = THEME_PREFS.length - 1;
    else return;
    e.preventDefault();
    choose(THEME_PREFS[i]);
    (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role="radio"]')[i]?.focus();
  }
</script>

<SettingsSection title={t("settings.appearanceTitle")} description={t("settings.appearanceDescription")} icon="sun">
  <div
    role="radiogroup"
    aria-label={t("settings.themeLabel")}
    tabindex="-1"
    class="inline-flex rounded-xl border border-line-strong bg-surface-0 p-0.5"
    {onkeydown}
  >
    {#each THEME_PREFS as pref (pref)}
      <button
        type="button"
        role="radio"
        aria-checked={current === pref}
        tabindex={current === pref ? 0 : -1}
        class="flex min-h-8 items-center gap-1.5 rounded-[10px] px-3 py-1.5 text-sm transition-colors {current === pref
          ? 'bg-accent-strong font-medium text-on-accent'
          : 'text-fg-muted hover:bg-surface-2 hover:text-fg'}"
        onclick={() => choose(pref)}
      >
        <Icon name={icons[pref]} class="size-4" />{t(labels[pref])}
      </button>
    {/each}
  </div>
</SettingsSection>
