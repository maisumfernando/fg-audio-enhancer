<script>
  import { E, faz, salvaCfg, tenta, etapa, cancela, explica, avisa } from '../estado.svelte.js';
  import { chama, abreUrl } from '../api.js';
  import { t, tamanho, numero, existe } from '../i18n.svelte.js';
  import Dialogo from '../pecas/Dialogo.svelte';
  import Icone from '../pecas/Icone.svelte';
  let cat = $state(null), vendo = $state(false), func = $state('transcricao'), q = $state(''), achados = $state(null), procurando = $state(false), escolha = $state(null);
  const le = async (atualiza) => { vendo = atualiza; const r = await tenta(() => chama('modelos', { atualiza })); vendo = false; if (r) { cat = r; if (atualiza) avisa(r.erro ? explica(r.erro) : t('catalogo_em_dia'), r.erro ? 'erro' : 'certo'); } };
  le(false);
  const baixando = (id) => E.tarefas.find((x) => x.t.tarefa === 'baixa' && x.t.modelo === id && (x.estado === 'rodando' || x.estado === 'fila'));
  let nb = 0;
  $effect(() => { const n = E.tarefas.filter((x) => x.t.tarefa === 'baixa' && x.estado === 'pronto').length; if (n !== nb) { nb = n; le(false); } });
  const FUN = ['tratamento', 'transcricao', 'traducao', 'voz'];
  const usa = { transcricao: 'transcricao', traducao: 'traducao', voz: 'voz' };
  const emUso = (m) => (usa[m.funcao] ? E.cfg[usa[m.funcao]] === m.id : m.padrao);
  function escolheM(m) { E.cfg[usa[m.funcao]] = m.id; salvaCfg(); if (!m.pronto) faz({ tarefa: 'baixa', modelo: m.id }); }
  async function busca() { procurando = true; achados = null; escolha = null; achados = await tenta(() => chama('modelo_busca', { q, funcao: func })); procurando = false; }
  async function abre(a) { escolha = { repo: a.repo, licenca: a.licenca, arqs: null }; const v = await tenta(() => chama('modelo_arquivos', { repo: a.repo, funcao: func })); if (escolha?.repo === a.repo) escolha.arqs = v || []; }
  async function poe(arquivo) { const id = await tenta(() => chama('modelo_registra', { repo: escolha.repo, licenca: escolha.licenca, funcao: func, arquivo })); if (id) { escolha = null; le(false); } }
  const res = (m) => (existe('modelo.' + m.id) ? t('modelo.' + m.id) : m.resumo);
</script>

<Dialogo titulo={t('modelos')} largura={820}>
  <div class="topo"><p class="fraco">{t('modelos_texto')}</p><button class="b" disabled={vendo} onclick={() => le(true)}><Icone n="refaz" t={16} />{t(vendo ? 'procurando' : 'procurar_atualizacoes')}</button></div>
  {#if cat}
    {#each FUN as f}
      {@const v = cat.itens.filter((m) => m.funcao === f)}
      {#if v.length}
        <h3>{t('funcao.' + f)}</h3>
        <ul>
          {#each v as m (m.id)}
            {@const x = baixando(m.id)}
            <li class:uso={emUso(m)}>
              <div class="i">
                <strong>{m.nome}</strong>{#if emUso(m)}<span class="tag">{t('em_uso')}</span>{/if}
                <p class="pequeno fraco">{res(m)}</p>
                <p class="pequeno fraco">{m.autor}, <button class="lk" onclick={() => abreUrl(m.pagina)}>{m.licenca}</button>{m.comercial ? `, ${t('uso_comercial')}` : ''}, {tamanho(m.bytes)}</p>
                {#if x}<div class="barra"><span style:width="{x.prog * 100}%"></span></div>{/if}
              </div>
              <div class="ac">
                {#if x}<span class="num pequeno">{Math.round(x.prog * 100)}%</span><button class="b" onclick={() => cancela(x.id)}>{t('cancelar')}</button>
                {:else}
                  {#if !m.pronto}<button class="b" onclick={() => faz({ tarefa: 'baixa', modelo: m.id })}><Icone n="baixa" t={16} />{t('baixar')}</button>{/if}
                  {#if usa[f] && !emUso(m)}<button class="b" onclick={() => escolheM(m)}>{t('usar_este')}</button>{/if}
                  {#if m.pronto}<button class="b chapado icone" title={t('apagar_disco')} aria-label={t('apagar_disco')} onclick={async () => { await tenta(() => chama('modelo_apaga', { id: m.id })); le(false); }}><Icone n="lixo" t={17} /></button>{/if}
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    {/each}
  {/if}

  <h3>{t('buscar_novos')}</h3>
  <p class="fraco pequeno">{t('buscar_novos_texto')}</p>
  <form onsubmit={(e) => { e.preventDefault(); busca(); }}>
    <select class="campo" bind:value={func} aria-label={t('funcao')} onchange={() => { achados = null; escolha = null; }}><option value="transcricao">{t('funcao.transcricao')}</option><option value="traducao">{t('funcao.traducao')}</option></select>
    <input class="campo" bind:value={q} placeholder={t('buscar_ex')} aria-label={t('buscar_novos')} />
    <button class="b" disabled={procurando}><Icone n="busca" t={16} />{t(procurando ? 'procurando' : 'buscar')}</button>
  </form>
  {#if achados}
    {#if !achados.length}<p class="fraco">{t('nada_achado')}</p>{/if}
    <ul>
      {#each achados as a (a.repo)}
        <li class="ach">
          <div class="i"><strong>{a.repo}</strong><p class="pequeno fraco num">{a.licenca || t('sem_licenca')}, {t('baixado_vezes', { n: numero(a.baixados) })}, {a.atualizado.slice(0, 10)}</p>
            {#if a.comercial !== true}<p class="pequeno al"><Icone n="aviso" t={14} />{t(a.comercial === false ? 'nao_comercial' : 'licenca_duvida')}</p>{/if}
            {#if escolha?.repo === a.repo}
              {#if !escolha.arqs}<p class="pequeno">{t('procurando')}</p>{:else if !escolha.arqs.length}<p class="pequeno">{t('sem_arquivo_util')}</p>{:else}
                <div class="aq">{#each escolha.arqs as f}<button class="b" onclick={() => poe(f)}><Icone n="baixa" t={15} />{f.nome}<span class="fraco num">{tamanho(f.bytes)}</span></button>{/each}</div>
              {/if}
            {/if}
          </div>
          <div class="ac"><button class="b chapado" onclick={() => abreUrl('https://huggingface.co/' + a.repo)}>{t('ver_pagina')}</button>{#if escolha?.repo !== a.repo}<button class="b" disabled={a.comercial === false} onclick={() => abre(a)}>{t('escolher_arquivo')}</button>{/if}</div>
        </li>
      {/each}
    </ul>
  {/if}
</Dialogo>

<style>
  .topo { display: flex; gap: 20px; align-items: flex-start; justify-content: space-between; }
  .topo .b { flex: none; }
  h3 { margin: 22px 0 6px; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  li { display: flex; align-items: center; gap: 14px; padding: 10px 12px; border-radius: 10px; }
  li.uso { background: var(--painel2); }
  li:not(.uso):hover { background: var(--painel2); }
  .i { flex: 1; min-width: 0; user-select: text; }
  .tag { margin-inline-start: 8px; font-size: 12px; font-weight: 650; color: var(--sobre-voz); background: var(--voz); padding: 1px 8px; border-radius: 5px; }
  .ac { display: flex; align-items: center; gap: 6px; flex: none; }
  .uso .b, .ach .b:not(.chapado) { background: var(--painel3); }
  .lk { text-decoration: underline; text-underline-offset: 3px; }
  .barra { height: 5px; border-radius: 3px; background: var(--fundo); margin-top: 8px; overflow: hidden; }
  .barra span { display: block; height: 100%; background: var(--voz); }
  form { display: grid; grid-template-columns: 180px 1fr auto; gap: 8px; margin: 10px 0; }
  .al { display: flex; gap: 6px; align-items: center; color: var(--corte); }
  .aq { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
  .aq .b { font-size: 13px; overflow-wrap: anywhere; }
</style>
