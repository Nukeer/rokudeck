<script lang="ts">
  import { toasts } from "../stores.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n/index.svelte";
</script>

<div class="pointer-events-none fixed right-4 bottom-4 z-50 flex w-80 flex-col gap-2" aria-live="polite">
  {#each toasts.items as toast (toast.id)}
    <div
      class="pointer-events-auto flex items-start gap-2 rounded-xl border px-3 py-2.5 text-sm shadow-xl backdrop-blur {toast.kind ===
      'error'
        ? 'border-red-500/30 bg-red-950/90 text-red-100'
        : 'border-zinc-700 bg-zinc-900/95 text-zinc-100'}"
    >
      <Icon name={toast.kind === "error" ? "warn" : "send"} class="mt-0.5 size-4 shrink-0" />
      <span class="flex-1">{toast.message}</span>
      <button class="text-zinc-400 hover:text-zinc-100" aria-label={t("common.close")} onclick={() => toasts.dismiss(toast.id)}>
        <Icon name="x" class="size-4" />
      </button>
    </div>
  {/each}
</div>
