<script lang="ts">
  import { toasts } from "../stores.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n/index.svelte";
</script>

<div class="pointer-events-none fixed right-4 bottom-4 z-50 flex w-80 flex-col gap-2" aria-live="polite">
  {#each toasts.items as toast (toast.id)}
    <div
      role={toast.kind === "error" ? "alert" : undefined}
      class="pointer-events-auto flex items-start gap-2 rounded-xl border px-3 py-2.5 text-sm shadow-xl backdrop-blur {toast.kind ===
      'error'
        ? 'border-danger/30 bg-danger-deep/90 text-danger-fg-strongest'
        : 'border-line-strong bg-surface-1/95 text-fg'}"
    >
      <Icon name={toast.kind === "error" ? "warn" : "send"} class="mt-0.5 size-4 shrink-0" />
      <span class="flex-1">{toast.message}</span>
      <button class="-m-1 flex size-6 shrink-0 items-center justify-center rounded-md text-fg-muted hover:text-fg" aria-label={t("common.close")} onclick={() => toasts.dismiss(toast.id)}>
        <Icon name="x" class="size-4" />
      </button>
    </div>
  {/each}
</div>
