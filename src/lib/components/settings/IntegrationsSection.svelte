<script lang="ts">
  // [integrations] Two cards: local HTTP API (token, port, LAN access) and MQTT (broker, topics,
  // Home Assistant discovery). Each with on/off switch, status pill and docs link.
  import * as api from "../../api";
  import { t, type TKey } from "../../i18n/index.svelte";
  import {
    INTEGRATIONS_DOCS_URL,
    integrationsStatus,
    localApiSettings,
    maskToken,
    mqttSettings,
    updateLocalApiSettings,
    updateMqttSettings,
    validApiPort,
    validBaseTopic,
    validMqttHost,
    validMqttPort,
    type MqttSettings,
  } from "../../integrations.svelte";
  import { settings } from "../../settings.svelte";
  import Icon from "../Icon.svelte";
  import Toggle from "../Toggle.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const apiCfg = $derived(localApiSettings());
  const mqttCfg = $derived(mqttSettings());
  const status = $derived(integrationsStatus.value);

  $effect(() => integrationsStatus.init());

  const field =
    "rounded-xl border border-line-strong bg-surface-0 px-3 py-1.5 text-sm text-fg placeholder:text-fg-faint focus:border-accent focus:outline-none";
  const input = `w-full ${field}`;
  const btn =
    "inline-flex items-center gap-2 rounded-xl border border-line-strong px-3 py-1.5 text-sm text-fg-soft hover:bg-surface-2 disabled:opacity-50";

  // --- Local API ---
  let apiError = $state<string | null>(null);
  let showToken = $state(false);
  let tokenMsg = $state<string | null>(null);
  let docsMsg = $state<string | null>(null);

  function savePort(raw: string) {
    const n = Number(raw);
    if (!validApiPort(n)) {
      apiError = t("integrations.invalidApiPort");
      return;
    }
    apiError = null;
    void updateLocalApiSettings({ port: n });
  }

  async function copy(text: string, done: (msg: string) => void) {
    try {
      await navigator.clipboard.writeText(text);
      done(t("integrations.copied"));
    } catch {
      done(t("integrations.copyFailed"));
    }
  }

  async function regenerate() {
    tokenMsg = null;
    try {
      const next = await api.regenerateLocalApiToken();
      settings.value = next;
      tokenMsg = t("integrations.regenerated");
    } catch (e) {
      tokenMsg = e instanceof Error ? e.message : String(e);
    }
  }

  // --- MQTT ---
  let mqttError = $state<string | null>(null);
  let testing = $state(false);
  let testResult = $state<{ ok: true } | { ok: false; error: string } | null>(null);

  function saveMqtt<K extends keyof MqttSettings>(key: K, value: MqttSettings[K]) {
    if (key === "host" && !validMqttHost(String(value))) {
      mqttError = t("integrations.invalidHost");
      return;
    }
    if (key === "port" && !validMqttPort(Number(value))) {
      mqttError = t("integrations.invalidMqttPort");
      return;
    }
    if (key === "baseTopic" && !validBaseTopic(String(value))) {
      mqttError = t("integrations.invalidTopic");
      return;
    }
    mqttError = null;
    testResult = null;
    void updateMqttSettings({ [key]: key === "host" ? String(value).trim() : value } as Partial<MqttSettings>);
  }

  function enableMqtt(v: boolean) {
    if (v && !mqttCfg.host.trim()) {
      mqttError = t("integrations.hostRequired");
      return;
    }
    mqttError = null;
    void updateMqttSettings({ enabled: v });
  }

  async function testMqtt() {
    testing = true;
    testResult = null;
    try {
      await api.testMqttConnection();
      testResult = { ok: true };
    } catch (e) {
      testResult = { ok: false, error: e instanceof Error ? e.message : String(e) };
    } finally {
      testing = false;
    }
  }

  const pillClass: Record<api.ServiceState, string> = {
    off: "bg-surface-2 text-fg-muted",
    starting: "bg-warn-deep/60 text-warn-fg",
    running: "bg-success-deep/60 text-success-fg-strong",
    error: "bg-danger-deep/60 text-danger-fg",
  };
</script>

{#snippet pill(kind: "api" | "mqtt", s: api.ServiceStatus)}
  <div class="flex flex-wrap items-center gap-2 text-xs" aria-live="polite">
    <span class="rounded-full px-2 py-0.5 font-medium {pillClass[s.state]}">
      {t(`integrations.status.${kind}.${s.state}` as TKey)}
    </span>
    {#if s.address && s.state !== "off"}<span class="font-mono text-fg-muted">{s.address}</span>{/if}
    {#if s.error}<span class="text-danger-fg">{s.error}</span>{/if}
  </div>
{/snippet}

{#snippet docsLink()}
  <div class="flex flex-wrap items-center gap-2 text-xs text-fg-subtle">
    <Icon name="fileText" class="size-3.5" />
    <span>{t("integrations.docs")}</span>
    <code class="text-fg-muted">docs/api.md</code>
    <button
      class="rounded-lg px-1.5 py-0.5 text-accent-fg hover:bg-surface-2"
      onclick={() => copy(INTEGRATIONS_DOCS_URL, (m) => (docsMsg = m))}
    >
      {t("integrations.copyDocsLink")}
    </button>
    {#if docsMsg}<span class="text-fg-muted">{docsMsg}</span>{/if}
  </div>
{/snippet}

<SettingsSection
  title={t("integrations.apiTitle")}
  description={t("integrations.apiDescription")}
  icon="link"
  enabled={apiCfg.enabled}
  onEnabledChange={(v) => updateLocalApiSettings({ enabled: v })}
>
  <div class="space-y-3 text-sm">
    {@render pill("api", status.localApi)}

    <label class="flex items-center justify-between gap-3">
      <span class="text-fg-soft">{t("integrations.port")}</span>
      <input
        type="number"
        min="1024"
        max="65535"
        class="{field} w-28"
        value={apiCfg.port}
        onchange={(e) => savePort(e.currentTarget.value)}
      />
    </label>

    <div class="flex items-center justify-between gap-3">
      <div class="min-w-0">
        <span class="text-fg-soft">{t("integrations.bindLan")}</span>
        <p class="text-xs text-fg-subtle">{t("integrations.bindLanHint")}</p>
      </div>
      <Toggle
        checked={apiCfg.bindLan}
        label={t("integrations.bindLan")}
        onchange={(v) => updateLocalApiSettings({ bindLan: v })}
      />
    </div>
    {#if apiCfg.bindLan}
      <p class="flex items-start gap-2 rounded-xl border border-warn-line/60 bg-warn-deep/30 px-3 py-2 text-xs text-warn-fg-strong" role="alert">
        <Icon name="warn" class="mt-px size-3.5 shrink-0" />{t("integrations.bindLanWarning")}
      </p>
    {/if}

    <div>
      <span class="mb-1.5 block text-xs text-fg-muted">{t("integrations.token")}</span>
      {#if apiCfg.token}
        <div class="flex flex-wrap items-center gap-2">
          <code class="min-w-0 flex-1 truncate rounded-xl border border-line bg-surface-0 px-3 py-1.5 font-mono text-xs text-fg-secondary">
            {showToken ? apiCfg.token : maskToken(apiCfg.token)}
          </code>
          <button class={btn} onclick={() => (showToken = !showToken)}>
            {showToken ? t("integrations.hideToken") : t("integrations.showToken")}
          </button>
          <button class={btn} onclick={() => copy(apiCfg.token, (m) => (tokenMsg = m))}>{t("integrations.copy")}</button>
          <button class={btn} onclick={regenerate}>
            <Icon name="refresh" class="size-4" />{t("integrations.regenerate")}
          </button>
        </div>
      {:else}
        <p class="text-xs text-fg-subtle">{t("integrations.tokenPending")}</p>
      {/if}
      {#if tokenMsg}<p class="mt-1 text-xs text-fg-muted" aria-live="polite">{tokenMsg}</p>{/if}
    </div>

    {#if apiError}<p class="text-xs text-danger-fg" role="alert">{apiError}</p>{/if}
    <p class="flex items-start gap-2 rounded-xl bg-surface-0/60 px-3 py-2 text-xs text-fg-muted">
      <Icon name="shield" class="mt-px size-3.5 shrink-0 text-success-fg" />{t("integrations.apiSecurityNote")}
    </p>
    {@render docsLink()}
  </div>
</SettingsSection>

<SettingsSection
  title={t("integrations.mqttTitle")}
  description={t("integrations.mqttDescription")}
  icon="wifi"
>
  <!-- No header switch: the broker fields must stay editable before turning MQTT on. -->
  <div class="space-y-3 text-sm">
    <div class="flex items-center justify-between gap-3">
      <span class="text-fg-soft">{t("integrations.mqttEnable")}</span>
      <Toggle checked={mqttCfg.enabled} label={t("integrations.mqttEnable")} onchange={enableMqtt} />
    </div>
    {@render pill("mqtt", status.mqtt)}

    <div class="grid grid-cols-[1fr_7rem] gap-2">
      <label class="block">
        <span class="mb-1 block text-xs text-fg-muted">{t("integrations.host")}</span>
        <input
          class={input}
          placeholder="192.168.1.10"
          spellcheck="false"
          autocomplete="off"
          value={mqttCfg.host}
          onchange={(e) => saveMqtt("host", e.currentTarget.value)}
        />
      </label>
      <label class="block">
        <span class="mb-1 block text-xs text-fg-muted">{t("integrations.port")}</span>
        <input
          type="number"
          min="1"
          max="65535"
          class={input}
          value={mqttCfg.port}
          onchange={(e) => saveMqtt("port", Number(e.currentTarget.value))}
        />
      </label>
    </div>
    <div class="grid grid-cols-2 gap-2">
      <label class="block">
        <span class="mb-1 block text-xs text-fg-muted">{t("integrations.username")}</span>
        <input
          class={input}
          autocomplete="off"
          spellcheck="false"
          value={mqttCfg.username}
          onchange={(e) => saveMqtt("username", e.currentTarget.value)}
        />
      </label>
      <label class="block">
        <span class="mb-1 block text-xs text-fg-muted">{t("integrations.password")}</span>
        <input
          type="password"
          class={input}
          autocomplete="new-password"
          value={mqttCfg.password}
          onchange={(e) => saveMqtt("password", e.currentTarget.value)}
        />
      </label>
    </div>
    <p class="text-xs text-fg-subtle">{t("integrations.passwordNote")}</p>

    <div class="flex items-center justify-between gap-3">
      <span class="text-fg-soft">{t("integrations.tls")}</span>
      <Toggle checked={mqttCfg.tls} label={t("integrations.tls")} onchange={(v) => saveMqtt("tls", v)} />
    </div>

    <label class="block">
      <span class="mb-1 block text-xs text-fg-muted">{t("integrations.baseTopic")}</span>
      <input
        class="{input} font-mono"
        spellcheck="false"
        value={mqttCfg.baseTopic}
        onchange={(e) => saveMqtt("baseTopic", e.currentTarget.value)}
      />
      <span class="mt-1 block text-xs text-fg-subtle">{t("integrations.topicsHint", { base: mqttCfg.baseTopic })}</span>
    </label>

    <div class="flex items-center justify-between gap-3">
      <div class="min-w-0">
        <span class="text-fg-soft">{t("integrations.haDiscovery")}</span>
        <p class="text-xs text-fg-subtle">{t("integrations.haDiscoveryHint")}</p>
      </div>
      <Toggle
        checked={mqttCfg.haDiscovery}
        label={t("integrations.haDiscovery")}
        onchange={(v) => saveMqtt("haDiscovery", v)}
      />
    </div>

    {#if mqttError}<p class="text-xs text-danger-fg" role="alert">{mqttError}</p>{/if}

    <div class="flex flex-wrap items-center gap-3">
      <button class={btn} disabled={testing || !mqttCfg.host.trim()} onclick={testMqtt}>
        <Icon name="signal" class="size-4" />{testing ? t("integrations.testing") : t("integrations.test")}
      </button>
      <p aria-live="polite" class="text-xs">
        {#if testResult?.ok}
          <span class="text-success-fg">{t("integrations.testOk")}</span>
        {:else if testResult}
          <span class="text-danger-fg">{testResult.error}</span>
        {/if}
      </p>
    </div>
    {@render docsLink()}
  </div>
</SettingsSection>
