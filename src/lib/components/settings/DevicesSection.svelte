<script lang="ts">
  // [devices] Settings › Dispositivos: nicknames, order, hidden devices and "Esquecer dispositivo".
  import { aliasOf, displayName, forgetDevice, isHidden, moveDevice, ordered, setAlias, setHidden } from "../../devices.svelte";
  import { MAX_ALIAS_CHARS } from "../../devices";
  import { t } from "../../i18n/index.svelte";
  import { remote, toasts } from "../../stores.svelte";
  import Icon from "../Icon.svelte";
  import Toggle from "../Toggle.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  interface Row {
    serial: string;
    name: string;
    model: string;
    isTv: boolean;
    online: boolean;
  }

  /** Known devices plus online ones not remembered yet, in the custom order. */
  const rows = $derived.by<Row[]>(() => {
    const map = new Map<string, Row>();
    for (const k of remote.known) map.set(k.serial, { serial: k.serial, name: k.name, model: k.model, isTv: k.isTv, online: false });
    for (const d of remote.devices) map.set(d.serial, { serial: d.serial, name: d.name, model: d.model, isTv: d.isTv, online: true });
    const byName = [...map.values()].sort((a, b) => displayName(a).localeCompare(displayName(b)));
    return ordered(byName);
  });
  const serials = $derived(rows.map((r) => r.serial));

  let confirming = $state<string | null>(null);

  async function onAlias(e: Event & { currentTarget: HTMLInputElement }, row: Row) {
    const input = e.currentTarget;
    const v = input.value.trim();
    const ok = await setAlias(row.serial, v === row.name.trim() ? "" : v);
    if (!ok) input.value = aliasOf(row.serial) ?? "";
  }

  async function forget(row: Row) {
    const name = displayName(row);
    confirming = null;
    if (await forgetDevice(row.serial)) toasts.push(t("deviceNames.forgotten", { name }), "info", 4000);
  }

  const iconBtn =
    "flex size-7 shrink-0 items-center justify-center rounded-lg text-fg-muted hover:bg-surface-2 hover:text-fg disabled:pointer-events-none disabled:opacity-30";
</script>

<SettingsSection title={t("deviceNames.sectionTitle")} description={t("deviceNames.sectionDescription")} icon="tv">
  {#if rows.length === 0}
    <p class="text-xs text-fg-subtle">{t("deviceNames.none")}</p>
  {:else}
    <ul class="space-y-2">
      {#each rows as row, i (row.serial)}
        {@const hidden = isHidden(row.serial)}
        <li class="rounded-xl border border-line bg-surface-0/60 p-2.5 {hidden ? 'opacity-70' : ''}">
          <div class="flex items-center gap-2">
            <div class="flex shrink-0 flex-col">
              <button
                class="{iconBtn} h-5"
                title={t("deviceNames.moveUp")}
                aria-label={`${t("deviceNames.moveUp")}: ${displayName(row)}`}
                disabled={i === 0}
                onclick={() => moveDevice(serials, serials, row.serial, -1)}
              >
                <Icon name="up" class="size-3.5" />
              </button>
              <button
                class="{iconBtn} h-5"
                title={t("deviceNames.moveDown")}
                aria-label={`${t("deviceNames.moveDown")}: ${displayName(row)}`}
                disabled={i === rows.length - 1}
                onclick={() => moveDevice(serials, serials, row.serial, 1)}
              >
                <Icon name="down" class="size-3.5" />
              </button>
            </div>
            <Icon name={row.isTv ? "tv" : "box"} class="size-4 shrink-0 text-fg-subtle" />
            <div class="min-w-0 flex-1">
              <input
                class="w-full rounded-lg border border-line-strong bg-surface-0 px-2 py-1 text-sm text-fg placeholder:text-fg-subtle focus:border-accent focus:outline-none"
                value={aliasOf(row.serial) ?? ""}
                placeholder={row.name}
                maxlength={MAX_ALIAS_CHARS}
                aria-label={t("deviceNames.aliasLabel", { name: row.name })}
                onchange={(e) => onAlias(e, row)}
                onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
              />
              <p class="mt-0.5 truncate text-[11px] text-fg-subtle">
                {t("deviceNames.originalName", { name: row.name })}{row.model ? ` · ${row.model}` : ""} ·
                <span class={row.online ? "text-success-fg" : ""}>{row.online ? t("deviceNames.online") : t("deviceNames.offline")}</span>
              </p>
            </div>
            <label class="flex shrink-0 items-center gap-1.5 text-[11px] text-fg-muted">
              {t("deviceNames.hiddenLabel")}
              <Toggle checked={hidden} label={`${t("deviceNames.hiddenLabel")}: ${displayName(row)}`} onchange={(v) => setHidden(row.serial, v)} />
            </label>
            {#if confirming === row.serial}
              <div class="flex shrink-0 items-center gap-1">
                <button class="rounded-lg bg-danger-strong px-2 py-1 text-[11px] font-medium text-on-accent hover:bg-danger" onclick={() => forget(row)}>
                  {t("deviceNames.forgetConfirm")}
                </button>
                <button class="rounded-lg px-2 py-1 text-[11px] text-fg-muted hover:bg-surface-2 hover:text-fg" onclick={() => (confirming = null)}>
                  {t("deviceNames.forgetCancel")}
                </button>
              </div>
            {:else}
              <button
                class="{iconBtn} hover:text-danger-fg"
                title={t("deviceNames.forgetTitle")}
                aria-label={`${t("deviceNames.forget")}: ${displayName(row)}`}
                onclick={() => (confirming = row.serial)}
              >
                <Icon name="trash" class="size-4" />
              </button>
            {/if}
          </div>
          {#if confirming === row.serial}
            <p class="mt-1.5 text-[11px] text-warn-fg/90">{t("deviceNames.forgetTitle")}. {t("deviceNames.forgetNote")}</p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</SettingsSection>
