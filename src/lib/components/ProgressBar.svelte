<script lang="ts">
  let { value, max, live = false, class: klass = "h-1.5" }: { value: number | null; max: number | null; live?: boolean; class?: string } =
    $props();
  const pct = $derived(
    live ? 100 : value != null && max != null && max > 0 ? Math.min(100, Math.max(0, (value / max) * 100)) : 0,
  );
</script>

<div class="{klass} w-full overflow-hidden rounded-full bg-zinc-800">
  <div
    class="h-full rounded-full transition-[width] duration-300 ease-linear {live ? 'bg-red-500/70' : 'bg-violet-500'}"
    style="width: {pct}%"
  ></div>
</div>
