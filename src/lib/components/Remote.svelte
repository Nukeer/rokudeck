<script lang="ts">
  import { remote } from "../stores.svelte";
  import RemoteButton from "./RemoteButton.svelte";
  import Icon from "./Icon.svelte";

  let powerMenu = $state(false);
  const isTv = $derived(remote.selected?.isTv ?? false);

  const inputs = [
    { key: "InputTuner", label: "Antena" },
    { key: "InputHDMI1", label: "HDMI 1" },
    { key: "InputHDMI2", label: "HDMI 2" },
    { key: "InputHDMI3", label: "HDMI 3" },
    { key: "InputHDMI4", label: "HDMI 4" },
    { key: "InputAV1", label: "AV" },
  ] as const;
</script>

<section class="flex flex-col gap-3 rounded-3xl border border-zinc-800 bg-zinc-900/70 p-4">
  <!-- Power / Back / Home -->
  <div class="grid grid-cols-3 gap-2">
    <div class="relative">
      <div class="flex">
        <RemoteButton key="Power" label="Ligar/desligar" icon="power" variant="danger" class="h-11 flex-1 rounded-r-none" />
        <button
          type="button"
          class="flex h-11 w-5 items-center justify-center rounded-r-xl border-l border-zinc-900 bg-zinc-800 text-zinc-500 hover:bg-zinc-700 hover:text-zinc-200"
          aria-label="Mais opções de energia"
          title="Mais opções de energia"
          onclick={() => (powerMenu = !powerMenu)}
        >
          <Icon name="chevron" class="size-3" />
        </button>
      </div>
      {#if powerMenu}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="absolute top-12 left-0 z-20 w-36 overflow-hidden rounded-xl border border-zinc-700 bg-zinc-900 shadow-xl"
          onmouseleave={() => (powerMenu = false)}
        >
          <button
            class="block w-full px-3 py-2 text-left text-sm text-zinc-200 hover:bg-zinc-800"
            onclick={() => {
              powerMenu = false;
              remote.press("PowerOn");
            }}>Ligar</button
          >
          <button
            class="block w-full px-3 py-2 text-left text-sm text-zinc-200 hover:bg-zinc-800"
            onclick={() => {
              powerMenu = false;
              remote.press("PowerOff");
            }}>Desligar</button
          >
        </div>
      {/if}
    </div>
    <RemoteButton key="Back" label="Voltar" icon="back" />
    <RemoteButton key="Home" label="Início" icon="home" />
  </div>

  <!-- D-pad -->
  <div class="mx-auto grid size-44 grid-cols-3 grid-rows-3 gap-1 rounded-full bg-zinc-800/60 p-2">
    <div></div>
    <RemoteButton key="Up" label="Cima" icon="up" variant="ghost" class="h-full rounded-full" />
    <div></div>
    <RemoteButton key="Left" label="Esquerda" icon="left" variant="ghost" class="h-full rounded-full" />
    <RemoteButton key="Select" label="OK" variant="accent" class="h-full rounded-full text-base font-semibold">OK</RemoteButton>
    <RemoteButton key="Right" label="Direita" icon="right" variant="ghost" class="h-full rounded-full" />
    <div></div>
    <RemoteButton key="Down" label="Baixo" icon="down" variant="ghost" class="h-full rounded-full" />
    <div></div>
  </div>

  <!-- Replay / Info -->
  <div class="grid grid-cols-2 gap-2">
    <RemoteButton key="InstantReplay" label="Replay instantâneo" icon="replay" class="h-10" />
    <RemoteButton key="Info" label="Opções (*)" icon="star" class="h-10" />
  </div>

  <!-- Playback -->
  <div class="grid grid-cols-3 gap-2">
    <RemoteButton key="Rev" label="Retroceder" icon="rev" />
    <RemoteButton key="Play" label="Reproduzir/pausar" icon="playpause" />
    <RemoteButton key="Fwd" label="Avançar" icon="fwd" />
  </div>

  <!-- Volume -->
  <div class="grid grid-cols-3 gap-2">
    <RemoteButton key="VolumeDown" label="Diminuir volume" icon="volDown" class="h-10" />
    <RemoteButton key="VolumeMute" label="Mudo" icon="mute" class="h-10" />
    <RemoteButton key="VolumeUp" label="Aumentar volume" icon="volUp" class="h-10" />
  </div>

  {#if isTv}
    <div class="grid grid-cols-2 gap-2">
      <RemoteButton key="ChannelDown" label="Canal -" class="h-9 text-xs">
        <Icon name="chDown" class="size-4" />Canal
      </RemoteButton>
      <RemoteButton key="ChannelUp" label="Canal +" class="h-9 text-xs">
        <Icon name="chUp" class="size-4" />Canal
      </RemoteButton>
    </div>
    <div class="grid grid-cols-3 gap-1.5">
      {#each inputs as input (input.key)}
        <RemoteButton key={input.key} label={input.label} class="h-8 text-[11px]" />
      {/each}
    </div>
  {/if}

  <div class="grid grid-cols-2 gap-2">
    <RemoteButton key="Search" label="Buscar" class="h-9 text-xs">
      <Icon name="search" class="size-4" />Buscar
    </RemoteButton>
    <RemoteButton key="FindRemote" label="Achar controle" class="h-9 text-xs">
      <Icon name="find" class="size-4" />Achar controle
    </RemoteButton>
  </div>
</section>
