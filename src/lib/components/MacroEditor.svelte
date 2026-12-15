<script lang="ts">
  // [macros] Macro editor: name, default delay and the step list (add / remove / reorder with
  // up-down buttons). Edits `macros.draft` in place; "Save" writes the settings.
  // `data-local-keys` keeps the global remote shortcuts (App.svelte) from grabbing Enter/arrows here.
  import type { MacroStep, MacroStepKind, RokuKey } from "../api";
  import { macros } from "../macros.svelte";
  import { MACRO_LIMITS, macroProblem, moveItem, stepProblem } from "../macro-steps";
  import { remote } from "../stores.svelte";
  import { t, type TKey } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";

  const KEYS: RokuKey[] = [
    "Home", "Back", "Up", "Down", "Left", "Right", "Select", "Play", "Rev", "Fwd", "InstantReplay", "Info",
    "VolumeUp", "VolumeDown", "VolumeMute", "Power", "PowerOn", "PowerOff", "ChannelUp", "ChannelDown",
    "InputTuner", "InputHDMI1", "InputHDMI2", "InputHDMI3", "InputHDMI4", "InputAV1",
    "Search", "Enter", "Backspace", "FindRemote",
  ];
  const KINDS: MacroStepKind[] = ["key", "text", "launchApp", "tuneChannel", "wait", "searchKeyword"];

  const draft = $derived(macros.draft);
  const apps = $derived(
    remote.appsFor === remote.selectedSerial ? remote.apps.filter((a) => a.kind !== "menu") : [],
  );
  const channels = $derived(remote.channelsFor === remote.selectedSerial ? remote.channels : []);
  const problem = $derived(draft ? macroProblem(draft) : null);
  let saving = $state(false);

  $effect(() => {
    if (remote.selectedSerial) {
      remote.loadApps();
      if (remote.selected?.isTv) remote.loadChannels();
    }
  });

  const keyLabel = (k: string) => t(`macros.keys.${k}` as TKey);
  const kindLabel = (k: MacroStepKind) => t(`macros.kinds.${k}` as TKey);

  function defaultStep(kind: MacroStepKind): MacroStep {
    switch (kind) {
      case "key":
        return { kind, key: "Select" };
      case "text":
        return { kind, text: "" };
      case "launchApp":
        return { kind, appId: "", appName: "" };
      case "tuneChannel":
        return { kind, channel: "" };
      case "wait":
        return { kind, ms: 1000 };
      case "searchKeyword":
        return { kind, keyword: "" };
    }
  }

  function addStep(e: Event & { currentTarget: HTMLSelectElement }) {
    const kind = e.currentTarget.value as MacroStepKind;
    e.currentTarget.value = "";
    if (!draft || !kind || draft.steps.length >= MACRO_LIMITS.maxSteps) return;
    draft.steps = [...draft.steps, defaultStep(kind)];
  }

  function move(i: number, delta: number) {
    if (draft) draft.steps = moveItem(draft.steps, i, delta);
  }

  function removeStep(i: number) {
    if (draft) draft.steps = draft.steps.filter((_, j) => j !== i);
  }

  function setApp(step: Extract<MacroStep, { kind: "launchApp" }>, appId: string) {
    step.appId = appId;
    step.appName = apps.find((a) => a.id === appId)?.name ?? "";
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!draft || problem || saving) return;
    saving = true;
    await macros.saveDraft($state.snapshot(draft));
    saving = false;
  }

  function autofocus(node: HTMLElement) {
    node.focus();
  }

  const inputClass =
    "w-full min-w-0 rounded-lg border border-zinc-700 bg-zinc-950 px-2.5 py-1.5 text-sm text-zinc-100 placeholder:text-zinc-600 focus:border-violet-500 focus:outline-none";
  const iconBtn =
    "flex size-7 shrink-0 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100 disabled:pointer-events-none disabled:opacity-30";
</script>

{#if draft}
  <form class="rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4" data-local-keys onsubmit={save}>
    <h3 class="mb-3 text-xs font-semibold tracking-wider text-zinc-400 uppercase">
      {draft.id ? t("macros.editorEdit") : t("macros.editorNew")}
    </h3>

    <div class="grid grid-cols-[minmax(0,1fr)_9rem] gap-3">
      <label class="block">
        <span class="mb-1 block text-xs text-zinc-400">{t("macros.name")}</span>
        <input
          use:autofocus
          class={inputClass}
          bind:value={draft.name}
          maxlength={MACRO_LIMITS.maxName}
          placeholder={t("macros.namePlaceholder")}
        />
      </label>
      <label class="block">
        <span class="mb-1 block truncate text-xs text-zinc-400" title={t("macros.delay")}>{t("macros.delay")}</span>
        <input
          class={inputClass}
          type="number"
          min="0"
          max={MACRO_LIMITS.maxDelay}
          step="100"
          bind:value={draft.delayMs}
          title={t("macros.delayHint")}
        />
      </label>
    </div>
    <p class="mt-1.5 text-xs text-zinc-500">{t("macros.delayHint")}</p>

    <h4 class="mt-4 mb-2 text-xs font-semibold text-zinc-300">
      {t("macros.stepsTitle")} <span class="font-normal text-zinc-500">({draft.steps.length}/{MACRO_LIMITS.maxSteps})</span>
    </h4>
    {#if draft.steps.length === 0}
      <p class="rounded-xl border border-dashed border-zinc-800 px-3 py-4 text-center text-xs text-zinc-500">{t("macros.noSteps")}</p>
    {:else}
      <ol class="space-y-1.5">
        {#each draft.steps as step, i (step)}
          {@const stepError = stepProblem(step)}
          {@const n = i + 1}
          <li
            class="rounded-xl border bg-zinc-950/60 p-2 {stepError ? 'border-red-500/50' : 'border-zinc-800'}"
            aria-label={t("macros.stepN", { n })}
          >
            <div class="flex items-center gap-2">
              <span class="w-5 shrink-0 text-right text-xs text-zinc-500 tabular-nums">{n}</span>
              <span class="w-20 shrink-0 truncate text-xs font-medium text-violet-300">{kindLabel(step.kind)}</span>
              <div class="min-w-0 flex-1">
                {#if step.kind === "key"}
                  <select class={inputClass} bind:value={step.key} aria-label={t("macros.stepN", { n })}>
                    {#each KEYS as k (k)}
                      <option value={k}>{keyLabel(k)}</option>
                    {/each}
                  </select>
                {:else if step.kind === "text"}
                  <input
                    class={inputClass}
                    bind:value={step.text}
                    maxlength={MACRO_LIMITS.maxText}
                    placeholder={t("macros.textPlaceholder")}
                    aria-label={t("macros.stepN", { n })}
                  />
                {:else if step.kind === "launchApp"}
                  <select
                    class={inputClass}
                    value={step.appId}
                    onchange={(e) => setApp(step, e.currentTarget.value)}
                    aria-label={t("macros.stepN", { n })}
                  >
                    <option value="" disabled>{apps.length ? t("macros.chooseApp") : t("macros.appsUnavailable")}</option>
                    {#if step.appId && !apps.some((a) => a.id === step.appId)}
                      <option value={step.appId}>{step.appName || step.appId}</option>
                    {/if}
                    {#each apps as a (a.id)}
                      <option value={a.id}>{a.name}</option>
                    {/each}
                  </select>
                {:else if step.kind === "tuneChannel"}
                  <input
                    class={inputClass}
                    bind:value={step.channel}
                    list="macro-channels"
                    inputmode="decimal"
                    maxlength="16"
                    placeholder={t("macros.channelPlaceholder")}
                    aria-label={t("macros.stepN", { n })}
                  />
                {:else if step.kind === "wait"}
                  <div class="flex items-center gap-1.5">
                    <input
                      class={inputClass}
                      type="number"
                      min={MACRO_LIMITS.minWait}
                      max={MACRO_LIMITS.maxWait}
                      step="100"
                      bind:value={step.ms}
                      aria-label={t("macros.stepN", { n })}
                    />
                    <span class="text-xs text-zinc-500">{t("macros.ms")}</span>
                  </div>
                {:else if step.kind === "searchKeyword"}
                  <input
                    class={inputClass}
                    bind:value={step.keyword}
                    maxlength="200"
                    placeholder={t("macros.keywordPlaceholder")}
                    aria-label={t("macros.stepN", { n })}
                  />
                {/if}
              </div>
              <div class="flex shrink-0">
                <button
                  type="button"
                  class={iconBtn}
                  title={t("macros.moveUp", { n })}
                  aria-label={t("macros.moveUp", { n })}
                  disabled={i === 0}
                  onclick={() => move(i, -1)}
                >
                  <Icon name="up" class="size-4" />
                </button>
                <button
                  type="button"
                  class={iconBtn}
                  title={t("macros.moveDown", { n })}
                  aria-label={t("macros.moveDown", { n })}
                  disabled={i === draft.steps.length - 1}
                  onclick={() => move(i, 1)}
                >
                  <Icon name="down" class="size-4" />
                </button>
                <button
                  type="button"
                  class="{iconBtn} hover:text-red-300"
                  title={t("macros.removeStep", { n })}
                  aria-label={t("macros.removeStep", { n })}
                  onclick={() => removeStep(i)}
                >
                  <Icon name="x" class="size-4" />
                </button>
              </div>
            </div>
            {#if stepError}
              <p class="mt-1 pl-7 text-xs text-red-300">{t(`macros.errors.${stepError}` as TKey)}</p>
            {/if}
          </li>
        {/each}
      </ol>
    {/if}
    <datalist id="macro-channels">
      {#each channels as c (c.number)}
        <option value={c.number}>{c.name}</option>
      {/each}
    </datalist>

    <select
      class="{inputClass} mt-2 w-auto"
      aria-label={t("macros.addStep")}
      disabled={draft.steps.length >= MACRO_LIMITS.maxSteps}
      onchange={addStep}
    >
      <option value="">{t("macros.addStep")}</option>
      {#each KINDS as k (k)}
        <option value={k}>{kindLabel(k)}</option>
      {/each}
    </select>

    <div class="mt-4 flex items-center justify-end gap-2 border-t border-zinc-800 pt-3">
      {#if problem}
        <p class="mr-auto text-xs text-amber-300" role="status">{t(`macros.errors.${problem}` as TKey)}</p>
      {/if}
      <button
        type="button"
        class="rounded-xl bg-zinc-800 px-3 py-2 text-sm font-medium text-zinc-200 hover:bg-zinc-700"
        onclick={() => macros.closeDraft()}>{t("macros.cancelEdit")}</button
      >
      <button
        type="submit"
        class="rounded-xl bg-violet-600 px-3 py-2 text-sm font-medium text-white hover:bg-violet-500 disabled:opacity-40"
        disabled={problem != null || saving}>{t("macros.save")}</button
      >
    </div>
  </form>
{/if}
