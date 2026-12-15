<script lang="ts">
  import { remote } from "../stores.svelte";
  import RemoteButton from "./RemoteButton.svelte";
  import Icon from "./Icon.svelte";
  import { t } from "../i18n/index.svelte";
  import { dismissible } from "../a11y"; // [a11y]

  let powerMenu = $state(false);
  let powerTrigger = $state<HTMLButtonElement | null>(null);
  const isTv = $derived(remote.selected?.isTv ?? false);

  const inputs = $derived([
    { key: "InputTuner", label: t("remote.inputTuner") },
    { key: "InputHDMI1", label: "HDMI 1" },
    { key: "InputHDMI2", label: "HDMI 2" },
    { key: "InputHDMI3", label: "HDMI 3" },
    { key: "InputHDMI4", label: "HDMI 4" },
    { key: "InputAV1", label: t("remote.inputAv") },
  ] as const);
</script>

<section class="flex flex-col gap-3 rounded-3xl border border-line bg-surface-1/70 p-4" aria-label={t("remote.title")}>
  <!-- Power / Back / Home -->
  <div class="grid grid-cols-3 gap-2">
    <div class="relative" use:dismissible={{ open: powerMenu, trigger: powerTrigger, onclose: () => (powerMenu = false) }}>
      <div class="flex">
        <RemoteButton key="Power" label={t("remote.power")} icon="power" variant="danger" class="h-11 flex-1 rounded-r-none" />
        <button
          bind:this={powerTrigger}
          type="button"
          aria-expanded={powerMenu}
          aria-controls="power-menu"
          class="flex h-11 w-6 items-center justify-center rounded-r-xl border-l border-line-faint bg-surface-2 text-fg-subtle hover:bg-surface-3 hover:text-fg-soft"
          aria-label={t("remote.morePower")}
          title={t("remote.morePower")}
          onclick={() => (powerMenu = !powerMenu)}
        >
          <Icon name="chevron" class="size-3" />
        </button>
      </div>
      {#if powerMenu}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          id="power-menu"
          role="group"
          aria-label={t("remote.morePower")}
          class="absolute top-12 left-0 z-20 w-36 overflow-hidden rounded-xl border border-line-strong bg-surface-1 shadow-xl"
          onmouseleave={() => (powerMenu = false)}
        >
          <button
            class="block w-full px-3 py-2 text-left text-sm text-fg-soft hover:bg-surface-2"
            onclick={() => {
              powerMenu = false;
              remote.press("PowerOn");
            }}>{t("common.powerOn")}</button
          >
          <button
            class="block w-full px-3 py-2 text-left text-sm text-fg-soft hover:bg-surface-2"
            onclick={() => {
              powerMenu = false;
              remote.press("PowerOff");
            }}>{t("common.powerOff")}</button
          >
        </div>
      {/if}
    </div>
    <RemoteButton key="Back" label={t("remote.back")} icon="back" />
    <RemoteButton key="Home" label={t("remote.home")} icon="home" />
  </div>

  <!-- D-pad -->
  <div class="mx-auto grid size-44 grid-cols-3 grid-rows-3 gap-1 rounded-full bg-surface-2/60 p-2">
    <div></div>
    <RemoteButton key="Up" label={t("remote.up")} icon="up" variant="ghost" class="h-full rounded-full" />
    <div></div>
    <RemoteButton key="Left" label={t("remote.left")} icon="left" variant="ghost" class="h-full rounded-full" />
    <RemoteButton key="Select" label={t("remote.ok")} variant="accent" class="h-full rounded-full text-base font-semibold">OK</RemoteButton>
    <RemoteButton key="Right" label={t("remote.right")} icon="right" variant="ghost" class="h-full rounded-full" />
    <div></div>
    <RemoteButton key="Down" label={t("remote.down")} icon="down" variant="ghost" class="h-full rounded-full" />
    <div></div>
  </div>

  <!-- Replay / Info -->
  <div class="grid grid-cols-2 gap-2">
    <RemoteButton key="InstantReplay" label={t("remote.replay")} icon="replay" class="h-10" />
    <RemoteButton key="Info" label={t("remote.options")} icon="star" class="h-10" />
  </div>

  <!-- Playback -->
  <div class="grid grid-cols-3 gap-2">
    <RemoteButton key="Rev" label={t("remote.rev")} icon="rev" />
    <RemoteButton key="Play" label={t("remote.playPause")} icon="playpause" />
    <RemoteButton key="Fwd" label={t("remote.fwd")} icon="fwd" />
  </div>

  <!-- Volume -->
  <div class="grid grid-cols-3 gap-2">
    <RemoteButton key="VolumeDown" label={t("remote.volumeDown")} icon="volDown" class="h-10" />
    <RemoteButton key="VolumeMute" label={t("remote.mute")} icon="mute" class="h-10" />
    <RemoteButton key="VolumeUp" label={t("remote.volumeUp")} icon="volUp" class="h-10" />
  </div>

  {#if isTv}
    <div class="grid grid-cols-2 gap-2">
      <RemoteButton key="ChannelDown" label={t("remote.channelDown")} class="h-9 text-xs">
        <Icon name="chDown" class="size-4" />{t("remote.channel")}
      </RemoteButton>
      <RemoteButton key="ChannelUp" label={t("remote.channelUp")} class="h-9 text-xs">
        <Icon name="chUp" class="size-4" />{t("remote.channel")}
      </RemoteButton>
    </div>
    <div class="grid grid-cols-3 gap-1.5">
      {#each inputs as input (input.key)}
        <RemoteButton key={input.key} label={input.label} class="h-8 text-[11px]" />
      {/each}
    </div>
  {/if}

  <div class="grid grid-cols-2 gap-2">
    <RemoteButton key="Search" label={t("remote.search")} class="h-9 text-xs">
      <Icon name="search" class="size-4" />{t("remote.search")}
    </RemoteButton>
    <RemoteButton key="FindRemote" label={t("remote.findRemote")} class="h-9 text-xs">
      <Icon name="find" class="size-4" />{t("remote.findRemote")}
    </RemoteButton>
  </div>
</section>
