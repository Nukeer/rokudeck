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
    connected: "bg-emerald-500",
    connecting: "bg-amber-400 animate-pulse",
    fallback: "bg-zinc-500",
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
    <p class="text-xs text-zinc-400">
      <span class="mr-1 rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold tracking-wide text-amber-300 uppercase"
        >{t("realtime.experimental")}</span
      >
      {t("realtime.explanation")}
    </p>

    {#if cfg.enabled}
      <div>
        <span class="mb-1.5 block text-xs text-zinc-400">{t("realtime.devicesTitle")}</span>
        {#if list.length === 0}
          <p class="text-xs text-zinc-500">{t("realtime.noDevices")}</p>
        {:else}
          <ul class="space-y-1.5" aria-live="polite">
            {#each list as s (s.serial)}
              <li class="flex items-center gap-2">
                <span class="size-2 shrink-0 rounded-full {dot[s.state] ?? 'bg-zinc-500'}"></span>
                <span class="min-w-0 flex-1 truncate text-zinc-200">{s.name}</span>
                <span class="text-right text-xs text-zinc-400">
                  {t(`realtime.state.${s.state}` as TKey)}
                  {#if s.state !== "connected" && s.failures > 0}
                    <span class="block text-[11px] text-zinc-500">{tn("realtime.failures", s.failures)}</span>
                  {/if}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}
    <p class="text-xs text-zinc-500">{t("realtime.docsHint")}</p>
  </div>
</SettingsSection>
