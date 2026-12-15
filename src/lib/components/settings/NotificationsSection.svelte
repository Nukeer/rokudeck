<script lang="ts">
  // [notifications] Windows notifications: global switch, one switch per kind (schedules: also
  // "when it succeeds"), test button.
  import * as api from "../../api";
  import { t, type TKey } from "../../i18n/index.svelte";
  import {
    NOTIFICATION_KINDS,
    notificationsSettings,
    updateNotificationsSettings,
    type NotificationKind,
  } from "../../notifications";
  import Icon from "../Icon.svelte";
  import Toggle from "../Toggle.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const cfg = $derived(notificationsSettings());
  let sending = $state(false);
  let result = $state<{ ok: true } | { ok: false; error: string } | null>(null);

  const label = (k: NotificationKind) => t(`notifications.kinds.${k}` as TKey);
  const hint = (k: NotificationKind) => t(`notifications.kinds.${k}Hint` as TKey);

  async function sendTest() {
    sending = true;
    result = null;
    try {
      await api.sendTestNotification();
      result = { ok: true };
    } catch (e) {
      result = { ok: false, error: e instanceof Error ? e.message : String(e) };
    } finally {
      sending = false;
    }
  }
</script>

<SettingsSection
  title={t("notifications.title")}
  description={t("notifications.description")}
  icon="bell"
  enabled={cfg.enabled}
  onEnabledChange={(v) => updateNotificationsSettings({ enabled: v })}
>
  <div class="space-y-3 text-sm">
    <div>
      <span class="mb-1.5 block text-xs text-zinc-400">{t("notifications.kindsTitle")}</span>
      <ul class="space-y-2.5">
        {#each NOTIFICATION_KINDS as kind (kind)}
          <li class="flex items-center justify-between gap-3">
            <div class="min-w-0">
              <span class="text-zinc-200">{label(kind)}</span>
              <p class="text-xs text-zinc-500">{hint(kind)}</p>
            </div>
            <Toggle
              checked={cfg.kinds[kind]}
              label={label(kind)}
              onchange={(v) => updateNotificationsSettings({ kinds: { [kind]: v } })}
            />
          </li>
          {#if kind === "scheduleRan" && cfg.kinds.scheduleRan}
            <li class="flex items-center justify-between gap-3 border-l border-zinc-800 pl-3">
              <span class="text-xs text-zinc-300">{t("notifications.scheduleRanSuccess")}</span>
              <Toggle
                checked={cfg.scheduleRanSuccess}
                label={t("notifications.scheduleRanSuccess")}
                onchange={(v) => updateNotificationsSettings({ scheduleRanSuccess: v })}
              />
            </li>
          {/if}
        {/each}
      </ul>
    </div>

    <div class="flex flex-wrap items-center gap-3">
      <button
        class="inline-flex items-center gap-2 rounded-xl border border-zinc-700 px-3 py-1.5 text-sm text-zinc-200 hover:bg-zinc-800 disabled:opacity-50"
        disabled={sending}
        onclick={sendTest}
      >
        <Icon name="bell" class="size-4" />{sending ? t("notifications.testSending") : t("notifications.test")}
      </button>
      <p aria-live="polite" class="text-xs">
        {#if result?.ok}
          <span class="text-emerald-400">{t("notifications.testSent")}</span>
        {:else if result}
          <span class="text-red-300">{t("notifications.testFailed", { error: result.error })}</span>
        {/if}
      </p>
    </div>
    <p class="text-xs text-zinc-500">{t("notifications.clickHint")}</p>
    <p class="text-xs text-zinc-500">{t("notifications.devIdentityNote")}</p>
  </div>
</SettingsSection>
