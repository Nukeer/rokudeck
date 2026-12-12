<script lang="ts">
  import { onMount } from "svelte";
  import type { RokuKey } from "./lib/api";
  import { remote } from "./lib/stores.svelte";
  import DeviceList from "./lib/components/DeviceList.svelte";
  import NowPlaying from "./lib/components/NowPlaying.svelte";
  import Remote from "./lib/components/Remote.svelte";
  import AppGrid from "./lib/components/AppGrid.svelte";
  import TextInput from "./lib/components/TextInput.svelte";
  import Toast from "./lib/components/Toast.svelte";
  import ShortcutsHelp from "./lib/components/ShortcutsHelp.svelte";
  import Icon from "./lib/components/Icon.svelte";

  onMount(() => {
    void remote.discover();
  });

  $effect(() => remote.startPolling());

  const shortcutMap: Record<string, RokuKey> = {
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
    Enter: "Select",
    Backspace: "Back",
    Escape: "Back",
    h: "Home",
    " ": "Play",
    ",": "Rev",
    ".": "Fwd",
    "+": "VolumeUp",
    "=": "VolumeUp",
    "-": "VolumeDown",
    m: "VolumeMute",
    r: "InstantReplay",
    i: "Info",
  };

  const arrows: Record<string, RokuKey> = { ArrowUp: "Up", ArrowDown: "Down", ArrowLeft: "Left", ArrowRight: "Right" };

  function isEditable(el: EventTarget | null): boolean {
    if (!(el instanceof HTMLElement)) return false;
    return el.isContentEditable || el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT";
  }

  function onKeydown(e: KeyboardEvent) {
    if (!remote.selected || e.ctrlKey || e.metaKey || e.altKey || e.repeat && e.key.length === 1) return;
    if (isEditable(e.target)) return;

    let handled = true;
    if (remote.typingMode) {
      if (e.key === "Escape") remote.typingMode = false;
      else if (e.key === "Backspace") void remote.press("Backspace");
      else if (e.key === "Enter") void remote.press("Enter");
      else if (arrows[e.key]) void remote.press(arrows[e.key]);
      else if (e.key.length === 1) void remote.sendText(e.key);
      else handled = false;
    } else {
      const key = shortcutMap[e.key.length === 1 ? e.key.toLowerCase() : e.key];
      if (key) void remote.press(key);
      else handled = false;
    }

    if (handled) {
      e.preventDefault();
      // Keep Enter/Space from also "clicking" a focused button.
      if (document.activeElement instanceof HTMLButtonElement) document.activeElement.blur();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="grid h-screen min-h-[600px] min-w-[900px] grid-cols-[230px_minmax(0,1fr)_300px] max-[1000px]:grid-cols-[200px_minmax(0,1fr)_272px] overflow-hidden bg-zinc-950 text-zinc-100">
  <DeviceList />

  {#if remote.devices.length === 0}
    <main class="col-span-2 flex items-center justify-center p-8">
      {#if remote.scanning || !remote.hasScanned}
        <div class="flex flex-col items-center gap-4 text-center">
          <div class="relative flex size-20 items-center justify-center">
            <span class="absolute inset-0 animate-ping rounded-full bg-violet-500/20"></span>
            <span class="relative flex size-14 items-center justify-center rounded-full bg-violet-600/20 text-violet-300">
              <Icon name="wifi" class="size-7" />
            </span>
          </div>
          <div>
            <h2 class="text-lg font-semibold">Procurando dispositivos Roku…</h2>
            <p class="mt-1 text-sm text-zinc-500">Isso leva só alguns segundos.</p>
          </div>
        </div>
      {:else}
        <div class="max-w-md rounded-2xl border border-zinc-800 bg-zinc-900/70 p-6 text-center">
          <div class="mx-auto mb-4 flex size-12 items-center justify-center rounded-full bg-zinc-800 text-zinc-400">
            <Icon name="tv" class="size-6" />
          </div>
          <h2 class="text-lg font-semibold">Nenhuma Roku encontrada</h2>
          {#if remote.scanError}
            <p class="mt-2 text-sm text-red-300">{remote.scanError}</p>
          {/if}
          <ul class="mt-4 space-y-2 text-left text-sm text-zinc-400">
            <li>• Confirme que o computador e a TV estão na <strong class="text-zinc-200">mesma rede</strong> Wi-Fi/cabo.</li>
            <li>• Verifique se a TV ou o aparelho Roku está <strong class="text-zinc-200">ligado</strong>.</li>
            <li>
              • Na Roku, abra <strong class="text-zinc-200"
                >Configurações › Sistema › Configurações avançadas › Controle por apps móveis</strong
              > e deixe ativado (de preferência em “Permissivo”).
            </li>
          </ul>
          <button
            class="mt-5 inline-flex items-center gap-2 rounded-xl bg-violet-600 px-4 py-2 text-sm font-medium text-white hover:bg-violet-500"
            onclick={() => remote.discover()}
          >
            <Icon name="refresh" class="size-4" />Procurar novamente
          </button>
        </div>
      {/if}
    </main>
  {:else}
    <main class="flex min-h-0 flex-col gap-4 overflow-y-auto p-4">
      <div class="-mb-1 flex items-center justify-between">
        <span class="text-xs font-semibold tracking-wider text-zinc-500 uppercase">Agora na tela</span>
        <ShortcutsHelp />
      </div>
      <NowPlaying />
      <TextInput />
      <div class="flex min-h-[220px] flex-1 flex-col">
        <AppGrid />
      </div>
    </main>
    <div class="min-h-0 overflow-y-auto border-l border-zinc-800 p-4">
      <Remote />
    </div>
  {/if}
</div>

<Toast />
