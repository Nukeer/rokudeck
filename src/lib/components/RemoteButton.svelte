<script lang="ts">
  import type { Snippet } from "svelte";
  import type { RokuKey } from "../api";
  import { HOLD_KEYS, remote } from "../stores.svelte";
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
  /** Arrows, Rev/Fwd and volume repeat while held (key_down/key_up). */
  const hold = $derived(HOLD_KEYS.has(key));
  const held = $derived(remote.held.has(key));

  function onpointerdown(e: PointerEvent) {
    if (!hold || e.button !== 0) return;
    remote.holdStart(key);
  }

  function release() {
    if (hold) remote.holdEnd(key);
  }

  function onclick(e: MouseEvent) {
    // Hold keys are driven by pointer events; a click without a pointer (keyboard Enter/Space) is a single press.
    if (!hold || e.detail === 0) remote.press(key);
  }

  $effect(() => {
    const p = remote.pressed;
    if (p && p.key === key && Date.now() - p.at < 500) {
      flash = true;
      const id = setTimeout(() => (flash = false), 180);
      return () => clearTimeout(id);
    }
  });

  const variants = {
    default: "bg-surface-2 text-fg-soft hover:bg-surface-3",
    accent: "bg-accent-strong text-on-accent hover:bg-accent",
    danger: "bg-surface-2 text-danger-fg-muted hover:bg-danger/20",
    ghost: "bg-transparent text-fg-secondary hover:bg-surface-2",
  };
</script>

<button
  type="button"
  class="flex items-center justify-center gap-1.5 rounded-xl text-sm font-medium transition-all duration-100 select-none active:scale-95 disabled:pointer-events-none disabled:opacity-40 {variants[
    variant
  ]} {flash || held ? 'scale-95 ring-2 ring-accent-soft/70 brightness-125' : ''} {klass}"
  title={label}
  aria-label={label}
  disabled={!remote.selected}
  aria-pressed={hold ? held : undefined}
  {onclick}
  {onpointerdown}
  onpointerup={release}
  onpointercancel={release}
  onpointerleave={release}
  oncontextmenu={(e) => hold && e.preventDefault()}
>
  {#if children}
    {@render children()}
  {:else if icon}
    <Icon name={icon} class="size-5" />
  {:else}
    {label}
  {/if}
</button>
