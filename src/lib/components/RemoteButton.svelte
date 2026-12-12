<script lang="ts">
  import type { Snippet } from "svelte";
  import type { RokuKey } from "../api";
  import { remote } from "../stores.svelte";
  import Icon from "./Icon.svelte";

  let {
    key,
    label,
    icon,
    class: klass = "h-11",
    variant = "default",
    children,
  }: {
    key: RokuKey;
    label: string;
    icon?: string;
    class?: string;
    variant?: "default" | "accent" | "danger" | "ghost";
    children?: Snippet;
  } = $props();

  let flash = $state(false);

  $effect(() => {
    const p = remote.pressed;
    if (p && p.key === key && Date.now() - p.at < 500) {
      flash = true;
      const id = setTimeout(() => (flash = false), 180);
      return () => clearTimeout(id);
    }
  });

  const variants = {
    default: "bg-zinc-800 text-zinc-200 hover:bg-zinc-700",
    accent: "bg-violet-600 text-white hover:bg-violet-500",
    danger: "bg-zinc-800 text-red-400 hover:bg-red-500/20",
    ghost: "bg-transparent text-zinc-300 hover:bg-zinc-800",
  };
</script>

<button
  type="button"
  class="flex items-center justify-center gap-1.5 rounded-xl text-sm font-medium transition-all duration-100 select-none active:scale-95 disabled:pointer-events-none disabled:opacity-40 {variants[
    variant
  ]} {flash ? 'scale-95 ring-2 ring-violet-400/70 brightness-125' : ''} {klass}"
  title={label}
  aria-label={label}
  disabled={!remote.selected}
  onclick={() => remote.press(key)}
>
  {#if children}
    {@render children()}
  {:else if icon}
    <Icon name={icon} class="size-5" />
  {:else}
    {label}
  {/if}
</button>
