<script lang="ts">
  // [realtime] Real-time events via ECP-2: on/off switch (experimental), explanation, connection per device.
  import { t, tn, type TKey } from "../../i18n/index.svelte";
  import { realtime, realtimeSettings, updateRealtimeSettings } from "../../realtime.svelte";
  import SettingsSection from "./SettingsSection.svelte";
  import { displayNameFor } from "../../devices.svelte"; // [devices]

  const cfg = $derived(realtimeSettings());
  const list = $derived(
    [...realtime.states.values()]
      .map((s) => ({ ...s, name: displayNameFor(s.serial, s.name) })) // [devices]
      .sort((a, b) => a.name.localeCompare(b.name)),
  );

  const dot: Record<string, string> = {
    connected: "bg-success",
    connecting: "bg-warn-solid animate-pulse",
    fallback: "bg-surface-4",
  };
</script>

<SettingsSection
  title={t("realtime.title")}
  description={t("realtime.description")}
  icon="bolt"
  enabled={cfg.enabled}
  onEnabledChange={(v) => updateRealtimeSettings({ enabled: v })}
>
  <div class="space-y-3 text-sm">
    <p class="text-xs text-fg-muted">
      <span class="mr-1 rounded bg-warn/15 px-1.5 py-0.5 text-[10px] font-semibold tracking-wide text-warn-fg uppercase"
        >{t("realtime.experimental")}</span
      >
      {t("realtime.explanation")}
    </p>

    {#if cfg.enabled}
      <div>
        <span class="mb-1.5 block text-xs text-fg-muted">{t("realtime.devicesTitle")}</span>
        {#if list.length === 0}
          <p class="text-xs text-fg-subtle">{t("realtime.noDevices")}</p>
        {:else}
          <ul class="space-y-1.5" aria-live="polite">
            {#each list as s (s.serial)}
              <li class="flex items-center gap-2">
                <span class="size-2 shrink-0 rounded-full {dot[s.state] ?? 'bg-surface-4'}"></span>
                <span class="min-w-0 flex-1 truncate text-fg-soft">{s.name}</span>
                <span class="text-right text-xs text-fg-muted">
                  {t(`realtime.state.${s.state}` as TKey)}
                  {#if s.state !== "connected" && s.failures > 0}
                    <span class="block text-[11px] text-fg-subtle">{tn("realtime.failures", s.failures)}</span>
                  {/if}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
    <p class="text-xs text-fg-subtle">{t("realtime.docsHint")}</p>
  </div>
</SettingsSection>
