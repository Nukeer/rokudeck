<script lang="ts">
  // Schedules: turn on/off, go Home, open an app, tune a channel or run a macro at set times, per
  // TV or on all TVs. The scheduler runs in the backend (schedules.rs) while RokuDeck runs; this section edits
  // the rules (saved on every change) and shows the next runs and the run history.
  import { onMount } from "svelte";
  import * as api from "../../api";
  import type { AppInfo, KnownDevice, TvChannel } from "../../api";
  import { i18n, t } from "../../i18n/index.svelte";
  import { macrosSettings } from "../../macros.svelte";
  import {
    ALL_DEVICES,
    DAY_PRESETS,
    type DayPreset,
    matchingPreset,
    newScheduleId,
    type ScheduleAction,
    type ScheduleActionKind,
    type ScheduleRule,
    SCHEDULE_NAME_MAX,
    schedules,
    SCHEDULES_MAX_RULES,
    schedulesSettings,
    updateSchedulesSettings,
  } from "../../schedules.svelte";
  import { remote, toasts } from "../../stores.svelte";
  import Icon from "../Icon.svelte";
  import { displayNameFor, pickerList } from "../../devices.svelte"; // [devices]
  import Toggle from "../Toggle.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const NEXT_REFRESH_MS = 60_000;
  const DAY_KEYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"] as const;
  // Week shown starting on Monday.
  const DAY_ORDER = [1, 2, 3, 4, 5, 6, 0];
  const ACTION_KINDS: ScheduleActionKind[] = ["powerOn", "powerOff", "home", "launchApp", "tuneChannel", "runMacro"];
  const CHANNEL_RE = /^\d+(\.\d+)*$/;

  const cfg = $derived(schedulesSettings());
  // [macros] "Executar macro" is offered only with macros enabled (a rule that already uses it stays).
  const macroCfg = $derived(macrosSettings());
  let known = $state<KnownDevice[]>([]);
  // Installed apps / channels per online device (serial -> list).
  let appsBySerial = $state<Record<string, AppInfo[]>>({});
  let channelsBySerial = $state<Record<string, TvChannel[]>>({});

  onMount(() => {
    void api
      .getKnownDevices()
      .then((list) => (known = list))
      .catch(() => (known = []));
    void loadOnlineData();
    void schedules.refreshHistory();
    const id = setInterval(() => void schedules.refreshNext(), NEXT_REFRESH_MS);
    return () => clearInterval(id);
  });

  // Next runs follow the rules and the feature switch.
  const rulesKey = $derived(JSON.stringify([cfg.enabled, cfg.rules]));
  $effect(() => {
    void rulesKey;
    void schedules.refreshNext();
  });

  async function loadOnlineData() {
    const online = remote.devices;
    const [apps, channels] = await Promise.all([
      Promise.allSettled(online.map((d) => api.getApps(d.ip))),
      Promise.allSettled(online.map((d) => (d.isTv ? api.getTvChannels(d.ip) : Promise.resolve([])))),
    ]);
    const nextApps: Record<string, AppInfo[]> = {};
    const nextChannels: Record<string, TvChannel[]> = {};
    online.forEach((d, i) => {
      const a = apps[i];
      const c = channels[i];
      if (a.status === "fulfilled") nextApps[d.serial] = a.value;
      if (c.status === "fulfilled" && c.value.length > 0) nextChannels[d.serial] = c.value;
    });
    appsBySerial = nextApps;
    channelsBySerial = nextChannels;
  }

  function isTv(serial: string): boolean {
    if (serial === ALL_DEVICES) return true;
    return (known.find((k) => k.serial === serial) ?? remote.devices.find((d) => d.serial === serial))?.isTv ?? false;
  }

  function appsFor(serial: string): AppInfo[] {
    const lists = serial === ALL_DEVICES ? Object.values(appsBySerial) : appsBySerial[serial] ? [appsBySerial[serial]] : [];
    const map = new Map<string, AppInfo>();
    for (const list of lists) for (const a of list) if (!map.has(a.id)) map.set(a.id, a);
    return [...map.values()].sort((a, b) => a.name.localeCompare(b.name));
  }

  function channelsFor(serial: string): TvChannel[] {
    if (serial === ALL_DEVICES) return Object.values(channelsBySerial)[0] ?? [];
    return channelsBySerial[serial] ?? [];
  }

  function deviceName(serial: string): string {
    if (serial === ALL_DEVICES) return t("schedules.allTvs");
    return (
      displayNameFor(serial, known.find((k) => k.serial === serial)?.name ??
      remote.devices.find((d) => d.serial === serial)?.name ??
      t("schedules.unknownTv"))
    );
  }

  function saveRules(rules: ScheduleRule[]) {
    return updateSchedulesSettings({ rules });
  }

  function patchRule(id: string, patch: Partial<ScheduleRule>) {
    return saveRules(cfg.rules.map((r) => (r.id === id ? { ...r, ...patch } : r)));
  }

  function addRule() {
    const serial = remote.selected?.serial ?? known[0]?.serial ?? ALL_DEVICES;
    const rule: ScheduleRule = {
      id: newScheduleId(),
      name: "",
      enabled: true,
      serial,
      time: "07:00",
      days: [...DAY_PRESETS.everyDay],
      action: { kind: "powerOn" },
    };
    void saveRules([...cfg.rules, rule]);
  }

  function onName(rule: ScheduleRule, input: HTMLInputElement) {
    const name = input.value.trim().slice(0, SCHEDULE_NAME_MAX);
    if (name !== rule.name) void patchRule(rule.id, { name });
  }

  function onTime(rule: ScheduleRule, input: HTMLInputElement) {
    if (!/^\d\d:\d\d$/.test(input.value)) {
      input.value = rule.time;
      return;
    }
    if (input.value !== rule.time) void patchRule(rule.id, { time: input.value });
  }

  function onSerial(rule: ScheduleRule, serial: string) {
    const patch: Partial<ScheduleRule> = { serial };
    // Only TVs tune channels.
    if (rule.action.kind === "tuneChannel" && !isTv(serial)) patch.action = { kind: "powerOn" };
    void patchRule(rule.id, patch);
  }

  function onActionKind(rule: ScheduleRule, select: HTMLSelectElement) {
    const kind = select.value as ScheduleActionKind;
    let action: ScheduleAction;
    if (kind === "launchApp") {
      const app = appsFor(rule.serial)[0];
      if (!app) {
        toasts.push(t("schedules.appsUnavailable"), "info");
        select.value = rule.action.kind;
        return;
      }
      action = { kind, appId: app.id, appName: app.name };
    } else if (kind === "tuneChannel") {
      const ch = channelsFor(rule.serial).find((c) => !c.hidden) ?? channelsFor(rule.serial)[0];
      if (!ch) {
        toasts.push(t("schedules.channelsUnavailable"), "info");
        select.value = rule.action.kind;
        return;
      }
      action = { kind, channel: ch.number };
    } else if (kind === "runMacro") {
      const first = macroCfg.items[0];
      if (!macroCfg.enabled || !first) {
        toasts.push(t(macroCfg.enabled ? "schedules.noMacros" : "schedules.macrosDisabled"), "info");
        select.value = rule.action.kind;
        return;
      }
      action = { kind, macroId: first.id, macroName: first.name };
    } else {
      action = { kind };
    }
    void patchRule(rule.id, { action });
  }

  function onMacro(rule: ScheduleRule, macroId: string) {
    const m = macroCfg.items.find((x) => x.id === macroId);
    if (m) void patchRule(rule.id, { action: { kind: "runMacro", macroId: m.id, macroName: m.name } });
  }

  /** Current name of the macro (it may have been renamed), else the name saved in the rule. */
  function macroName(macroId: string, saved: string): string {
    return macroCfg.items.find((m) => m.id === macroId)?.name ?? (saved || macroId);
  }

  function onApp(rule: ScheduleRule, appId: string) {
    const app = appsFor(rule.serial).find((a) => a.id === appId);
    if (app) void patchRule(rule.id, { action: { kind: "launchApp", appId: app.id, appName: app.name } });
  }

  function onChannelInput(rule: ScheduleRule, input: HTMLInputElement) {
    const channel = input.value.trim();
    if (!CHANNEL_RE.test(channel) || channel.length > 16) {
      toasts.push(t("schedules.invalidChannel"));
      input.value = rule.action.kind === "tuneChannel" ? rule.action.channel : "";
      return;
    }
    void patchRule(rule.id, { action: { kind: "tuneChannel", channel } });
  }

  function toggleDay(rule: ScheduleRule, day: number) {
    const days = rule.days.includes(day) ? rule.days.filter((d) => d !== day) : [...rule.days, day].sort();
    if (days.length === 0) {
      toasts.push(t("schedules.needOneDay"), "info");
      return;
    }
    void patchRule(rule.id, { days });
  }

  function setPreset(rule: ScheduleRule, preset: DayPreset) {
    void patchRule(rule.id, { days: [...DAY_PRESETS[preset]] });
  }

  function actionLabel(a: ScheduleAction): string {
    if (a.kind === "launchApp") return `${t("schedules.actions.launchApp")}: ${a.appName || a.appId}`;
    if (a.kind === "tuneChannel") return `${t("schedules.actions.tuneChannel")}: ${a.channel}`;
    if (a.kind === "runMacro") return `${t("schedules.actions.runMacro")}: ${macroName(a.macroId, a.macroName)}`;
    return t(`schedules.actions.${a.kind}`);
  }

  function ruleName(ruleId: string, fallback: string): string {
    const r = cfg.rules.find((x) => x.id === ruleId);
    return r ? r.name || t("schedules.untitled") : fallback;
  }

  const nextFormat = $derived(
    new Intl.DateTimeFormat(i18n.lang, { weekday: "short", day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }),
  );
  const historyFormat = $derived(
    new Intl.DateTimeFormat(i18n.lang, { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }),
  );

  const field =
    "w-full rounded-lg border border-line-strong bg-surface-0 px-2 py-1.5 text-xs text-fg focus:border-accent focus:outline-none disabled:opacity-50";
</script>

<SettingsSection
  title={t("schedules.title")}
  description={t("schedules.description")}
  icon="calendar"
  enabled={cfg.enabled}
  onEnabledChange={(v) => updateSchedulesSettings({ enabled: v })}
>
  <div class="mb-3 flex gap-2 rounded-xl border border-info/25 bg-info/10 p-2.5 text-xs text-info-fg-stronger">
    <Icon name="help" class="size-4 shrink-0 text-info-fg" />
    <div class="space-y-1">
      <p>{t("schedules.requirementNote")}</p>
      <p class="text-info-fg-strong/80">{t("schedules.sequenceHint")}</p>
      {#if !macroCfg.enabled}
        <p class="text-info-fg-strong/80">{t("schedules.macrosDisabled")}</p>
      {/if}
    </div>
  </div>

  <!-- Rules -->
  <div class="flex items-center justify-between">
    <h4 class="text-xs font-semibold tracking-wide text-fg-muted uppercase">{t("schedules.rulesTitle")}</h4>
    <button
      class="flex items-center gap-1 rounded-lg bg-surface-2 px-2.5 py-1.5 text-xs font-medium text-fg-soft hover:bg-accent-strong hover:text-on-accent disabled:opacity-50"
      disabled={cfg.rules.length >= SCHEDULES_MAX_RULES}
      title={cfg.rules.length >= SCHEDULES_MAX_RULES ? t("schedules.maxRules", { max: SCHEDULES_MAX_RULES }) : t("schedules.add")}
      onclick={addRule}
    >
      <Icon name="plus" class="size-3.5" />{t("schedules.add")}
    </button>
  </div>

  {#if cfg.rules.length === 0}
    <p class="mt-2 text-xs text-fg-subtle">{t("schedules.noRules")}</p>
  {:else}
    <ul class="mt-2 space-y-2">
      {#each cfg.rules as rule (rule.id)}
        {@const tv = isTv(rule.serial)}
        {@const apps = appsFor(rule.serial)}
        {@const channels = channelsFor(rule.serial)}
        {@const preset = matchingPreset(rule.days)}
        {@const testing = schedules.running.includes(rule.id)}
        <li class="space-y-2 rounded-xl bg-surface-2/50 p-3 {rule.enabled ? '' : 'opacity-60'}">
          <div class="flex items-center gap-2">
            <input
              type="text"
              value={rule.name}
              maxlength={SCHEDULE_NAME_MAX}
              placeholder={t("schedules.namePlaceholder")}
              aria-label={t("schedules.name")}
              onchange={(e) => onName(rule, e.currentTarget)}
              class="min-w-0 flex-1 rounded-lg border border-transparent bg-transparent px-1.5 py-1 text-sm font-medium text-fg placeholder:text-fg-subtle hover:border-line-strong focus:border-accent focus:bg-surface-0 focus:outline-none"
            />
            <button
              class="flex shrink-0 items-center gap-1 rounded-lg px-2 py-1 text-xs text-fg-secondary hover:bg-surface-3 hover:text-fg-strong disabled:opacity-60"
              disabled={testing}
              title={t("schedules.test")}
              onclick={() => schedules.runNow(rule)}
            >
              <Icon name={testing ? "refresh" : "play"} class="size-3.5 {testing ? 'animate-spin' : ''}" />
              {testing ? t("schedules.testing") : t("schedules.test")}
            </button>
            <Toggle checked={rule.enabled} label={t("schedules.ruleEnabled")} onchange={(v) => patchRule(rule.id, { enabled: v })} />
            <button
              class="flex size-7 shrink-0 items-center justify-center rounded-lg text-fg-subtle hover:bg-danger/15 hover:text-danger-fg"
              title={t("schedules.delete")}
              aria-label={t("schedules.delete")}
              onclick={() => void saveRules(cfg.rules.filter((r) => r.id !== rule.id))}
            >
              <Icon name="trash" class="size-4" />
            </button>
          </div>

          <div class="grid grid-cols-[minmax(0,1fr)_5.5rem_minmax(0,1fr)_minmax(0,1fr)] gap-2">
            <label class="block min-w-0">
              <span class="mb-1 block text-[11px] text-fg-subtle">{t("schedules.tv")}</span>
              <select class={field} value={rule.serial} onchange={(e) => onSerial(rule, e.currentTarget.value)}>
                <option value={ALL_DEVICES}>{t("schedules.allTvs")}</option>
                {#each pickerList(known, rule.serial) as k (k.serial)}
                  <option value={k.serial}>{deviceName(k.serial)}</option>
                {/each}
                {#if rule.serial !== ALL_DEVICES && !known.some((k) => k.serial === rule.serial)}
                  <option value={rule.serial}>{deviceName(rule.serial)}</option>
                {/if}
              </select>
            </label>
            <label class="block">
              <span class="mb-1 block text-[11px] text-fg-subtle">{t("schedules.time")}</span>
              <input
                type="time"
                value={rule.time}
                required
                onchange={(e) => onTime(rule, e.currentTarget)}
                class="{field} tabular-nums [color-scheme:dark]"
              />
            </label>
            <label class="block min-w-0">
              <span class="mb-1 block text-[11px] text-fg-subtle">{t("schedules.action")}</span>
              <select class={field} value={rule.action.kind} onchange={(e) => onActionKind(rule, e.currentTarget)}>
                {#each ACTION_KINDS.filter((k) => (k !== "tuneChannel" || tv) && (k !== "runMacro" || macroCfg.enabled || rule.action.kind === "runMacro")) as kind (kind)}
                  <option value={kind}>{t(`schedules.actions.${kind}`)}</option>
                {/each}
              </select>
            </label>
            {#if rule.action.kind === "launchApp"}
              {@const action = rule.action}
              <label class="block min-w-0">
                <span class="mb-1 block text-[11px] text-fg-subtle">{t("schedules.app")}</span>
                <select class={field} value={action.appId} onchange={(e) => onApp(rule, e.currentTarget.value)}>
                  {#if !apps.some((a) => a.id === action.appId)}
                    <option value={action.appId}>{action.appName || action.appId}</option>
                  {/if}
                  {#each apps as a (a.id)}
                    <option value={a.id}>{a.name}</option>
                  {/each}
                </select>
              </label>
            {:else if rule.action.kind === "tuneChannel"}
              {@const action = rule.action}
              <label class="block min-w-0">
                <span class="mb-1 block text-[11px] text-fg-subtle">{t("schedules.channel")}</span>
                {#if channels.length > 0}
                  <select
                    class={field}
                    value={action.channel}
                    onchange={(e) => patchRule(rule.id, { action: { kind: "tuneChannel", channel: e.currentTarget.value } })}
                  >
                    {#if !channels.some((c) => c.number === action.channel)}
                      <option value={action.channel}>{action.channel}</option>
                    {/if}
                    {#each channels as c (c.number)}
                      <option value={c.number}>{c.number} · {c.name}</option>
                    {/each}
                  </select>
                {:else}
                  <input
                    type="text"
                    inputmode="decimal"
                    value={action.channel}
                    maxlength="16"
                    placeholder={t("schedules.channelPlaceholder")}
                    onchange={(e) => onChannelInput(rule, e.currentTarget)}
                    class="{field} tabular-nums"
                  />
                {/if}
              </label>
            {:else if rule.action.kind === "runMacro"}
              {@const action = rule.action}
              <label class="block min-w-0">
                <span class="mb-1 block text-[11px] text-fg-subtle">{t("schedules.macro")}</span>
                <select class={field} value={action.macroId} onchange={(e) => onMacro(rule, e.currentTarget.value)}>
                  {#if !macroCfg.items.some((m) => m.id === action.macroId)}
                    <option value={action.macroId}>{action.macroName || action.macroId}</option>
                  {/if}
                  {#each macroCfg.items as m (m.id)}
                    <option value={m.id}>{m.name}</option>
                  {/each}
                </select>
              </label>
            {:else}
              <div></div>
            {/if}
          </div>

          <div class="flex flex-wrap items-center gap-1" role="group" aria-label={t("schedules.days")}>
            {#each DAY_ORDER as day (day)}
              {@const on = rule.days.includes(day)}
              <button
                type="button"
                aria-pressed={on}
                title={t(`schedules.dayNames.${DAY_KEYS[day]}`)}
                aria-label={t(`schedules.dayNames.${DAY_KEYS[day]}`)}
                class="h-7 min-w-9 rounded-lg px-1 text-[11px] font-medium transition-colors {on
                  ? 'bg-accent-strong text-on-accent hover:bg-accent'
                  : 'bg-surface-1 text-fg-muted hover:bg-surface-3 hover:text-fg-soft'}"
                onclick={() => toggleDay(rule, day)}>{t(`schedules.daysShort.${DAY_KEYS[day]}`)}</button
              >
            {/each}
            <span class="mx-0.5 h-4 w-px bg-surface-3"></span>
            {#each Object.keys(DAY_PRESETS) as DayPreset[] as p (p)}
              <button
                type="button"
                aria-pressed={preset === p}
                class="rounded-md px-1 py-1 text-[11px] whitespace-nowrap transition-colors {preset === p
                  ? 'text-accent-fg'
                  : 'text-fg-subtle hover:bg-surface-3 hover:text-fg-soft'}"
                onclick={() => setPreset(rule, p)}>{t(`schedules.presets.${p}`)}</button
              >
            {/each}
          </div>
          {#if rule.serial === ALL_DEVICES}
            <p class="text-[11px] text-fg-subtle">{t("schedules.allTvsHint")}</p>
          {/if}
          {#if rule.action.kind === "launchApp" && apps.length === 0}
            <p class="text-[11px] text-warn-fg">{t("schedules.appsUnavailable")}</p>
          {/if}
          {#if rule.action.kind === "runMacro"}
            {@const action = rule.action}
            {#if !macroCfg.items.some((m) => m.id === action.macroId)}
              <p class="text-[11px] text-warn-fg" role="alert">
                {t("schedules.macroMissing", { name: action.macroName || action.macroId })}
              </p>
            {:else if !macroCfg.enabled}
              <p class="text-[11px] text-warn-fg" role="alert">{t("schedules.macroOff")}</p>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <div class="mt-4 grid grid-cols-2 gap-4">
    <!-- Next runs -->
    <div class="min-w-0">
      <h4 class="text-xs font-semibold tracking-wide text-fg-muted uppercase">{t("schedules.nextTitle")}</h4>
      {#if schedules.nextRuns.length === 0}
        <p class="mt-2 text-xs text-fg-subtle">{t("schedules.nextEmpty")}</p>
      {:else}
        <ul class="mt-2 space-y-1">
          {#each schedules.nextRuns as n (`${n.ruleId}|${n.at}`)}
            {@const rule = cfg.rules.find((r) => r.id === n.ruleId)}
            <li class="flex items-baseline gap-2 text-xs">
              <span class="shrink-0 text-fg-secondary tabular-nums">{nextFormat.format(n.at)}</span>
              <span class="min-w-0 truncate text-fg-muted" title={rule ? `${actionLabel(rule.action)} · ${deviceName(rule.serial)}` : ""}>
                {ruleName(n.ruleId, n.ruleName)}{#if rule}<span class="text-fg-subtle">{` · ${deviceName(rule.serial)}`}</span>{/if}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <!-- History -->
    <div class="min-w-0">
      <h4 class="text-xs font-semibold tracking-wide text-fg-muted uppercase">{t("schedules.historyTitle")}</h4>
      {#if schedules.history.length === 0}
        <p class="mt-2 text-xs text-fg-subtle">{t("schedules.historyEmpty")}</p>
      {:else}
        <ul class="mt-2 max-h-48 space-y-1 overflow-y-auto pr-1">
          {#each schedules.history as h, i (`${h.at}|${h.ruleId}|${h.serial}|${i}`)}
            <li class="flex items-start gap-1.5 text-xs" title={h.error ?? actionLabel(h.action)}>
              <Icon
                name={h.ok ? "play" : "warn"}
                class="mt-0.5 size-3 shrink-0 {h.ok ? 'text-success-fg' : 'text-danger-fg-muted'}"
              />
              <div class="min-w-0 flex-1">
                <p class="truncate text-fg-secondary">
                  {h.ruleName}<span class="text-fg-subtle">{` · ${displayNameFor(h.serial, h.deviceName)}`}</span>
                </p>
                <p class="truncate text-[11px] {h.ok ? 'text-fg-subtle' : 'text-danger-fg'}">
                  <span class="tabular-nums">{historyFormat.format(h.at)}</span>
                  {h.manual ? ` (${t("schedules.historyTest")})` : ""} · {h.ok ? t("schedules.ok") : (h.error ?? t("schedules.failed"))}
                </p>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </div>
</SettingsSection>
