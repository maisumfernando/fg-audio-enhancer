<script>
  import { E, etapa, cancela, adiciona, remove, explica } from '../estado.svelte.js';
  import { t } from '../i18n.svelte.js';
  import Limpeza from '../pecas/Limpeza.svelte';
  import Icone from '../pecas/Icone.svelte';
  import Video from './Video.svelte';
  import Diagnostico from './Diagnostico.svelte';
  import Texto from './Texto.svelte';
  import Linhas from './Linhas.svelte';
  const a = $derived(E.lista.find((x) => x.id === E.atual));
  const x = $derived(E.tarefas.find((x) => x.t.arq === E.atual && x.t.tarefa === 'trata' && (x.estado === 'rodando' || x.estado === 'fila')));
  async function denovo() { const c = a.caminho; await remove(a.id); adiciona([c]); }
</script>

{#if E.p}
  {@const v = E.p.info.video}
  <div class="palco" class:dois={E.aba !== 'som' && v} class:som={E.aba === 'som'}>
    {#if v}<div class="v" style:--prop="{v.largura || 16} / {v.altura || 9}"><Video /></div>{/if}
    {#if E.aba === 'som'}<Diagnostico />{:else if E.aba === 'cortes'}<Texto />{:else}<Linhas />{/if}
  </div>
{:else if a?.estado === 'erro'}
  <div class="meio">
    <Icone n="aviso" t={34} />
    <h2>{a.erro === 'cancelado' ? t('tratamento_cancelado') : t('nao_tratou')}</h2>
    {#if a.erro !== 'cancelado'}<p class="fraco">{explica(a.erro)}</p>{/if}
    <button class="b forte" onclick={denovo}><Icone n="refaz" />{t('tentar_de_novo')}</button>
  </div>
{:else if a}
  <div class="trata">
    {#key E.brutas[a.id]}<Limpeza picos={E.brutas[a.id] ?? null} prog={x?.prog ?? (a.estado === 'pronto' ? 1 : 0)} />{/key}
    <div class="p">
      <h2>{x ? etapa(x) : t('abrindo')}</h2>
      {#if x}
        <span class="num g">{Math.round(x.prog * 100)}%</span>
        <button class="b" onclick={() => cancela(x.id)}>{t('cancelar')}</button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .palco { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 14px; padding: 2px 16px 14px 6px; }
  .palco.dois { flex-direction: row; }
  .v { flex: 1; min-height: 0; min-width: 0; display: flex; }
  .dois .v { flex: 0 1 44%; align-items: flex-start; }
  .dois .v > :global(.q) { flex: 1; aspect-ratio: var(--prop); max-height: 100%; }
  .meio { margin: auto; display: grid; justify-items: center; gap: 12px; max-width: 460px; text-align: center; padding: 20px; user-select: text; }
  .meio > :global(svg) { color: var(--corte); }
  .trata { flex: 1; display: flex; flex-direction: column; margin: 2px 16px 14px 6px; background: var(--onda-fundo); border-radius: 14px; overflow: hidden; min-height: 0; }
  .p { display: flex; align-items: center; gap: 16px; padding: 14px 20px; background: var(--painel); }
  .p h2 { flex: 1; font-size: 18px; }
  .g { font: 700 20px var(--titulo); color: var(--voz); }
</style>
