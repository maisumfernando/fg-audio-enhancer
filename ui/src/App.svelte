<script>
  import { E, pede, toca, vai, corta, devolve, ouveOriginal, laco, andando, avisa } from './estado.svelte.js';
  import { mostra } from './api.js';
  import { t } from './i18n.svelte.js';
  import Icone from './pecas/Icone.svelte';
  import Marca from './pecas/Marca.svelte';
  import Vazio from './telas/Vazio.svelte';
  import Arquivos from './telas/Arquivos.svelte';
  import Palco from './telas/Palco.svelte';
  import Onda from './telas/Onda.svelte';
  import Som from './telas/Som.svelte';
  import Cortes from './telas/Cortes.svelte';
  import Dublagem from './telas/Dublagem.svelte';
  import Exportar from './telas/Exportar.svelte';
  import Modelos from './telas/Modelos.svelte';
  import Configurar from './telas/Configurar.svelte';
  import Apoio from './telas/Apoio.svelte';
  import Andamento from './telas/Andamento.svelte';

  const abas = [['som', 'aba_som', 'ajustes'], ['cortes', 'aba_cortes', 'corta'], ['dub', 'aba_dub', 'bandeira']];

  function tecla(e) {
    const c = e.target;
    if (c.isContentEditable || ['TEXTAREA', 'SELECT'].includes(c.tagName) || (c.tagName === 'INPUT' && !['range', 'checkbox', 'radio'].includes(c.type)) || E.dialogo) return;
    if (e.ctrlKey && e.key.toLowerCase() === 'o') { e.preventDefault(); pede(); return; }
    if (!E.p || e.ctrlKey || e.altKey) {
      if (e.ctrlKey && e.key.toLowerCase() === 'e' && E.p) { e.preventDefault(); E.dialogo = 'exportar'; }
      return;
    }
    const passo = e.shiftKey ? 1 : 5;
    const f = {
      ' ': () => { if (c.tagName === 'BUTTON') c.blur(); toca(); },
      ArrowLeft: () => c.type !== 'range' && vai(E.pos - passo), ArrowRight: () => c.type !== 'range' && vai(E.pos + passo),
      Home: () => vai(0), End: () => vai(E.p.duracao - 0.1),
      Delete: () => { if (E.sel) { corta(E.sel.ini, E.sel.fim); E.sel = null; } }, Backspace: () => { if (E.sel) { devolve(E.sel.ini, E.sel.fim); E.sel = null; } },
      o: () => ouveOriginal(!E.original), l: () => laco(!E.laco), Escape: () => { E.sel = null; laco(false); },
    }[e.key.length === 1 ? e.key.toLowerCase() : e.key];
    if (f && !(c.type === 'range' && e.key.startsWith('Arrow'))) { e.preventDefault(); f(); }
  }
</script>

<svelte:window onkeydown={tecla} oncontextmenu={(e) => { if (!['INPUT', 'TEXTAREA'].includes(e.target.tagName)) e.preventDefault(); }} ondragover={(e) => e.preventDefault()} ondrop={(e) => e.preventDefault()} />

<div class="tudo" class:vazia={!E.lista.length} class:sem={E.lista.length && !E.p}>
  <header class="topo">
    <div class="nome"><Marca t={26} /><h1>{t('app')}</h1></div>
    {#if E.lista.length && E.p}
      <div class="abas" role="tablist">
        {#each abas as [k, r, i]}
          <button role="tab" aria-selected={E.aba === k} onclick={() => (E.aba = k)}><Icone n={i} t={17} />{t(r)}</button>
        {/each}
      </div>
    {/if}
    <div class="acoes">
      <Andamento />
      <button class="b chapado icone" title={t('apoiar')} aria-label={t('apoiar')} onclick={() => (E.dialogo = 'apoio')}><Icone n="xicara" t={20} /></button>
      <button class="b chapado icone" title={t('modelos')} aria-label={t('modelos')} onclick={() => (E.dialogo = 'modelos')}><Icone n="modelos" t={20} /></button>
      <button class="b chapado icone" title={t('configuracoes')} aria-label={t('configuracoes')} onclick={() => (E.dialogo = 'config')}><Icone n="ajustes" t={20} /></button>
      {#if E.p}<button class="b forte" onclick={() => (E.dialogo = 'exportar')}><Icone n="exporta" />{t('exportar')}</button>{/if}
    </div>
  </header>

  {#if !E.lista.length}
    <Vazio />
  {:else}
    <Arquivos />
    <main><Palco /></main>
    {#if E.p}<aside>
        {#if E.aba === 'som'}<Som />{:else if E.aba === 'cortes'}<Cortes />{:else}<Dublagem />{/if}
    </aside>
    <footer>{#key E.atual}<Onda />{/key}</footer>{/if}
  {/if}
</div>

{#if E.soltando && E.lista.length}<div class="solta"><p>{t('soltar_aqui')}</p></div>{/if}

{#if E.dialogo === 'exportar' && E.p}<Exportar />{:else if E.dialogo === 'modelos'}<Modelos />{:else if E.dialogo === 'config'}<Configurar />{:else if E.dialogo === 'apoio'}<Apoio />{/if}

<div class="avisos" aria-live="polite">
  {#each E.avisos as a (a.id)}
    <div class="aviso {a.tipo}">
      <Icone n={a.tipo === 'erro' ? 'aviso' : 'certo'} />
      <p>{a.txt}</p>
      {#if a.acao}<button class="b" onclick={() => mostra(a.acao.arq)}>{a.acao.txt}</button>{/if}
      <button class="b chapado icone" aria-label={t('fechar')} onclick={() => (E.avisos = E.avisos.filter((x) => x.id !== a.id))}><Icone n="fecha" t={16} /></button>
    </div>
  {/each}
</div>

<style>
  .tudo { height: 100%; display: grid; grid-template: 56px minmax(0, 1fr) clamp(214px, 31vh, 320px) / 208px minmax(0, 1fr) 340px; grid-template-areas: 't t t' 'l m a' 'o o o'; }
  .tudo.vazia { grid-template: 56px minmax(0, 1fr) / 1fr; grid-template-areas: 't' 'm'; }
  .tudo.sem { grid-template: 56px minmax(0, 1fr) / 208px minmax(0, 1fr); grid-template-areas: 't t' 'l m'; }
  .topo { grid-area: t; display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; padding: 0 14px 0 18px; gap: 16px; }
  .nome { display: flex; align-items: center; gap: 10px; min-width: 0; }
  h1 { font-size: 16px; font-weight: 750; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .acoes { display: flex; align-items: center; justify-content: flex-end; gap: 4px; grid-column: 3; }
  .acoes .forte { margin-inline-start: 8px; }
  .abas { display: flex; background: var(--painel); border-radius: 10px; padding: 3px; }
  .abas button { display: flex; align-items: center; gap: 7px; padding: 6px 18px; border-radius: 8px; font-weight: 600; color: var(--fraco); }
  .abas button:hover { color: var(--texto); }
  .abas button[aria-selected='true'] { background: var(--painel3); color: var(--texto); }
  main { grid-area: m; min-width: 0; min-height: 0; display: flex; }
  aside { grid-area: a; background: var(--painel); border-start-start-radius: 12px; overflow: hidden; display: flex; flex-direction: column; min-height: 0; }
  footer { grid-area: o; min-width: 0; background: var(--painel); position: relative; }
  .solta { position: fixed; inset: 12px; border: 2px dashed var(--voz); border-radius: 16px; background: rgb(20 13 12 / 0.75); display: grid; place-items: center; z-index: 20; font: 700 26px var(--titulo); color: #fff3e0; pointer-events: none; }
  .avisos { position: fixed; bottom: 18px; inset-inline-end: 18px; display: grid; gap: 8px; z-index: 50; width: min(440px, calc(100vw - 36px)); }
  .aviso { display: flex; align-items: center; gap: 12px; padding: 10px 10px 10px 16px; border-radius: 10px; background: var(--painel3); box-shadow: var(--sombra); animation: entra 0.2s ease-out; }
  .aviso p { flex: 1; user-select: text; overflow-wrap: anywhere; }
  .aviso.erro > :global(svg:first-child) { color: var(--corte); }
  .aviso.certo > :global(svg:first-child) { color: var(--certo); }
  @keyframes entra { from { opacity: 0; transform: translateY(10px); } }
  @media (max-width: 1180px) { .tudo:not(.vazia, .sem) { grid-template-columns: 172px minmax(0, 1fr) 312px; } h1 { font-size: 14px; } }
</style>
