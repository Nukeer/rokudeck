<script lang="ts">
  import { remote } from "../stores.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n/index.svelte";

  let text = $state("");
  let sending = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!text || sending) return;
    sending = true;
    await remote.sendText(text);
    sending = false;
    text = "";
  }
</script>

<section class="rounded-2xl border border-line bg-surface-1/70 p-4">
  <div class="mb-2 flex items-center justify-between">
    <h3 class="text-xs font-semibold tracking-wider text-fg-muted uppercase">{t("textInput.title")}</h3>
    <label class="flex cursor-pointer items-center gap-2 text-xs text-fg-muted" title={t("textInput.typingModeHint")}>
      <Icon name="keyboard" class="size-4" />
      {t("textInput.typingMode")}
      <button
        type="button"
        role="switch"
        aria-checked={remote.typingMode}
        aria-label={t("textInput.typingMode")}
        class="relative h-5 w-9 rounded-full transition-colors {remote.typingMode ? 'bg-accent-strong' : 'bg-surface-3'}"
        onclick={(e) => {
          remote.typingMode = !remote.typingMode;
          (e.currentTarget as HTMLButtonElement).blur();
        }}
      >
        <span
          class="absolute top-0.5 left-0.5 size-4 rounded-full bg-white transition-transform {remote.typingMode
            ? 'translate-x-4'
            : ''}"
        ></span>
      </button>
    </label>
  </div>
  {#if remote.typingMode}
    <p class="rounded-lg bg-accent/10 px-3 py-2 text-xs text-accent-fg-strong">
      {t("textInput.typingActive")}
    </p>
  {:else}
    <form class="flex gap-2" onsubmit={submit}>
      <input
        bind:value={text}
        placeholder={t("textInput.placeholder")}
        class="min-w-0 flex-1 rounded-xl border border-line-strong bg-surface-0 px-3 py-2 text-sm text-fg placeholder:text-fg-faint focus:border-accent focus:outline-none"
        disabled={!remote.selected}
      />
      <button
        type="submit"
        class="flex items-center gap-1.5 rounded-xl bg-accent-strong px-3 text-sm font-medium text-on-accent hover:bg-accent disabled:opacity-40"
        disabled={!remote.selected || !text || sending}
      >
        <Icon name="send" class="size-4" />{t("textInput.send")}
      </button>
      <button
        type="button"
        class="flex items-center rounded-xl bg-surface-2 px-3 text-fg-secondary hover:bg-surface-3 disabled:opacity-40"
        title={t("textInput.eraseHint")}
        aria-label={t("textInput.erase")}
        disabled={!remote.selected}
        onclick={() => remote.press("Backspace")}
      >
        <Icon name="backspace" class="size-4" />
      </button>
    </form>
  {/if}
</section>
