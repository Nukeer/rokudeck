<script lang="ts">
  let { value, max, live = false, class: klass = "h-1.5" }: { value: number | null; max: number | null; live?: boolean; class?: string } =
    $props();
  const pct = $derived(
    live ? 100 : value != null && max != null && max > 0 ? Math.min(100, Math.max(0, (value / max) * 100)) : 0,
  );
</script>

<!-- [a11y] Decorative: the elapsed/remaining times next to it carry the information. -->
<div class="{klass} w-full overflow-hidden rounded-full bg-surface-2" aria-hidden="true">
  <div
    class="h-full rounded-full transition-[width] duration-300 ease-linear {live ? 'bg-danger/70' : 'bg-accent'}"
    style="width: {pct}%"
  ></div>
</div>
