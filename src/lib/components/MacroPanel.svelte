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
    "flex size-8 shrink-0 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100 disabled:pointer-events-none disabled:opacity-40";
</script>

{#if macros.draft}
  <MacroEditor />
{:else}
  <section class="rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4">
    <div class="mb-3 flex flex-wrap items-start gap-2">
      <div class="min-w-0 flex-1">
        <h3 class="text-xs font-semibold tracking-wider text-zinc-400 uppercase">{t("macros.title")}</h3>
        <p class="mt-1 text-xs text-zinc-500">{t("macros.description")}</p>
      </div>
      <div class="flex shrink-0 gap-2">
        <button
          class="{btn} bg-zinc-800 text-zinc-200 hover:bg-zinc-700"
          disabled={items.length >= MACRO_LIMITS.maxMacros}
          title={items.length >= MACRO_LIMITS.maxMacros ? t("macros.maxMacros", { max: MACRO_LIMITS.maxMacros }) : undefined}
          onclick={() => macros.newDraft()}
        >
          <Icon name="plus" class="size-4" />{t("macros.newMacro")}
        </button>
        <button
          class="{btn} bg-red-600/90 text-white hover:bg-red-500"
          disabled={macroRecorder.recording || !remote.selected || items.length >= MACRO_LIMITS.maxMacros}
          title={t("macros.recordTitle")}
          onclick={() => macros.startRecording()}
        >
          <Icon name="record" class="size-4" />{t("macros.record")}
        </button>
      </div>
    </div>

    {#if macroRecorder.recording}
      <p class="mb-3 rounded-xl border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-200">
        {t("macros.recordingHint")}
      </p>
    {/if}

    {#if items.length === 0}
      <p class="rounded-xl border border-dashed border-zinc-800 px-4 py-6 text-center text-sm text-zinc-500">{t("macros.empty")}</p>
    {:else}
      <ul class="space-y-2">
        {#each items as m (m.id)}
          {@const mine = run?.macroId === m.id}
          <li class="rounded-xl border border-zinc-800 bg-zinc-950/60 p-2.5">
            <div class="flex items-center gap-2">
              {#if mine}
                <button
                  class="{solidBtn} bg-zinc-800 text-red-300 hover:bg-zinc-700 hover:text-red-200"
                  title={t("macros.cancelRun")}
                  aria-label={t("macros.cancelRun")}
                  onclick={() => serial && macros.cancel(serial)}
                >
                  <Icon name="x" class="size-4" />
                </button>
              {:else}
                <button
                  class="{solidBtn} bg-violet-600 text-white hover:bg-violet-500"
                  title={remote.selected ? t("macros.runOn", { device: displayName(remote.selected) }) : t("macros.noDevice")}
                  aria-label={remote.selected ? t("macros.runOn", { device: displayName(remote.selected) }) : t("macros.noDevice")}
                  disabled={!remote.selected || run != null || macroRecorder.recording}
                  onclick={() => macros.run(m.id)}
                >
                  <Icon name="play" class="size-4" />
                </button>
              {/if}
              <div class="min-w-0 flex-1">
                <p class="truncate text-sm font-medium text-zinc-100">{m.name}</p>
                <p class="truncate text-xs text-zinc-500">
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
                  class="shrink-0 rounded-lg bg-red-600 px-2 py-1.5 text-xs font-medium text-white hover:bg-red-500"
                  onclick={() => {
                    confirmDelete = null;
                    void macros.remove(m.id);
                  }}
                  onblur={() => (confirmDelete = null)}>{t("macros.confirmDelete")}</button
                >
              {:else}
                <button
                  class="{iconBtn} hover:text-red-300"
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
                class="mt-2 h-1 overflow-hidden rounded-full bg-zinc-800"
                role="progressbar"
                aria-valuemin={0}
                aria-valuemax={run.total}
                aria-valuenow={run.step}
                aria-label={m.name}
              >
                <div
                  class="h-full rounded-full bg-violet-500 transition-[width] duration-300"
                  style="width: {run.total > 0 ? Math.round((run.step / run.total) * 100) : 0}%"
                ></div>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}
