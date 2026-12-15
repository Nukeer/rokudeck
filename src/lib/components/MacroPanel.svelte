<script lang="ts">
  // [macros] "Macros" tab: list of macros (run on the selected TV, progress, cancel, edit, delete),
  // "New macro" and "Record". The editor replaces the list while a draft is open.
  import type { Macro } from "../api";
  import { macroRecorder } from "../macroRecorder.svelte";
  import { macros } from "../macros.svelte";
  import { MACRO_LIMITS } from "../macro-steps";
  import { remote } from "../stores.svelte";
  import { t, tn } from "../i18n/index.svelte";
  import Icon from "./Icon.svelte";
  import { displayName } from "../devices.svelte"; // [devices]
  import MacroEditor from "./MacroEditor.svelte";

  const items = $derived(macros.items);
  const serial = $derived(remote.selected?.serial ?? null);
  const run = $derived(serial ? (macros.runs.get(serial) ?? null) : null);
  let confirmDelete = $state<string | null>(null);

  function focusOnMount(node: HTMLElement) {
    node.focus();
  }

  function summary(m: Macro): string {
    return tn("macros.steps", m.steps.length);
  }

  const btn =
    "flex items-center gap-1.5 rounded-xl px-3 py-2 text-sm font-medium transition-colors disabled:pointer-events-none disabled:opacity-40";
  const solidBtn =
    "flex size-8 shrink-0 items-center justify-center rounded-lg disabled:pointer-events-none disabled:opacity-40";
  const iconBtn =
    "flex size-8 shrink-0 items-center justify-center rounded-lg text-fg-muted hover:bg-surface-2 hover:text-fg disabled:pointer-events-none disabled:opacity-40";
</script>

{#if macros.draft}
  <MacroEditor />
{:else}
  <section class="rounded-2xl border border-line bg-surface-1/70 p-4">
    <div class="mb-3 flex flex-wrap items-start gap-2">
      <div class="min-w-0 flex-1">
        <h3 class="text-xs font-semibold tracking-wider text-fg-muted uppercase">{t("macros.title")}</h3>
        <p class="mt-1 text-xs text-fg-subtle">{t("macros.description")}</p>
      </div>
      <div class="flex shrink-0 gap-2">
        <button
          class="{btn} bg-surface-2 text-fg-soft hover:bg-surface-3"
          disabled={items.length >= MACRO_LIMITS.maxMacros}
          title={items.length >= MACRO_LIMITS.maxMacros ? t("macros.maxMacros", { max: MACRO_LIMITS.maxMacros }) : undefined}
          onclick={() => macros.newDraft()}
        >
          <Icon name="plus" class="size-4" />{t("macros.newMacro")}
        </button>
        <button
          class="{btn} bg-danger-strong/90 text-on-accent hover:bg-danger"
          disabled={macroRecorder.recording || !remote.selected || items.length >= MACRO_LIMITS.maxMacros}
          title={t("macros.recordTitle")}
          onclick={() => macros.startRecording()}
        >
          <Icon name="record" class="size-4" />{t("macros.record")}
        </button>
      </div>
    </div>

    {#if macroRecorder.recording}
      <p class="mb-3 rounded-xl border border-danger/30 bg-danger/10 px-3 py-2 text-xs text-danger-fg-strong">
        {t("macros.recordingHint")}
      </p>
    {/if}

    {#if items.length === 0}
      <p class="rounded-xl border border-dashed border-line px-4 py-6 text-center text-sm text-fg-subtle">{t("macros.empty")}</p>
    {:else}
      <ul class="space-y-2">
        {#each items as m, i (m.id || `idx-${i}`)}
          {@const mine = run?.macroId === m.id}
          <li class="rounded-xl border border-line bg-surface-0/60 p-2.5">
            <div class="flex items-center gap-2">
              {#if mine}
                <button
                  class="{solidBtn} bg-surface-2 text-danger-fg hover:bg-surface-3 hover:text-danger-fg-strong"
                  title={t("macros.cancelRun")}
                  aria-label={t("macros.cancelRun")}
                  onclick={() => serial && macros.cancel(serial)}
                >
                  <Icon name="x" class="size-4" />
                </button>
              {:else}
                <button
                  class="{solidBtn} bg-accent-strong text-on-accent hover:bg-accent"
                  title={remote.selected ? t("macros.runOn", { device: displayName(remote.selected) }) : t("macros.noDevice")}
                  aria-label={remote.selected ? t("macros.runOn", { device: displayName(remote.selected) }) : t("macros.noDevice")}
                  disabled={!remote.selected || run != null || macroRecorder.recording}
                  onclick={() => macros.run(m.id)}
                >
                  <Icon name="play" class="size-4" />
                </button>
              {/if}
              <div class="min-w-0 flex-1">
                <p class="truncate text-sm font-medium text-fg">{m.name}</p>
                <p class="truncate text-xs text-fg-subtle">
                  {#if mine && run}
                    {run.step > 0 ? t("macros.progress", { step: run.step, total: run.total }) : t("macros.starting")}
                  {:else}
                    {summary(m)}
                  {/if}
                </p>
              </div>
              <button
                class={iconBtn}
                title={t("macros.edit")}
                aria-label="{t('macros.edit')}: {m.name}"
                disabled={macroRecorder.recording}
                onclick={() => macros.edit(m)}
              >
                <Icon name="pencil" class="size-4" />
              </button>
              {#if confirmDelete === m.id}
                <button
                  use:focusOnMount
                  class="shrink-0 rounded-lg bg-danger-strong px-2 py-1.5 text-xs font-medium text-on-accent hover:bg-danger"
                  onclick={() => {
                    confirmDelete = null;
                    void macros.remove(m.id);
                  }}
                  onblur={() => (confirmDelete = null)}>{t("macros.confirmDelete")}</button
                >
              {:else}
                <button
                  class="{iconBtn} hover:text-danger-fg"
                  title={t("macros.delete")}
                  aria-label="{t('macros.delete')}: {m.name}"
                  disabled={mine}
                  onclick={() => (confirmDelete = m.id)}
                >
                  <Icon name="trash" class="size-4" />
                </button>
              {/if}
            </div>
            {#if mine && run}
              <div
                class="mt-2 h-1 overflow-hidden rounded-full bg-surface-2"
                role="progressbar"
                aria-valuemin={0}
                aria-valuemax={run.total}
                aria-valuenow={run.step}
                aria-label={m.name}
              >
                <div
                  class="h-full rounded-full bg-accent transition-[width] duration-300"
                  style="width: {run.total > 0 ? Math.round((run.step / run.total) * 100) : 0}%"
                ></div>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <!-- [a11y] Macro progress is announced to screen readers. -->
    <p class="sr-only" aria-live="polite">
      {#if run}{run.step > 0 ? t("macros.progress", { step: run.step, total: run.total }) : t("macros.starting")}{/if}
    </p>
  </section>
{/if}
