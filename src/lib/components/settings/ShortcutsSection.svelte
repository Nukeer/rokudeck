<script lang="ts">
  // Two cards: global keyboard shortcuts (backend: shortcuts.rs) and start with Windows
  // (backend: autostart.rs). Settings live in `settings.shortcuts` / `settings.autostart`.
  // [macros] With macros enabled, a "Macros" sub-list binds shortcuts to macros (`macroBindings`);
  // a row key is the action id, or `macro:<id>` (same id as the backend's registration status).
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import * as api from "../../api";
  import { t, type TKey } from "../../i18n/index.svelte";
  import { macrosSettings } from "../../macros.svelte";
  import { settings } from "../../settings.svelte";
  import { remote } from "../../stores.svelte";
  import {
    DEFAULT_AUTOSTART,
    MACRO_BINDING_PREFIX,
    SHORTCUT_ACTIONS,
    bindingOf,
    captureCombo,
    displayAccelerator,
    macroBindingOf,
    normalizeAccelerator,
    patchAutostart,
    patchShortcuts,
  } from "../../shortcuts.svelte";
  import Toggle from "../Toggle.svelte";
  import { displayName } from "../../devices.svelte"; // [devices]
  import SettingsSection from "./SettingsSection.svelte";

  const sc = $derived(settings.value.shortcuts);
  const enabled = $derived(sc?.enabled ?? false);
  const autostart = $derived({ ...DEFAULT_AUTOSTART, ...settings.value.autostart });

  const targetSerial = $derived(sc?.targetSerial ?? null);
  const targetName = $derived.by(() => {
    if (!targetSerial) return null;
    const d = remote.devices.find((x) => x.serial === targetSerial) ?? remote.offline.find((x) => x.serial === targetSerial);
    return d ? displayName(d) : targetSerial;
  });

  const macroCfg = $derived(macrosSettings());

  const isMacroKey = (key: string) => key.startsWith(MACRO_BINDING_PREFIX);
  const macroIdOf = (key: string) => key.slice(MACRO_BINDING_PREFIX.length);

  /** Label of a row: the action name, or the macro name. */
  function actionLabel(key: string): string {
    if (!isMacroKey(key)) return t(`shortcuts.actions.${key}` as TKey);
    const id = macroIdOf(key);
    return macroCfg.items.find((m) => m.id === id)?.name ?? id;
  }

  /** Current accelerator of a row ("" = unbound). */
  function accelOf(key: string): string {
    return isMacroKey(key) ? macroBindingOf(sc, macroIdOf(key)) : bindingOf(sc, key as (typeof SHORTCUT_ACTIONS)[number]);
  }

  /** Every row that can hold a shortcut: fixed actions, then existing macros (when enabled). */
  const macroKeys = $derived(macroCfg.enabled ? macroCfg.items.map((m) => `${MACRO_BINDING_PREFIX}${m.id}`) : []);

  // --- Registration status (refreshed after every change; the backend also emits it) ---
  let status = $state<api.ShortcutStatus[]>([]);
  let autostartStatus = $state<api.AutostartStatus | null>(null);

  async function refreshStatus() {
    try {
      status = await api.getShortcutStatus();
    } catch (e) {
      console.warn("[shortcuts] status", e);
    }
  }

  async function refreshAutostart() {
    try {
      autostartStatus = await api.getAutostartStatus();
    } catch (e) {
      console.warn("[autostart] status", e);
    }
  }

  $effect(() => {
    void JSON.stringify(settings.value.shortcuts);
    void refreshStatus();
  });

  $effect(() => {
    void JSON.stringify(settings.value.autostart);
    void refreshAutostart();
  });

  onMount(() => {
    if (!api.isTauri) return;
    let unlisten: (() => void) | null = null;
    let disposed = false;
    void listen<api.ShortcutStatus[]>("shortcut-status", (e) => (status = e.payload)).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  // --- Recording a combo ---
  let recording = $state<string | null>(null);
  let rowError = $state<{ action: string; text: string } | null>(null);

  function startRecording(action: string) {
    rowError = null;
    recording = recording === action ? null : action;
  }

  async function save(action: string, accelerator: string) {
    recording = null;
    rowError = null;
    if (isMacroKey(action)) {
      // Unbinding removes the entry (null = JSON Merge Patch delete).
      await patchShortcuts({ macroBindings: { [macroIdOf(action)]: accelerator || null } });
    } else {
      await patchShortcuts({ bindings: { [action]: accelerator } });
    }
  }

  /** Other row (action or macro, even with macros off: the backend checks every macro) using it. */
  function duplicateOf(action: string, accelerator: string): string | null {
    const norm = normalizeAccelerator(accelerator);
    const keys = [...SHORTCUT_ACTIONS, ...macroCfg.items.map((m) => `${MACRO_BINDING_PREFIX}${m.id}`)];
    return keys.find((k) => k !== action && accelOf(k) && normalizeAccelerator(accelOf(k)) === norm) ?? null;
  }

  $effect(() => {
    if (!recording) return;
    const action = recording;
    // Capture phase on window: runs before App.svelte's handler, so Esc doesn't close the panel.
    const onKeydown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopImmediatePropagation();
      const r = captureCombo(e);
      switch (r.kind) {
        case "pending":
          return;
        case "cancel":
          recording = null;
          rowError = null;
          return;
        case "clear":
          void save(action, "");
          return;
        case "needsModifier":
          rowError = { action, text: t("shortcuts.needsModifier") };
          return;
        case "unsupported":
          rowError = { action, text: t("shortcuts.unsupported") };
          return;
        case "combo": {
          const dup = duplicateOf(action, r.accelerator);
          if (dup) {
            rowError = {
              action,
              text: t("shortcuts.duplicate", { shortcut: displayAccelerator(r.accelerator), action: actionLabel(dup) }),
            };
            return;
          }
          void save(action, r.accelerator);
        }
      }
    };
    const onKeyup = (e: KeyboardEvent) => e.stopImmediatePropagation();
    const cancel = () => (recording = null);
    window.addEventListener("keydown", onKeydown, true);
    window.addEventListener("keyup", onKeyup, true);
    window.addEventListener("blur", cancel);
    return () => {
      window.removeEventListener("keydown", onKeydown, true);
      window.removeEventListener("keyup", onKeyup, true);
      window.removeEventListener("blur", cancel);
    };
  });

  // Recording stops when the feature is turned off (the controls become inert).
  $effect(() => {
    if (!enabled) recording = null;
  });
</script>

{#snippet bindingRow(action: string)}
  {@const accel = accelOf(action)}
  {@const st = status.find((s) => s.action === action)}
  {@const isRec = recording === action}
  <tr class="align-top">
    <td class="py-2 pr-3 text-fg-soft">{actionLabel(action)}</td>
    <td class="py-2 pr-3">
      {#if isRec}
        <span class="inline-flex items-center gap-2 rounded-lg border border-accent/60 bg-accent/10 px-2 py-0.5 text-xs text-accent-fg-strong" aria-live="polite">
          <span class="size-1.5 animate-pulse rounded-full bg-accent-soft"></span>{t("shortcuts.recording")}
        </span>
        <p class="mt-1 text-[11px] text-fg-subtle">{t("shortcuts.recordingHint")}</p>
      {:else if accel}
        <kbd class="rounded-md border border-line-strong bg-surface-2 px-1.5 py-0.5 font-mono text-xs text-fg">{displayAccelerator(accel)}</kbd>
        {#if enabled && st?.ok}
          <span class="ml-1.5 inline-flex items-center gap-1 text-[11px] text-success-fg" title={t("shortcuts.active")}>
            <span class="size-1.5 rounded-full bg-success-solid"></span>{t("shortcuts.active")}
          </span>
        {/if}
      {:else}
        <span class="text-xs text-fg-subtle italic">{t("shortcuts.unbound")}</span>
      {/if}
      {#if rowError?.action === action}
        <p class="mt-1 text-xs text-warn-fg" role="alert">{rowError.text}</p>
      {:else if enabled && st && !st.ok && st.error}
        <p class="mt-1 text-xs text-danger-fg" role="alert">{st.error}</p>
      {/if}
    </td>
    <td class="py-1.5 text-right whitespace-nowrap">
      <button
        type="button"
        class="rounded-lg px-2 py-1 text-xs font-medium transition-colors {isRec
          ? 'bg-accent-strong text-on-accent hover:bg-accent'
          : 'bg-surface-2 text-fg-soft hover:bg-surface-3'}"
        title={t("shortcuts.recordTitle", { action: actionLabel(action) })}
        aria-pressed={isRec}
        onclick={() => startRecording(action)}
      >
        {t("shortcuts.record")}
      </button>
      {#if accel}
        <button
          type="button"
          class="ml-1 rounded-lg px-2 py-1 text-xs text-fg-muted hover:bg-surface-2 hover:text-fg"
          title={t("shortcuts.clear")}
          aria-label={`${t("shortcuts.clear")}: ${actionLabel(action)}`}
          onclick={() => save(action, "")}
        >
          ✕
        </button>
      {:else}
        <span class="ml-1 inline-block px-2 py-1 text-xs invisible" aria-hidden="true">✕</span>
      {/if}
    </td>
  </tr>
{/snippet}

<SettingsSection
  title={t("shortcuts.title")}
  description={t("shortcuts.description")}
  icon="keyboard"
  {enabled}
  onEnabledChange={(v) => patchShortcuts({ enabled: v })}
>
  <div class="space-y-3">
    <div class="rounded-xl border border-line bg-surface-0/60 px-3 py-2 text-xs text-fg-muted">
      <p class="text-fg-secondary">
        {targetName ? t("shortcuts.target", { name: targetName }) : t("shortcuts.targetNone")}
      </p>
      <p class="mt-0.5">{t("shortcuts.hiddenNote")}</p>
    </div>

    <table class="w-full text-sm">
      <thead>
        <tr class="text-left text-xs text-fg-subtle">
          <th class="pb-1.5 font-medium">{t("shortcuts.colAction")}</th>
          <th class="pb-1.5 font-medium">{t("shortcuts.colShortcut")}</th>
          <th class="pb-1.5"><span class="sr-only">{t("shortcuts.record")}</span></th>
        </tr>
      </thead>
      <tbody class="divide-y divide-line/70">
        {#each SHORTCUT_ACTIONS as action (action)}
          {@render bindingRow(action)}
        {/each}
      </tbody>
      {#if macroCfg.enabled}
        <tbody class="divide-y divide-line/70 border-t border-line">
          <tr>
            <td colspan="3" class="pt-3 pb-1">
              <h4 class="text-xs font-semibold tracking-wide text-fg-muted uppercase">{t("shortcuts.macrosTitle")}</h4>
              <p class="mt-0.5 text-xs text-fg-subtle">{t("shortcuts.macrosHint")}</p>
            </td>
          </tr>
          {#each macroKeys as key (key)}
            {@render bindingRow(key)}
          {:else}
            <tr>
              <td colspan="3" class="py-2 text-xs text-fg-subtle italic">{t("shortcuts.macrosEmpty")}</td>
            </tr>
          {/each}
        </tbody>
      {/if}
    </table>

    <button
      type="button"
      class="rounded-lg border border-line-strong px-3 py-1.5 text-xs text-fg-secondary hover:border-line-stronger hover:bg-surface-2"
      onclick={() => {
        recording = null;
        rowError = null;
        void patchShortcuts({ bindings: null });
      }}
    >
      {t("shortcuts.restoreDefaults")}
    </button>
  </div>
</SettingsSection>

<SettingsSection
  title={t("shortcuts.autostartTitle")}
  description={`${t("shortcuts.autostartDescription")} ${t("shortcuts.autostartNote")}`}
  icon="power"
  enabled={autostart.enabled}
  onEnabledChange={(v) => patchAutostart({ enabled: v })}
>
  <div class="flex items-start gap-3">
    <div class="min-w-0 flex-1">
      <p class="text-sm text-fg-soft">{t("shortcuts.startMinimized")}</p>
      <p class="text-xs text-fg-subtle">{t("shortcuts.startMinimizedHint")}</p>
    </div>
    <Toggle
      checked={autostart.startMinimized}
      label={t("shortcuts.startMinimized")}
      onchange={(v) => patchAutostart({ startMinimized: v })}
    />
  </div>
  {#if autostartStatus?.error}
    <p class="mt-2 text-xs text-danger-fg" role="alert">{autostartStatus.error}</p>
  {/if}
</SettingsSection>
