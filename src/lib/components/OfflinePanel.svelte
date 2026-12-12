<script lang="ts">
  import type { KnownDevice } from "../api";
  import { remote } from "../stores.svelte";
  import Icon from "./Icon.svelte";

  let { device }: { device: KnownDevice } = $props();

  const waking = $derived(remote.waking.has(device.serial));
  const lastSeen = $derived(
    device.lastSeen > 0
      ? new Date(device.lastSeen * 1000).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" })
      : null,
  );
</script>

<section class="rounded-2xl border border-zinc-800 bg-zinc-900/70 p-5">
  <div class="mb-4 flex items-start justify-between gap-3">
    <div class="min-w-0">
      <h2 class="truncate text-lg font-semibold text-zinc-50">{device.name}</h2>
      <p class="truncate text-xs text-zinc-500">{device.model} · último IP {device.lastIp}</p>
    </div>
    <span class="flex shrink-0 items-center gap-1.5 rounded-full bg-zinc-800 px-2.5 py-1 text-xs text-zinc-400">
      <Icon name="power" class="size-3.5 text-zinc-500" />Desligada
    </span>
  </div>

  <div class="flex items-center gap-4">
    <div class="flex h-[72px] w-24 shrink-0 items-center justify-center rounded-lg bg-zinc-800 text-zinc-600">
      <Icon name={device.isTv ? "tv" : "box"} class="size-8" />
    </div>
    <div class="min-w-0 flex-1 text-sm text-zinc-400">
      <p>
        {device.isTv ? "Esta TV está desligada ou fora da rede" : "Este aparelho está desligado ou fora da rede"} — não respondeu
        à busca na rede.
      </p>
      {#if lastSeen}<p class="mt-1 text-xs text-zinc-500">Visto pela última vez em {lastSeen}.</p>{/if}
    </div>
  </div>

  <div class="mt-5 flex flex-wrap items-center gap-3">
    <button
      class="inline-flex items-center gap-2 rounded-xl bg-violet-600 px-4 py-2 text-sm font-medium text-white hover:bg-violet-500 disabled:opacity-60"
      disabled={waking}
      onclick={() => remote.wake(device.serial)}
    >
      {#if waking}
        <Icon name="refresh" class="size-4 animate-spin" />Ligando…
      {:else}
        <Icon name="power" class="size-4" />Ligar
      {/if}
    </button>
    <button
      class="inline-flex items-center gap-2 rounded-xl bg-zinc-800 px-4 py-2 text-sm text-zinc-200 hover:bg-zinc-700 disabled:opacity-50"
      disabled={remote.scanning}
      onclick={() => remote.discover()}
    >
      <Icon name="refresh" class="size-4 {remote.scanning ? 'animate-spin' : ''}" />Procurar novamente
    </button>
  </div>

  <p class="mt-4 rounded-xl bg-zinc-800/60 p-3 text-xs text-zinc-400">
    <strong class="text-zinc-200">Dica:</strong> ligar pela rede (Wake-on-LAN) só funciona se a TV estiver com
    <strong class="text-zinc-200">“Inicialização rápida da TV”</strong> (ou modo de espera em rede) ativada em
    Configurações › Sistema › Energia, e no mesmo segmento de rede. Por Wi-Fi pode não funcionar em alguns modelos.
  </p>
</section>
