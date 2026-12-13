<script lang="ts">
  // Accessible on/off switch (role="switch"). Controlled: pass `checked` and react in `onchange`.
  let {
    checked,
    onchange,
    label,
    disabled = false,
    class: klass = "",
  }: {
    checked: boolean;
    onchange: (checked: boolean) => void;
    /** Accessible name (also the tooltip). */
    label: string;
    disabled?: boolean;
    class?: string;
  } = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  title={label}
  {disabled}
  class="relative h-5 w-9 shrink-0 rounded-full transition-colors focus-visible:ring-2 focus-visible:ring-violet-400/70 focus-visible:outline-none disabled:opacity-40 {checked
    ? 'bg-violet-600'
    : 'bg-zinc-700'} {klass}"
  onclick={() => onchange(!checked)}
>
  <span class="absolute top-0.5 left-0.5 size-4 rounded-full bg-white transition-transform {checked ? 'translate-x-4' : ''}"></span>
</button>
