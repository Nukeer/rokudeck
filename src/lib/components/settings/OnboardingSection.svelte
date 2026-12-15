<script lang="ts">
  // [onboarding] Reopens the first-run setup guide.
  import { t } from "../../i18n/index.svelte";
  import { onboarding } from "../../onboarding.svelte";
  import SettingsSection from "./SettingsSection.svelte";
</script>

<SettingsSection title={t("onboarding.reopenTitle")} description={t("onboarding.reopenDescription")} icon="help">
  <button
    class="rounded-xl border border-line-strong px-3 py-1.5 text-sm text-fg-soft hover:border-accent hover:text-fg-strong"
    onclick={() => onboarding.show(0)}
  >
    {t("onboarding.reopenButton")}
  </button>
</SettingsSection>
