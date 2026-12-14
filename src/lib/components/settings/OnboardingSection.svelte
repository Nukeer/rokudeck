<script lang="ts">
  // [onboarding] Reopens the first-run setup guide.
  import { t } from "../../i18n/index.svelte";
  import { onboarding } from "../../onboarding.svelte";
  import SettingsSection from "./SettingsSection.svelte";
</script>

<SettingsSection title={t("onboarding.reopenTitle")} description={t("onboarding.reopenDescription")} icon="help">
  <button
    class="rounded-xl border border-zinc-700 px-3 py-1.5 text-sm text-zinc-200 hover:border-violet-500 hover:text-white"
    onclick={() => onboarding.show(0)}
  >
    {t("onboarding.reopenButton")}
  </button>
</SettingsSection>
