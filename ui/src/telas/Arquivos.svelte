<script>
  import { E, pede, seleciona, remove, etapa, faz } from '../estado.svelte.js';
  import { t, tempo } from '../i18n.svelte.js';
  import Icone from '../pecas/Icone.svelte';
  const tarefa = (id) => E.tarefas.find((x) => x.t.arq === id && (x.estado === 'rodando' || x.estado === 'fila'));
</script>

<nav aria-label={t('arquivos')}>
  <ul>
    {#each E.lista as a (a.id)}
      {@const x = tarefa(a.id)}
      <li class:atual={E.atual === a.id}>
        <button class="item" onclick={() => seleciona(a.id)} title={a.caminho} aria-current={E.atual === a.id}>
          <span class="n" dir="auto">{a.nome}</span>
          <span class="s pequeno num" class:erro={a.estado === 'erro'}>
            {#if a.estado === 'erro'}{a.erro === 'cancelado' ? t('cancelado') : t('falhou')}
            {:else if x && a.estado !== 'pronto'}{x.estado === 'fila' ? t('na_fila') : `${Math.round(x.prog * 100)}%`}
            {:else if a.estado === 'pronto'}{tempo(a.duracao)}{:else}{t('na_fila')}{/if}
          </span>
          {#if x?.estado === 'rodando'}<span class="barra" style:width="{x.prog * 100}%"></span>{/if}
        </button>
        <button class="x" aria-label={t('tirar_lista')} title={t('tirar_lista')} onclick={() => remove(a.id)}><Icone n="fecha" t={14} /></button>
      </li>
    {/each}
  </ul>
  <button class="b largo" onclick={pede}><Icone n="mais" />{t('abrir_arquivos')}</button>
</nav>

<style>
  nav { grid-area: l; display: flex; flex-direction: column; min-height: 0; padding: 2px 10px 12px; gap: 10px; }
  ul { list-style: none; margin: 0; padding: 0; overflow-y: auto; flex: 1; display: grid; gap: 2px; align-content: start; }
  li { position: relative; border-radius: 8px; }
  li:hover, li.atual { background: var(--painel); }
  .item { width: 100%; display: grid; text-align: start; padding: 8px 28px 8px 10px; position: relative; overflow: hidden; border-radius: 8px; }
  .n { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-weight: 550; }
  .atual .n { font-weight: 700; }
  .s { color: var(--fraco); }
  .s.erro { color: var(--corte); }
  .barra { position: absolute; bottom: 0; inset-inline-start: 0; height: 3px; background: var(--voz); transition: width 0.3s; }
  .x { position: absolute; top: 9px; inset-inline-end: 7px; padding: 3px; border-radius: 5px; color: var(--fraco); opacity: 0; }
  li:hover .x, .x:focus-visible { opacity: 1; }
  .x:hover { background: var(--painel3); color: var(--texto); }
</style>
