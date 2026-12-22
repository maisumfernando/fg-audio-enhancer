<script>
  // As falas da dublagem: original e tradução lado a lado, para ouvir e corrigir.
  import { E, vai, faz, tenta, andando } from '../estado.svelte.js';
  import { chama } from '../api.js';
  import { t, tempo, nomeIdioma, numero } from '../i18n.svelte.js';
  import Icone from '../pecas/Icone.svelte';
  const d = $derived(E.p.dublagens.find((d) => d.idioma === E.dubVer));
  const x = $derived(andando(E.atual, 'dubla'));
  const mudou = $derived(d?.traduzida && !d.falada && d.linhas.some((l) => l.audio));
  let som, tocando = $state(-1);
  async function ouve(i) {
    som?.pause();
    if (tocando === i) { tocando = -1; return; }
    const b = await tenta(() => chama('dub_ouve', { id: E.atual, idioma: d.idioma, linha: i }));
    if (!b) return;
    const u = URL.createObjectURL(new Blob([b], { type: 'audio/wav' }));
    som = new Audio(u);
    tocando = i;
    som.onended = () => { tocando = -1; URL.revokeObjectURL(u); };
    som.play().catch(() => (tocando = -1));
  }
  async function troca(i, txt) {
    txt = txt.trim();
    if (!txt || txt === d.linhas[i].txt) return;
    const r = await tenta(() => chama('dub_texto', { id: E.atual, idioma: d.idioma, linha: i, txt }));
    if (r) E.p.dublagens = E.p.dublagens.map((q) => (q.idioma === r.idioma ? r : q));
  }
  const falta = $derived(d ? d.linhas.filter((l) => !l.audio).length : 0);
  function gera() { faz({ tarefa: 'dubla', arq: E.atual, idiomas: [d.idioma], com_cortes: E.p.cortes.length > 0 && (E.cfg.exportacao?.dub?.cortes ?? true), so_traduz: false }); }
  async function apaga() { await tenta(() => chama('dub_apaga', { id: E.atual, idioma: d.idioma })); E.p.dublagens = E.p.dublagens.filter((q) => q.idioma !== d.idioma); E.dubVer = E.p.dublagens[0]?.idioma ?? null; }
  const alto = (n) => { const f = () => { n.style.height = 'auto'; n.style.height = n.scrollHeight + 'px'; }; f(); n.addEventListener('input', f); const o = new ResizeObserver(f); o.observe(n.parentElement); return { destroy: () => o.disconnect() }; };
</script>

<section>
  {#if !d}
    <div class="vazio">
      <h2>{t('dub_vazio_titulo')}</h2>
      <p class="fraco">{t('dub_vazio')}</p>
    </div>
  {:else}
    <div class="cab">
      <select class="campo" bind:value={E.dubVer} aria-label={t('idioma')}>
        {#each E.p.dublagens as q (q.idioma)}<option value={q.idioma}>{nomeIdioma(q.idioma)}</option>{/each}
      </select>
      <span class="meio"></span>
      {#if d.traduzida && falta && !x}<button class="b forte" onclick={gera}><Icone n="som" t={16} />{t(mudou ? 'gerar_mudadas' : 'gerar_vozes', { n: falta })}</button>{/if}
      <button class="b chapado icone" title={t('dub_apagar')} aria-label={t('dub_apagar')} disabled={!!x} onclick={apaga}><Icone n="lixo" /></button>
    </div>
    <ol>
      {#each d.linhas as l, i (i)}
        <li class:agora={E.pos >= l.ini && E.pos < l.fim && !E.p.cortes.length}>
          <button class="h num pequeno" onclick={() => vai(l.ini)} title={t('ir_para')}>{tempo(l.ini, 1)}</button>
          <div class="t">
            <p class="o fraco" dir="auto">{l.orig}</p>
            <textarea rows="1" dir="auto" lang={d.idioma} use:alto value={l.txt} disabled={!!x} aria-label={t('traducao')} onchange={(e) => troca(i, e.target.value)}></textarea>
            {#if l.aviso}<p class="av pequeno"><Icone n="aviso" t={14} />{t('linha.' + l.aviso)}</p>{/if}
          </div>
          <button class="b icone" disabled={!l.audio} aria-label={t('ouvir')} title={l.audio ? `${t('ouvir')} (${numero(l.dur, 1)} s)` : t('sem_voz_ainda')} onclick={() => ouve(i)}><Icone n={tocando === i ? 'pausa' : 'toca'} t={16} /></button>
        </li>
      {/each}
    </ol>
  {/if}
</section>

<style>
  section { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--painel); border-radius: 12px; overflow: hidden; }
  .vazio { margin: auto; max-width: 440px; display: grid; gap: 10px; text-align: center; padding: 20px; }
  .cab { display: flex; align-items: center; gap: 8px; padding: 8px 10px 8px 14px; }
  .cab select { width: auto; min-width: 190px; }
  .meio { flex: 1; }
  ol { list-style: none; margin: 0; padding: 0 8px 24px; overflow-y: auto; flex: 1; }
  li { display: grid; grid-template-columns: 58px 1fr auto; gap: 8px; padding: 8px 6px; border-radius: 8px; content-visibility: auto; contain-intrinsic-size: auto 74px; }
  li:hover, .agora { background: var(--painel2); }
  .h { color: var(--fraco); align-self: start; padding: 3px 2px; text-align: start; }
  .h:hover { color: var(--voz); }
  .o { font-size: 13px; user-select: text; }
  textarea { width: 100%; resize: none; overflow: hidden; background: none; border: 1px solid transparent; border-radius: 6px; margin: 1px -7px 0; padding: 3px 6px; font-size: 15px; line-height: 1.4; user-select: text; }
  textarea:hover:not(:disabled) { border-color: var(--linha); }
  textarea:focus { background: var(--fundo); border-color: var(--voz); outline: 0; }
  .av { display: flex; gap: 6px; align-items: center; color: var(--corte); }
  li .b { align-self: center; background: var(--painel3); }
</style>
