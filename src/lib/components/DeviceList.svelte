<script lang="ts">
  import { tick } from "svelte";
  import { remote } from "../stores.svelte";
  import { appLabel, normalizeState, stateLabel } from "../format";
  import { t, tn } from "../i18n/index.svelte";
  import { settings } from "../settings.svelte";
  import { displayName, isHidden, moveDevice, moveDeviceTo, ordered, setHidden } from "../devices.svelte"; // [devices]
  import Icon from "./Icon.svelte";
  import AppIcon from "./AppIcon.svelte";
  import ProgressBar from "./ProgressBar.svelte";
  import SleepTimerBadge from "./SleepTimerBadge.svelte"; // [sleepTimer]
  import RealtimeBadge from "./RealtimeBadge.svelte"; // [realtime]
  import DeviceAliasEditor from "./DeviceAliasEditor.svelte"; // [devices]

  // [devices] Custom order, hidden devices ("Mostrar ocultas"), inline rename and reordering by
  // drag and drop (pointer events on the grip) or Alt+↑/↓ on a focused device.
  type Group = "online" | "offline";

  let showHidden = $state(false);
  let editing = $state<string | null>(null);
  let announce = $state("");
  let listEl: HTMLElement | undefined = $state();

  const shown = (serial: string) => showHidden || !isHidden(serial);
  const online = $derived(ordered(remote.devices).filter((d) => shown(d.serial)));
  const offline = $derived(ordered(remote.offline).filter((k) => shown(k.serial)));
  const hiddenCount = $derived(
    [...remote.devices, ...remote.offline].filter((d) => isHidden(d.serial)).length,
  );
  /** Every serial the UI knows (online + known offline), for the full saved order. */
  const allSerials = $derived([...remote.devices, ...remote.offline].map((d) => d.serial));

  function groupSerials(group: Group): string[] {
    return (group === "online" ? online : offline).map((d) => d.serial);
  }

  async function focusCard(serial: string) {
    await tick();
    listEl?.querySelector<HTMLElement>(`[data-card="${CSS.escape(serial)}"]`)?.focus();
  }

  async function onCardKeydown(e: KeyboardEvent, serial: string, name: string, group: Group) {
    if (e.key === "F2") {
      e.preventDefault();
      editing = serial;
      return;
    }
    if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    e.preventDefault();
    const list = groupSerials(group);
    const delta = e.key === "ArrowUp" ? -1 : 1;
    const target = list.indexOf(serial) + delta;
    if (target < 0 || target >= list.length) return;
    await moveDevice(allSerials, list, serial, delta);
    announce = t("deviceNames.moved", { name, pos: target + 1, total: list.length });
    await focusCard(serial);
  }

  // --- Drag and drop (pointer events; the grip captures the pointer) ---
  let drag = $state<{ serial: string; group: Group; pointerId: number; over: string | null; after: boolean } | null>(null);

  function dragStart(e: PointerEvent, serial: string, group: Group) {
    if (e.button !== 0) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { serial, group, pointerId: e.pointerId, over: null, after: false };
  }

  function dragMove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointerId || !listEl) return;
    const items = [...listEl.querySelectorAll<HTMLElement>(`[data-reorder="${drag.group}"]`)];
    let over: string | null = null;
    let after = false;
    for (const el of items) {
      const r = el.getBoundingClientRect();
      if (e.clientY < r.top || e.clientY > r.bottom) continue;
      over = el.dataset.serial ?? null;
      after = e.clientY > r.top + r.height / 2;
      break;
    }
    // Above the first / below the last item of the group: snap to the edge.
    if (!over && items.length > 0) {
      const first = items[0].getBoundingClientRect();
      const last = items[items.length - 1].getBoundingClientRect();
      if (e.clientY < first.top) over = items[0].dataset.serial ?? null;
      else if (e.clientY > last.bottom) {
        over = items[items.length - 1].dataset.serial ?? null;
        after = true;
      }
    }
    drag.over = over === drag.serial ? null : over;
    drag.after = after;
  }

  async function dragEnd(e: PointerEvent, commit: boolean) {
    if (!drag || e.pointerId !== drag.pointerId) return;
    const { serial, group, over, after } = drag;
    drag = null;
    if (!commit || !over) return;
    await moveDeviceTo(allSerials, serial, over, after);
    const list = groupSerials(group);
    const d = [...remote.devices, ...remote.offline].find((x) => x.serial === serial);
    if (d) announce = t("deviceNames.moved", { name: displayName(d), pos: list.indexOf(serial) + 1, total: list.length });
  }

  const actionBtn =
    "flex size-6 items-center justify-center rounded-md text-fg-muted hover:bg-surface-3 hover:text-fg";
</script>

{#snippet actions(serial: string, group: Group)}
  {@const hidden = isHidden(serial)}
  <button
    class="{actionBtn} cursor-grab touch-none active:cursor-grabbing"
    title={t("deviceNames.dragHandle")}
    aria-label={t("deviceNames.dragHandle")}
    tabindex="-1"
    onpointerdown={(e) => dragStart(e, serial, group)}
    onpointermove={dragMove}
    onpointerup={(e) => dragEnd(e, true)}
    onpointercancel={(e) => dragEnd(e, false)}
  >
    <Icon name="grip" class="size-4" strokeWidth={3} />
  </button>
  <button class={actionBtn} title={t("deviceNames.rename")} aria-label={t("deviceNames.rename")} onclick={() => (editing = serial)}>
    <Icon name="pencil" class="size-3.5" />
  </button>
  <button
    class={actionBtn}
    title={hidden ? t("deviceNames.unhide") : t("deviceNames.hideTitle")}
    aria-label={hidden ? t("deviceNames.unhide") : t("deviceNames.hide")}
    onclick={() => setHidden(serial, !hidden)}
  >
    <Icon name={hidden ? "eye" : "eyeOff"} class="size-3.5" />
  </button>
{/snippet}

{#snippet dropLine(serial: string)}
  {#if drag?.over === serial}
    <div class="pointer-events-none absolute inset-x-2 h-0.5 rounded-full bg-accent {drag.after ? '-bottom-1' : '-top-1'}"></div>
  {/if}
{/snippet}

<aside class="flex h-full min-h-0 flex-col border-r border-line bg-surface-1/60" aria-label={t("devices.listLabel")}>
  <div class="flex items-center justify-between gap-2 px-4 pt-4 pb-3">
    <div class="flex min-w-0 items-center gap-2.5">
      <img src="/favicon.svg" alt="" class="size-8 shrink-0" />
      <div class="min-w-0">
        <h1 class="text-sm font-semibold tracking-wide text-fg">RokuDeck</h1>
        <p class="text-xs text-fg-subtle">
          {#if remote.scanning}{t("devices.scanning")}{:else}{tn("devices.count", remote.devices.length)}{/if}
        </p>
      </div>
    </div>
    <div class="flex shrink-0 items-center">
      <button
        class="flex size-8 items-center justify-center rounded-lg text-fg-muted hover:bg-surface-2 hover:text-fg disabled:opacity-50"
        title={t("common.rescan")}
        aria-label={t("common.rescan")}
        disabled={remote.scanning}
        onclick={() => remote.discover()}
      >
        <Icon name="refresh" class="size-4 {remote.scanning ? 'animate-spin' : ''}" />
      </button>
      <button
        class="flex size-8 items-center justify-center rounded-lg text-fg-muted hover:bg-surface-2 hover:text-fg"
        title={t("devices.settings")}
        aria-label={t("devices.settings")}
        data-testid="open-settings"
        aria-haspopup="dialog"
        onclick={() => (settings.panelOpen = true)}
      >
        <Icon name="gear" class="size-4" />
      </button>
    </div>
  </div>

  <div bind:this={listEl} class="min-h-0 flex-1 space-y-1.5 overflow-y-auto px-2 pb-3 {drag ? 'select-none' : ''}">
    {#if remote.scanning && remote.devices.length === 0}
      {#each [0, 1] as i (i)}
        <div class="animate-pulse rounded-xl bg-surface-2/50 p-3">
          <div class="mb-2 h-3 w-24 rounded bg-surface-3/60"></div>
          <div class="flex gap-2">
            <div class="h-8 w-11 rounded bg-surface-3/60"></div>
            <div class="h-3 flex-1 rounded bg-surface-3/40"></div>
          </div>
        </div>
      {/each}
    {/if}

    {#each online as device (device.serial)}
      {@const entry = remote.statuses.get(device.serial)}
      {@const status = entry?.status}
      {@const player = status?.player}
      {@const active = device.serial === remote.selectedSerial}
      {@const st = normalizeState(player?.state)}
      {@const name = displayName(device)}
      {@const hidden = isHidden(device.serial)}
      <div
        class="group relative {drag?.serial === device.serial ? 'opacity-50' : ''}"
        data-reorder="online"
        data-serial={device.serial}
      >
        {@render dropLine(device.serial)}
        {#if editing === device.serial}
          <div class="rounded-xl border border-accent/60 bg-accent/10 p-3">
            <DeviceAliasEditor serial={device.serial} original={device.name} onclose={() => ((editing = null), void focusCard(device.serial))} />
          </div>
        {:else}
          <button
            data-card={device.serial}
            class="w-full rounded-xl border p-3 text-left transition-colors {active
              ? 'border-accent/60 bg-accent/10'
              : 'border-transparent hover:bg-surface-2/70'} {hidden ? 'opacity-60' : ''}"
            title={t("deviceNames.reorderHint")}
            aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown F2"
            aria-current={active ? "true" : undefined}
            onclick={() => remote.select(device.serial)}
            onkeydown={(e) => onCardKeydown(e, device.serial, name, "online")}
          >
            <div class="mb-2 flex items-center gap-2">
              <Icon name={device.isTv ? "tv" : "box"} class="size-4 shrink-0 {active ? 'text-accent-icon' : 'text-fg-subtle'}" />
              <span class="truncate text-sm font-medium text-fg">{name}</span>
              {#if hidden}<span class="shrink-0 text-[10px] text-fg-subtle">({t("deviceNames.hiddenTag")})</span>{/if}
              <SleepTimerBadge serial={device.serial} /><!-- [sleepTimer] -->
              <RealtimeBadge serial={device.serial} /><!-- [realtime] -->
              <!-- [a11y] The dot is not the only signal: its meaning is in the tooltip and read by screen readers. -->
              {#if entry?.error}
                <span class="ml-auto size-2 shrink-0 rounded-full bg-danger" title={entry.error}></span><span class="sr-only">{t("devices.noResponse")}</span>
              {:else if status?.limited}
                <span class="ml-auto size-2 shrink-0 rounded-full bg-warn-solid" title={t("devices.limited")}></span><span class="sr-only">{t("devices.limited")}</span>
              {:else if status}
                <span class="ml-auto size-2 shrink-0 rounded-full bg-success" title={t("devices.online")}></span><span class="sr-only">{t("devices.online")}</span>
              {/if}
            </div>
            <div class="flex items-center gap-2.5">
              <AppIcon ip={device.ip} appId={status?.activeApp?.id} name={appLabel(status?.activeApp) ?? "?"} class="h-8 w-11" decorative />
              <div class="min-w-0 flex-1">
                <div class="truncate text-xs text-fg-secondary">
                  {appLabel(status?.activeApp) ?? (entry?.error ? t("devices.noResponse") : "…")}
                </div>
                {#if player && st !== "stop"}
                  <div class="mt-1 flex items-center gap-1.5">
                    <span class="text-[10px] {st === 'play' ? 'text-accent-fg' : 'text-fg-subtle'}">
                      {st === "play" ? "▶" : st === "pause" ? "❚❚" : "…"}
                    </span>
                    {#if player.isLive}
                      <span class="rounded bg-danger/20 px-1 text-[9px] font-bold text-danger-fg">{t("common.live")}</span>
                    {:else}
                      <ProgressBar value={remote.positionOf(entry)} max={player.durationMs} class="h-1" />
                    {/if}
                  </div>
                {:else}
                  <div class="mt-0.5 truncate text-[11px] text-fg-subtle">{player ? stateLabel(player.state) : device.model}</div>
                {/if}
              </div>
            </div>
          </button>
          <div
            class="absolute top-1.5 right-1.5 flex items-center gap-0.5 rounded-lg bg-surface-1/95 p-0.5 opacity-0 shadow transition-opacity group-focus-within:opacity-100 group-hover:opacity-100 {drag?.serial === device.serial ? 'opacity-100' : ''}"
          >
            {@render actions(device.serial, "online")}
          </div>
        {/if}
      </div>
    {/each}

    {#if offline.length > 0}
      <h2 class="px-2 pt-3 pb-1 text-[10px] font-semibold tracking-wider text-fg-subtle uppercase">{t("devices.offlineHeader")}</h2>
      {#each offline as known (known.serial)}
        {@const active = known.serial === remote.selectedSerial}
        {@const waking = remote.waking.has(known.serial)}
        {@const name = displayName(known)}
        {@const hidden = isHidden(known.serial)}
        <div
          class="group relative {drag?.serial === known.serial ? 'opacity-50' : ''}"
          data-reorder="offline"
          data-serial={known.serial}
        >
          {@render dropLine(known.serial)}
          {#if editing === known.serial}
            <div class="rounded-xl border border-line-stronger bg-surface-2/60 p-2 pl-3">
              <DeviceAliasEditor serial={known.serial} original={known.name} onclose={() => ((editing = null), void focusCard(known.serial))} />
            </div>
          {:else}
            <div
              class="flex items-center gap-2 rounded-xl border p-2 pl-3 transition-colors {active
                ? 'border-line-stronger bg-surface-2/60'
                : 'border-transparent hover:bg-surface-2/50'}"
            >
              <button
                data-card={known.serial}
                class="flex min-w-0 flex-1 items-center gap-2 text-left"
                title={t("deviceNames.reorderHint")}
                aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown F2"
                aria-current={active ? "true" : undefined}
                onclick={() => remote.select(known.serial)}
                onkeydown={(e) => onCardKeydown(e, known.serial, name, "offline")}
              >
                <Icon name={known.isTv ? "tv" : "box"} class="size-4 shrink-0 text-fg-faint" />
                <span class="min-w-0">
                  <span class="block truncate text-sm text-fg-muted">{name}</span>
                  <span class="block truncate text-[11px] text-fg-subtle"
                    >{waking ? t("devices.waiting") : t("devices.off")}{#if hidden}{` · ${t("deviceNames.hiddenTag")}`}{/if}</span
                  >
                </span>
              </button>
              <div
                class="hidden items-center gap-0.5 group-focus-within:flex group-hover:flex {drag?.serial === known.serial ? '!flex' : ''}"
              >
                {@render actions(known.serial, "offline")}
              </div>
              <button
                class="flex h-7 shrink-0 items-center gap-1 rounded-lg bg-surface-2 px-2 text-[11px] font-medium text-fg-soft hover:bg-accent-strong hover:text-on-accent disabled:pointer-events-none disabled:opacity-70"
                title={t("devices.wakeTitle")}
                aria-label={t("devices.wakeTitle")}
                disabled={waking}
                onclick={() => remote.wake(known.serial)}
              >
                <Icon name={waking ? "refresh" : "power"} class="size-3.5 {waking ? 'animate-spin' : ''}" />
                <span class="group-hover:hidden group-focus-within:hidden">{waking ? t("common.turningOn") : t("common.powerOn")}</span>
              </button>
            </div>
          {/if}
        </div>
      {/each}
    {/if}

    {#if hiddenCount > 0}
      <button
        class="mt-2 flex w-full items-center justify-center gap-1.5 rounded-lg px-2 py-1.5 text-[11px] text-fg-subtle hover:bg-surface-2/70 hover:text-fg-secondary"
        aria-pressed={showHidden}
        onclick={() => (showHidden = !showHidden)}
      >
        <Icon name={showHidden ? "eyeOff" : "eye"} class="size-3.5" />
        {showHidden ? t("deviceNames.hideHidden") : t("deviceNames.showHidden", { count: hiddenCount })}
      </button>
    {/if}
    <p class="sr-only" aria-live="polite">{announce}</p>
  </div>
</aside>
