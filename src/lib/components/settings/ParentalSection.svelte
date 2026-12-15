<script lang="ts">
  // Parental control: daily time limit per app, per TV or for all TVs. Counting and enforcement
  // happen in the backend (parental.rs) while RokuDeck runs; this section edits the rules and
  // shows today's usage.
  import { onMount } from "svelte";
  import * as api from "../../api";
  import type { AppInfo, KeyAction, KnownDevice } from "../../api";
  import { t } from "../../i18n/index.svelte";
  import {
    ALL_TVS,
    formatMinutes,
    newRuleId,
    parental,
    parentalSettings,
    PARENTAL_MAX_MINUTES,
    PARENTAL_MAX_RULES,
    type ParentalRule,
    updateParentalSettings,
  } from "../../parental.svelte";
  import { remote } from "../../stores.svelte";
  import Icon from "../Icon.svelte";
  import { displayNameFor, pickerList } from "../../devices.svelte"; // [devices]
  import Toggle from "../Toggle.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const USAGE_REFRESH_MS = 30_000;

  const cfg = $derived(parentalSettings());
  let known = $state<KnownDevice[]>([]);

  // Add-rule draft.
  let adding = $state(false);
  let draftSerial = $state<string>(ALL_TVS);
  let draftAppId = $state("");
  let draftMinutes = $state<number | null>(60);

  // Installed apps per online device (serial -> apps).
  let appsBySerial = $state<Record<string, AppInfo[]>>({});
  let appsLoading = $state(false);

  const draftApps = $derived.by(() => {
    const lists =
      draftSerial === ALL_TVS
        ? Object.values(appsBySerial)
        : appsBySerial[draftSerial]
          ? [appsBySerial[draftSerial]]
          : [];
    const map = new Map<string, AppInfo>();
    for (const list of lists) for (const a of list) if (!map.has(a.id)) map.set(a.id, a);
    return [...map.values()].sort((a, b) => a.name.localeCompare(b.name));
  });
  const draftValid = $derived(
    draftAppId !== "" &&
      draftMinutes != null &&
      Number.isInteger(draftMinutes) &&
      draftMinutes >= 1 &&
      draftMinutes <= PARENTAL_MAX_MINUTES,
  );

  onMount(() => {
    void api
      .getKnownDevices()
      .then((list) => (known = list))
      .catch(() => (known = []));
    const id = setInterval(() => void parental.refresh(), USAGE_REFRESH_MS);
    return () => clearInterval(id);
  });

  // Refresh the usage when the rules (or the day reset hour) change, and on open.
  const rulesKey = $derived(JSON.stringify([cfg.rules, cfg.resetHour]));
  $effect(() => {
    void rulesKey;
    void parental.refresh();
  });

  function deviceName(serial: string): string {
    if (serial === ALL_TVS) return t("parental.allTvs");
    return (
      displayNameFor(serial, known.find((k) => k.serial === serial)?.name ??
      remote.devices.find((d) => d.serial === serial)?.name ??
      t("parental.unknownTv"))
    );
  }

  /** Online devices (answering discovery) whose apps can be listed for the draft's TV. */
  function onlineFor(serial: string) {
    return remote.devices.filter((d) => serial === ALL_TVS || d.serial === serial);
  }

  async function loadApps(serial: string) {
    const targets = onlineFor(serial).filter((d) => !appsBySerial[d.serial]);
    if (targets.length === 0) return;
    appsLoading = true;
    const results = await Promise.allSettled(targets.map((d) => api.getApps(d.ip)));
    const next = { ...appsBySerial };
    results.forEach((r, i) => {
      if (r.status === "fulfilled") next[targets[i].serial] = r.value;
    });
    appsBySerial = next;
    appsLoading = false;
  }

  function openDraft() {
    draftSerial = remote.selected?.serial ?? ALL_TVS;
    draftAppId = "";
    draftMinutes = 60;
    adding = true;
    void loadApps(draftSerial);
  }

  function onDraftSerial(serial: string) {
    draftSerial = serial;
    if (!draftApps.some((a) => a.id === draftAppId)) draftAppId = "";
    void loadApps(serial);
  }

  function saveRules(rules: ParentalRule[]) {
    return updateParentalSettings({ rules });
  }

  async function addRule() {
    if (!draftValid || draftMinutes == null) return;
    const app = draftApps.find((a) => a.id === draftAppId);
    const rule: ParentalRule = {
      id: newRuleId(),
      serial: draftSerial,
      appId: draftAppId,
      appName: app?.name ?? draftAppId,
      dailyMinutes: draftMinutes,
      enabled: true,
    };
    if (await saveRules([...cfg.rules, rule])) adding = false;
  }

  function patchRule(id: string, patch: Partial<ParentalRule>) {
    void saveRules(cfg.rules.map((r) => (r.id === id ? { ...r, ...patch } : r)));
  }

  function onMinutes(rule: ParentalRule, input: HTMLInputElement) {
    const v = Math.round(Number(input.value));
    if (!Number.isFinite(v) || v < 1 || v > PARENTAL_MAX_MINUTES) {
      input.value = String(rule.dailyMinutes);
      return;
    }
    if (v !== rule.dailyMinutes) patchRule(rule.id, { dailyMinutes: v });
  }

  const hours = Array.from({ length: 24 }, (_, h) => h);
  const selectClass =
    "w-full rounded-xl border border-zinc-700 bg-zinc-950 px-3 py-2 text-sm text-zinc-100 focus:border-violet-500 focus:outline-none";
  const smallSelect =
    "w-full rounded-lg border border-zinc-700 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 focus:border-violet-500 focus:outline-none disabled:opacity-50";
</script>

<SettingsSection
  title={t("parental.title")}
  description={t("parental.description")}
  icon="shield"
  enabled={cfg.enabled}
  onEnabledChange={(v) => updateParentalSettings({ enabled: v })}
>
  <div class="mb-3 flex gap-2 rounded-xl border border-sky-500/25 bg-sky-500/10 p-2.5 text-xs text-sky-200">
    <Icon name="help" class="size-4 shrink-0 text-sky-400" />
    <p>{t("parental.requirementNote")}</p>
  </div>

  <div class="grid grid-cols-2 gap-3">
    <label class="block">
      <span class="mb-1 block text-xs text-zinc-400">{t("parental.actionLabel")}</span>
      <select
        class={selectClass}
        value={cfg.action}
        onchange={(e) => updateParentalSettings({ action: e.currentTarget.value as KeyAction })}
      >
        <option value="home">{t("parental.actionHome")}</option>
        <option value="powerOff">{t("parental.actionPowerOff")}</option>
      </select>
    </label>
    <label class="block">
      <span class="mb-1 block text-xs text-zinc-400">{t("parental.resetHourLabel")}</span>
      <select
        class={selectClass}
        value={String(cfg.resetHour)}
        onchange={(e) => updateParentalSettings({ resetHour: Number(e.currentTarget.value) })}
      >
        {#each hours as h (h)}
          <option value={String(h)}>{String(h).padStart(2, "0")}:00</option>
        {/each}
      </select>
    </label>
  </div>

  <!-- Rules -->
  <div class="mt-4 flex items-center justify-between">
    <h4 class="text-xs font-semibold tracking-wide text-zinc-400 uppercase">{t("parental.rulesTitle")}</h4>
    {#if !adding}
      <button
        class="flex items-center gap-1 rounded-lg bg-zinc-800 px-2.5 py-1.5 text-xs font-medium text-zinc-200 hover:bg-violet-600 hover:text-white disabled:opacity-50"
        disabled={cfg.rules.length >= PARENTAL_MAX_RULES}
        title={cfg.rules.length >= PARENTAL_MAX_RULES ? t("parental.maxRules", { max: PARENTAL_MAX_RULES }) : t("parental.addRule")}
        onclick={openDraft}
      >
        <Icon name="plus" class="size-3.5" />{t("parental.addRule")}
      </button>
    {/if}
  </div>

  {#if adding}
    <form
      class="mt-2 space-y-2 rounded-xl border border-zinc-700 bg-zinc-950/60 p-3"
      onsubmit={(e) => {
        e.preventDefault();
        void addRule();
      }}
    >
      <div class="grid grid-cols-[1fr_1fr_6.5rem] gap-2">
        <label class="block min-w-0">
          <span class="mb-1 block text-[11px] text-zinc-500">{t("parental.tv")}</span>
          <select class={smallSelect} value={draftSerial} onchange={(e) => onDraftSerial(e.currentTarget.value)}>
            <option value={ALL_TVS}>{t("parental.allTvs")}</option>
            {#each pickerList(known, draftSerial) as k (k.serial)}
              <option value={k.serial}>{deviceName(k.serial)}</option>
            {/each}
          </select>
        </label>
        <label class="block min-w-0">
          <span class="mb-1 block text-[11px] text-zinc-500">{t("parental.app")}</span>
          <select class={smallSelect} bind:value={draftAppId} disabled={draftApps.length === 0}>
            <option value="" disabled>
              {appsLoading ? t("parental.appsLoading") : t("parental.chooseApp")}
            </option>
            {#each draftApps as a (a.id)}
              <option value={a.id}>{a.name}</option>
            {/each}
          </select>
        </label>
        <label class="block">
          <span class="mb-1 block text-[11px] text-zinc-500">{t("parental.minutes")}</span>
          <input
            type="number"
            min="1"
            max={PARENTAL_MAX_MINUTES}
            step="1"
            bind:value={draftMinutes}
            class="w-full rounded-lg border border-zinc-700 bg-zinc-950 px-2 py-1.5 text-xs text-zinc-100 focus:border-violet-500 focus:outline-none"
          />
        </label>
      </div>
      {#if !appsLoading && draftApps.length === 0}
        <p class="text-[11px] text-amber-300">{t("parental.appsUnavailable")}</p>
      {/if}
      {#if draftSerial === ALL_TVS}
        <p class="text-[11px] text-zinc-500">{t("parental.allTvsHint")}</p>
      {/if}
      <div class="flex justify-end gap-2">
        <button type="button" class="rounded-lg px-3 py-1.5 text-xs text-zinc-300 hover:bg-zinc-800" onclick={() => (adding = false)}
          >{t("parental.cancel")}</button
        >
        <button
          type="submit"
          class="rounded-lg bg-violet-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-violet-500 disabled:opacity-50"
          disabled={!draftValid}>{t("parental.save")}</button
        >
      </div>
    </form>
  {/if}

  {#if cfg.rules.length === 0 && !adding}
    <p class="mt-2 text-xs text-zinc-500">{t("parental.noRules")}</p>
  {:else}
    <ul class="mt-2 space-y-1.5">
      {#each cfg.rules as rule (rule.id)}
        <li class="flex items-center gap-2 rounded-xl bg-zinc-800/50 px-3 py-2 {rule.enabled ? '' : 'opacity-60'}">
          <div class="min-w-0 flex-1">
            <p class="truncate text-sm text-zinc-100">{rule.appName || rule.appId}</p>
            <p class="truncate text-[11px] text-zinc-500">{deviceName(rule.serial)}</p>
          </div>
          <label class="flex shrink-0 items-center gap-1 text-[11px] text-zinc-400">
            <input
              type="number"
              min="1"
              max={PARENTAL_MAX_MINUTES}
              step="1"
              value={rule.dailyMinutes}
              aria-label={t("parental.minutes")}
              onchange={(e) => onMinutes(rule, e.currentTarget)}
              class="w-16 rounded-lg border border-zinc-700 bg-zinc-950 px-2 py-1 text-right text-xs text-zinc-100 tabular-nums focus:border-violet-500 focus:outline-none"
            />
            {t("parental.perDay")}
          </label>
          <Toggle checked={rule.enabled} label={t("parental.ruleEnabled")} onchange={(v) => patchRule(rule.id, { enabled: v })} />
          <button
            class="flex size-7 shrink-0 items-center justify-center rounded-lg text-zinc-500 hover:bg-red-500/15 hover:text-red-300"
            title={t("parental.deleteRule")}
            aria-label={t("parental.deleteRule")}
            onclick={() => void saveRules(cfg.rules.filter((r) => r.id !== rule.id))}
          >
            <Icon name="trash" class="size-4" />
          </button>
        </li>
      {/each}
    </ul>
  {/if}

  <!-- Usage today -->
  <div class="mt-4 flex items-center justify-between">
    <h4 class="text-xs font-semibold tracking-wide text-zinc-400 uppercase">{t("parental.usageTitle")}</h4>
    {#if parental.usage.some((u) => u.secondsToday > 0)}
      <button
        class="flex items-center gap-1 rounded-lg px-2 py-1 text-xs text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
        onclick={() => parental.reset()}
      >
        <Icon name="refresh" class="size-3.5" />{t("parental.resetUsage")}
      </button>
    {/if}
  </div>
  {#if parental.usage.length === 0}
    <p class="mt-2 text-xs text-zinc-500">{t("parental.usageEmpty")}</p>
  {:else}
    <ul class="mt-2 space-y-2">
      {#each parental.usage as u (`${u.serial}|${u.appId}`)}
        {@const pct = u.limitSecs > 0 ? Math.min(100, (u.secondsToday / u.limitSecs) * 100) : 0}
        {@const reached = u.secondsToday >= u.limitSecs}
        <li class="group">
          <div class="flex items-center gap-2 text-xs">
            <span class="min-w-0 flex-1 truncate text-zinc-200">
              {u.appName}<span class="text-zinc-500"> · {displayNameFor(u.serial, u.deviceName)}</span>
            </span>
            <span class="shrink-0 tabular-nums {reached ? 'text-red-300' : 'text-zinc-400'}">
              {reached ? `${t("parental.usageReached")} · ` : ""}{t("parental.usageOf", {
                used: formatMinutes(u.secondsToday),
                limit: formatMinutes(u.limitSecs),
              })}
            </span>
            <button
              class="flex size-6 shrink-0 items-center justify-center rounded-md text-zinc-500 opacity-0 group-hover:opacity-100 hover:bg-zinc-800 hover:text-zinc-100 focus-visible:opacity-100"
              title={t("parental.resetUsageRow", { app: u.appName, device: displayNameFor(u.serial, u.deviceName) })}
              aria-label={t("parental.resetUsageRow", { app: u.appName, device: displayNameFor(u.serial, u.deviceName) })}
              onclick={() => parental.reset(u.serial, u.appId)}
            >
              <Icon name="refresh" class="size-3.5" />
            </button>
          </div>
          <div
            class="mt-1 h-1.5 overflow-hidden rounded-full bg-zinc-800"
            role="meter"
            aria-label={`${u.appName} · ${displayNameFor(u.serial, u.deviceName)}`}
            aria-valuemin={0}
            aria-valuemax={u.limitSecs}
            aria-valuenow={Math.min(u.secondsToday, u.limitSecs)}
          >
            <div
              class="h-full rounded-full transition-[width] duration-300 {reached ? 'bg-red-500' : pct >= 80 ? 'bg-amber-400' : 'bg-violet-500'}"
              style="width: {pct}%"
            ></div>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</SettingsSection>
