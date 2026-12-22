<script>
  // A transcrição é também a mesa de corte: selecionar palavras corta ou devolve o pedaço do vídeo.
  import { E, vai, corta, devolve, faz, andando, etapa, tenta, ouveTrecho } from '../estado.svelte.js';
  import { chama } from '../api.js';
  import { t, tempo } from '../i18n.svelte.js';
  import Icone from '../pecas/Icone.svelte';
  const pal = $derived(E.p.edicao.palavras);
  const itens = $derived(E.p.edicao.itens);
  const x = $derived(andando(E.atual, 'transcreve', 'revisa_erros'));
  const fora = $derived.by(() => {
    const k = E.p.cortes;
    let i = 0;
    return pal.map((p) => {
      const m = (p.ini + p.fim) / 2;
      while (i < k.length && k[i][1] < m) i++;
      return i < k.length && m >= k[i][0];
    });
  });
  const sug = $derived.by(() => {
    const v = {};
    for (const i of itens) if (!i.ativo && i.pal) for (let k = i.pal[0]; k < i.pal[1]; k++) v[k] = i.motivo;
    return v;
  });
  const par = $derived.by(() => {
    const v = [];
    let ini = 0;
    for (let i = 1; i <= pal.length; i++)
      if (i === pal.length || (/[.!?…。？！]$/.test(pal[i - 1].txt) && (pal[i].ini - pal[i - 1].fim > 0.7 || i - ini > 45)) || i - ini > 110) { v.push([ini, i]); ini = i; }
    return v;
  });
  const cjk = $derived(/^(ja|zh|th)/.test(E.p.edicao.idioma_fala));
  let caixa = $state(), sel = $state(null), puxa = false, edita = $state(null), busca = $state('');
  let atual = -1;
  $effect(() => {
    const p = E.pos;
    if (!caixa) return;
    let a = 0, b = pal.length;
    while (a < b) { const m = (a + b) >> 1; if (pal[m].ini <= p + 0.02) a = m + 1; else b = m; }
    const k = a - 1;
    if (k === atual) return;
    caixa.querySelector('.agora')?.classList.remove('agora');
    const e = caixa.querySelector(`[data-i="${k}"]`);
    e?.classList.add('agora');
    if (E.tocando && e) { const r = e.getBoundingClientRect(), q = caixa.getBoundingClientRect(); if (r.bottom > q.bottom - 40 || r.top < q.top) caixa.scrollTo({ top: caixa.scrollTop + r.top - q.top - q.height / 3, behavior: 'smooth' }); }
    atual = k;
  });
  const idx = (e) => { const s = e.target.closest?.('[data-i]'); return s ? +s.dataset.i : null; };
  function desce(e) { if (edita != null || e.button) return; const i = idx(e); if (i == null) { sel = null; return; } puxa = true; sel = e.shiftKey && sel ? { a: sel.a, b: i } : { a: i, b: i }; }
  function passa(e) { if (puxa) { const i = idx(document.elementFromPoint(e.clientX, e.clientY) ? { target: document.elementFromPoint(e.clientX, e.clientY) } : e); if (i != null) sel = { a: sel.a, b: i }; } }
  function sobe() { if (!puxa) return; puxa = false; if (sel.a === sel.b) vai(pal[sel.a].ini); }
  const s = $derived(sel ? [Math.min(sel.a, sel.b), Math.max(sel.a, sel.b) + 1] : null);
  const algumFora = $derived(s && fora.slice(...s).some(Boolean));
  function tira() { corta(pal[s[0]].ini, pal[s[1] - 1].fim, [s[0], s[1]], pal.slice(...s).map((p) => p.txt).join(' ')); sel = null; }
  function traz() { devolve(pal[s[0]].ini, pal[s[1] - 1].fim); sel = null; }
  function tecla(e) {
    if (!s || edita != null || E.dialogo || e.target.tagName === 'INPUT') return;
    if (e.key === 'Delete') { e.stopPropagation(); e.preventDefault(); algumFora ? null : tira(); }
    if (e.key === 'Backspace') { e.stopPropagation(); e.preventDefault(); if (algumFora) traz(); }
    if (e.key === 'Escape') sel = null;
  }
  function grava(e, i) {
    const v = e.target.value.trim();
    edita = null;
    if (v && v !== pal[i].txt) { pal[i].txt = v; pal[i].conf = 1; tenta(() => chama('palavras', { id: E.atual, palavras: $state.snapshot(pal) })); }
  }
  const acha = $derived(busca.trim().length > 1 ? busca.trim().toLowerCase() : '');
  function proximo() {
    const n = pal.length;
    const de = atual + 1;
    for (let k = 0; k < n; k++) { const i = (de + k) % n; if (pal[i].txt.toLowerCase().includes(acha)) { vai(pal[i].ini); caixa.querySelector(`[data-i="${i}"]`)?.scrollIntoView({ block: 'center' }); return; } }
  }
</script>

<svelte:window onpointerup={sobe} onkeydowncapture={tecla} />

<section>
  {#if !pal.length}
    <div class="vazio">
      <h2>{t('texto_vazio_titulo')}</h2>
      <p class="fraco">{t('texto_vazio')}</p>
      {#if x}<p class="num"><strong>{etapa(x)} {Math.round(x.prog * 100)}%</strong></p>
      {:else}<button class="b forte" onclick={() => faz({ tarefa: 'transcreve', arq: E.atual, idioma: '' })}><Icone n="varinha" />{t('transcrever')}</button>{/if}
    </div>
  {:else}
    <div class="cab">
      <label class="busca"><Icone n="busca" t={16} /><input placeholder={t('procurar_texto')} bind:value={busca} onkeydown={(e) => e.key === 'Enter' && acha && proximo()} /></label>
      {#if s}
        <div class="acao">
          <button class="b" onclick={() => ouveTrecho(pal[s[0]].ini, pal[s[1] - 1].fim)}><Icone n="toca" t={15} />{t('ouvir')}</button>
          {#if algumFora}<button class="b" onclick={traz}><Icone n="volta" t={15} />{t('trazer')}</button>
          {:else}<button class="b perigo" onclick={tira}><Icone n="corta" t={15} />{t('cortar')}</button>{/if}
        </div>
      {:else}<span class="pequeno fraco">{t('texto_dica')}</span>{/if}
    </div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="txt" bind:this={caixa} onpointerdown={desce} onpointermove={passa} dir="auto">
      {#each par as [a, b] (a)}
        <div class="par">
          <span class="h num pequeno">{tempo(pal[a].ini)}</span>
          <p dir="auto">{#each pal.slice(a, b) as p, k}{@const i = a + k}{#if edita === i}<!-- svelte-ignore a11y_autofocus --><input class="ed" autofocus value={p.txt} style:width="{p.txt.length + 3}ch" onblur={(e) => grava(e, i)} onkeydown={(e) => { if (e.key === 'Enter') e.target.blur(); if (e.key === 'Escape') { edita = null; e.stopPropagation(); } }} />{:else}<!-- svelte-ignore a11y_no_static_element_interactions --><span data-i={i} class:fora={fora[i]} class:sug={sug[i]} class:duv={p.conf < 0.5} class:sel={s && i >= s[0] && i < s[1]} class:ach={acha && p.txt.toLowerCase().includes(acha)} title={fora[i] ? t('cortado') : sug[i] ? t('sugestao_de', { m: t('motivo.' + sug[i]) }) : p.conf < 0.5 ? t('conferir_palavra') : null} ondblclick={() => (edita = i)}>{p.txt}</span>{/if}{cjk ? '' : ' '}{/each}</p>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  section { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--painel); border-radius: 12px; overflow: hidden; }
  .vazio { margin: auto; max-width: 420px; display: grid; justify-items: center; gap: 12px; text-align: center; padding: 20px; }
  .cab { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 8px 10px 8px 14px; min-height: 50px; }
  .busca { flex: 0 1 200px; display: flex; align-items: center; gap: 8px; color: var(--fraco); min-width: 0; }
  .busca input { background: none; border: 0; outline: 0; width: 100%; color: var(--texto); user-select: text; min-width: 0; }
  .acao { display: flex; gap: 6px; flex: none; }
  .acao .b { white-space: nowrap; }
  .txt { flex: 1; overflow-y: auto; padding: 2px 16px 30px; cursor: text; font-size: 15.5px; line-height: 1.75; }
  .par { display: grid; grid-template-columns: 46px 1fr; gap: 6px; content-visibility: auto; contain-intrinsic-size: auto 80px; margin-bottom: 10px; }
  .h { color: var(--fraco); padding-top: 4px; }
  .par p { max-width: 78ch; }
  span[data-i] { border-radius: 4px; padding: 1px 0; }
  span[data-i]:hover { background: var(--painel3); }
  .fora { color: var(--corte); text-decoration: line-through; opacity: 0.62; }
  .sug { box-shadow: inset 0 -2px 0 var(--corte); }
  .duv { text-decoration: underline dotted var(--fraco); text-underline-offset: 4px; }
  .fora.duv { text-decoration: line-through; }
  .sel { background: var(--voz) !important; color: var(--sobre-voz); opacity: 1; }
  .ach { background: var(--sons); color: var(--sobre-sons); }
  .txt :global(.agora) { background: var(--painel3); box-shadow: 0 0 0 3px var(--painel3); }
  .txt :global(.agora.sel) { box-shadow: none; }
  .ed { font: inherit; background: var(--fundo); border: 1px solid var(--voz); border-radius: 4px; padding: 0 4px; user-select: text; }
</style>
