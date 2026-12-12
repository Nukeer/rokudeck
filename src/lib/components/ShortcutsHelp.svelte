<script lang="ts">
  import Icon from "./Icon.svelte";

  let open = $state(false);

  const shortcuts: [string, string][] = [
    ["← ↑ → ↓", "Direcionais"],
    ["Enter", "OK"],
    ["Backspace / Esc", "Voltar"],
    ["H", "Início"],
    ["Espaço", "Reproduzir/pausar"],
    [", / .", "Retroceder / avançar"],
    ["+ / -", "Volume"],
    ["M", "Mudo"],
    ["R", "Replay instantâneo"],
    ["I", "Opções (*)"],
  ];
</script>

<div class="relative">
  <button
    class="flex items-center gap-1.5 rounded-lg px-2 py-1 text-xs text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
    aria-expanded={open}
    title="Atalhos de teclado"
    onclick={() => (open = !open)}
  >
    <Icon name="help" class="size-4" /><span class="max-[1000px]:hidden">Atalhos</span>
  </button>
  {#if open}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="absolute top-9 right-0 z-30 w-64 rounded-xl border border-zinc-700 bg-zinc-900 p-3 shadow-2xl"
      onmouseleave={() => (open = false)}
    >
      <h4 class="mb-2 text-xs font-semibold tracking-wider text-zinc-400 uppercase">Atalhos de teclado</h4>
      <dl class="space-y-1.5 text-xs">
        {#each shortcuts as [keys, action] (keys)}
          <div class="flex items-center justify-between gap-2">
            <dt><kbd class="rounded border border-zinc-700 bg-zinc-800 px-1.5 py-0.5 font-mono text-[10px] text-zinc-200">{keys}</kbd></dt>
            <dd class="text-zinc-400">{action}</dd>
          </div>
        {/each}
      </dl>
      <p class="mt-3 text-[11px] text-zinc-500">Setas, retroceder/avançar e volume repetem enquanto segurados (teclado ou botão). Funcionam quando o cursor não está num campo de texto.</p>
    </div>
  {/if}
</div>
