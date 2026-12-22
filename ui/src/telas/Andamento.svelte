<script>
  import { E, etapa, cancela } from '../estado.svelte.js';
  import { t } from '../i18n.svelte.js';
  import Icone from '../pecas/Icone.svelte';
  let aberto = $state(false), caixa;
  const vivas = $derived(E.tarefas.filter((x) => x.estado === 'rodando' || x.estado === 'fila'));
  const roda = $derived(vivas.find((x) => x.estado === 'rodando' && x.t.tarefa !== 'baixa') ?? vivas.find((x) => x.estado === 'rodando'));
  const nome = (x) => (x.t.arq ? E.lista.find((a) => a.id === x.t.arq)?.nome : x.t.modelo) ?? '';
  $effect(() => { if (!vivas.length) aberto = false; });
</script>

<svelte:window onpointerdown={(e) => { if (aberto && !caixa?.contains(e.target)) aberto = false; }} />

{#if vivas.length}
  <div class="c" bind:this={caixa}>
    <button class="b chapado r" onclick={() => (aberto = !aberto)} aria-expanded={aberto}>
      <svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="7.500" /><circle class="p" cx="10" cy="10" r="7.500" pathLength="100" stroke-dasharray="{(roda?.prog ?? 0) * 100} 100" /></svg>
      <span class="num">{roda ? etapa(roda) : t('na_fila')} {roda ? Math.round(roda.prog * 100) + '%' : ''}</span>
    </button>
    {#if aberto}
      <div class="m">
        {#each vivas as x (x.id)}
          <div class="i">
            <div class="d"><strong>{t('tarefa.' + x.t.tarefa)}</strong><span class="pequeno fraco">{nome(x)}</span><span class="pequeno num">{etapa(x)}{x.estado === 'rodando' ? ` ${Math.round(x.prog * 100)}%` : ''}</span></div>
            <button class="b chapado icone" aria-label={t('cancelar')} title={t('cancelar')} onclick={() => cancela(x.id)}><Icone n="fecha" t={16} /></button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .c { position: relative; min-width: 0; }
  .r { white-space: nowrap; font-weight: 550; max-width: 100%; }
  .r span { overflow: hidden; text-overflow: ellipsis; }
  circle { fill: none; stroke: var(--painel3); stroke-width: 3; }
  .p { stroke: var(--voz); transform: rotate(-90deg); transform-origin: center; transition: stroke-dasharray 0.3s; }
  .m { position: absolute; top: 42px; inset-inline-end: 0; width: 320px; max-height: 60vh; overflow: auto; background: var(--painel2); border-radius: 12px; box-shadow: var(--sombra); padding: 8px; z-index: 30; }
  .i { display: flex; align-items: center; padding: 6px 4px 6px 10px; }
  .d { flex: 1; min-width: 0; display: grid; }
  .d span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
