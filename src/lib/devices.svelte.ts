// [devices] Nicknames, custom order and hidden devices (#12): reactive helpers over
// `settings.devices` (src-tauri/src/devices.rs). Every component that shows a device name uses
// `displayName(device)` / `displayNameFor(serial, fallback)`, so a nickname shows up everywhere.
// Hidden devices only leave the device list and the pickers; background features still apply.
import * as api from "./api";
import { mergeOrder, moveTo, moveWithin, normalizeAlias, sortByOrder, type DevicesSettings } from "./devices";
import { t } from "./i18n/index.svelte";
import { settings, updateSettings, type SettingsPatch } from "./settings.svelte";
import { remote, toasts } from "./stores.svelte";

export type { DevicesSettings } from "./devices";

const EMPTY: DevicesSettings = { aliases: {}, order: [], hidden: [] };

/** Merge patch for `settings.devices` (`null` removes a nickname). The cast is needed because
 * `SettingsPatch`'s DeepPartial does not reach into optional sub-objects. */
function patchDevices(patch: { aliases?: Record<string, string | null>; order?: string[]; hidden?: string[] }) {
  return updateSettings({ devices: patch } as SettingsPatch);
}

/** Current `settings.devices`, with defaults. */
export function devicesSettings(): DevicesSettings {
  return { ...EMPTY, ...settings.value.devices };
}

/** The nickname, or `fallback` (the name the TV reports). */
export function displayNameFor(serial: string, fallback: string): string {
  return settings.value.devices?.aliases?.[serial] ?? fallback;
}

/** Name to show for a device (nickname or the TV's own name). */
export function displayName(device: { serial: string; name: string }): string {
  return displayNameFor(device.serial, device.name);
}

export function aliasOf(serial: string): string | null {
  return settings.value.devices?.aliases?.[serial] ?? null;
}

export function isHidden(serial: string): boolean {
  return settings.value.devices?.hidden?.includes(serial) ?? false;
}

/** Sorts by the custom order (devices not in it keep the given order, at the end). */
export function ordered<T extends { serial: string }>(items: readonly T[]): T[] {
  return sortByOrder(items, settings.value.devices?.order ?? []);
}

/** Without the hidden devices, unless `keep` (e.g. the one currently selected in a picker). */
export function visible<T extends { serial: string }>(items: readonly T[], keep?: string | null): T[] {
  return items.filter((d) => d.serial === keep || !isHidden(d.serial));
}

/** Picker options: custom order, hidden ones left out (except `keep`). */
export function pickerList<T extends { serial: string }>(items: readonly T[], keep?: string | null): T[] {
  return visible(ordered(items), keep);
}

/** Saves (or, with an empty value, removes) a nickname. Returns false when invalid or not saved. */
export async function setAlias(serial: string, input: string): Promise<boolean> {
  const r = normalizeAlias(input);
  if (!r.ok) {
    toasts.push(t(r.reason === "tooLong" ? "deviceNames.aliasTooLong" : "deviceNames.aliasInvalid"));
    return false;
  }
  return patchDevices({ aliases: { [serial]: r.alias } });
}

export function setHidden(serial: string, hidden: boolean): Promise<boolean> {
  const cur = devicesSettings().hidden.filter((s) => s !== serial);
  return patchDevices({ hidden: hidden ? [...cur, serial] : cur });
}

/** Full order over every serial in `serials` (saved order first, then the new ones). */
export function fullOrder(serials: readonly string[]): string[] {
  return mergeOrder(devicesSettings().order, serials);
}

/** Moves `serial` next to `target` (drag and drop). `serials`: every device the UI knows. */
export function moveDeviceTo(serials: readonly string[], serial: string, target: string, after: boolean) {
  return patchDevices({ order: moveTo(fullOrder(serials), serial, target, after) });
}

/** Moves `serial` one step up/down among `group` (the devices shown together). */
export function moveDevice(serials: readonly string[], group: readonly string[], serial: string, delta: -1 | 1) {
  return patchDevices({ order: moveWithin(fullOrder(serials), group, serial, delta) });
}

/** Removes the device from the known devices and its nickname/order/hidden entries. */
export async function forgetDevice(serial: string): Promise<boolean> {
  try {
    await api.forgetDevice(serial);
  } catch (e) {
    toasts.push(e instanceof Error ? e.message : String(e));
    return false;
  }
  // Re-read the settings (the backend also emits `settings-changed`) and the known devices.
  await settings.update({});
  remote.forgotten(serial);
  return true;
}
