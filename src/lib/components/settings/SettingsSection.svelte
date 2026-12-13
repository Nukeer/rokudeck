<script lang="ts">
  // Card used by every section of the Settings panel, for a consistent look:
  //   <SettingsSection title={t("sleepTimer.title")} description={t("sleepTimer.description")}
  //     enabled={settings.value.sleepTimer?.enabled ?? false}
  //     onEnabledChange={(v) => updateSettings({ sleepTimer: { enabled: v } })}>
  //     ...controls (dimmed and inert while disabled)...
  //   </SettingsSection>
  // Omit `enabled` for sections without an on/off switch (e.g. Language).
  import type { Snippet } from "svelte";
  import Toggle from "../Toggle.svelte";
  import Icon from "../Icon.svelte";

  let {
    title,
    description,
    icon,
    enabled,
    onEnabledChange,
    children,
  }: {
    title: string;
    description?: string;
    /** Name from Icon.svelte. */
    icon?: string;
    /** When defined, shows an on/off toggle in the header. */
    enabled?: boolean;
    onEnabledChange?: (enabled: boolean) => void;
    children?: Snippet;
  } = $props();

  const hasToggle = $derived(enabled !== undefined);
  const active = $derived(!hasToggle || enabled === true);
</script>

<section class="rounded-2xl border border-zinc-800 bg-zinc-900/70 p-4">
  <div class="flex items-start gap-3">
    {#if icon}
      <span class="mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-lg bg-zinc-800 text-violet-300">
        <Icon name={icon} class="size-4" />
      </span>
    {/if}
    <div class="min-w-0 flex-1">
      <h3 class="text-sm font-semibold text-zinc-100">{title}</h3>
      {#if description}<p class="mt-0.5 text-xs text-zinc-500">{description}</p>{/if}
    </div>
    {#if hasToggle}
      <Toggle checked={enabled === true} label={title} onchange={(v) => onEnabledChange?.(v)} class="mt-0.5" />
    {/if}
  </div>
  {#if children}
    <div class="mt-3 transition-opacity {active ? '' : 'pointer-events-none opacity-40'}" inert={!active}>
      {@render children()}
    </div>
  {/if}
</section>
