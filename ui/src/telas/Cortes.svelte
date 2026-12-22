<script>
  import { E, sugere, itens, faz, andando, etapa, salvaCfg, tenta, avisa } from '../estado.svelte.js';
  import { chama, escolheDestino, mostra } from '../api.js';
  import { t, tempo, numero, nomeIdioma } from '../i18n.svelte.js';
  import Fader from '../pecas/Fader.svelte';
  import Chave from '../pecas/Chave.svelte';
  import Icone from '../pecas/Icone.svelte';
  const ed = $derived(E.p.edicao);
  const r = $derived(ed.regras);
  const tem = $derived(ed.palavras.length > 0);
  const x = $derived(andando(E.atual, 'transcreve', 'revisa_erros'));
  const fora = $derived(E.p.cortes.reduce((a, c) => a + c[1] - c[0], 0));
  const GRUPOS = [['silencios', 'silencio'], ['respiros', 'respiro'], ['hesitacoes', 'hesitacao'], ['muletas', 'muleta'], ['repeticoes', 'repeticao'], ['recomecos', 'recomeco']];
  const conta = $derived.by(() => { const v = {}; for (const i of ed.itens) { v[i.motivo] ??= [0, 0]; v[i.motivo][i.ativo ? 0 : 1]++; } return v; });
  const lado = (m) => (conta[m] ? `${conta[m][0]}${conta[m][1] ? ` +${conta[m][1]}` : ''}` : '0');
  let extras = $state(''), aberto = $state(false), ver = $state(''), desfaz = $state(null);
  $effect(() => { extras = r.extras.join(', '); });
  const sg = (v) => numero(v, 2) + ' s';
  function restaura() { desfaz = $state.snapshot(ed.itens); for (const i of ed.itens) i.ativo = false; itens(); }
  function refaz() { ed.itens = desfaz; desfaz = null; itens(); }
  const lista = $derived(ed.itens.filter((i) => i.motivo === ver));
  async function legenda(tipo) {
    const base = E.p.info.nome.replace(/\.[^.]+$/, ''), pasta = await chama('pasta_padrao', { id: E.atual });
    const d = await escolheDestino(`${pasta}${pasta.includes('\\') ? '\\' : '/'}${base}.${tipo}`, tipo.toUpperCase(), tipo);
    if (d && (await tenta(async () => { await chama('texto_exporta', { id: E.atual, destino: d, tipo, cortes: E.p.cortes.length > 0 }); return true; }))) avisa(t('salvo', { a: d.split(/[\\/]/).pop() }), 'certo', { txt: t('mostrar_pasta'), arq: d });
  }
  const LINGUAS = ['pt', 'en', 'es', 'fr', 'de', 'it', 'nl', 'pl', 'ru', 'uk', 'sv', 'da', 'fi', 'cs', 'ro', 'hu', 'el', 'hi', 'zh', 'ja', 'ko', 'ar', 'id', 'tr', 'vi'];
</script>

<div class="rola">
  {#if !tem}
    <h3 class="p">{t('cortes_intro_titulo')}</h3>
    <p class="fraco">{t('cortes_intro')}</p>
    <p class="fraco">{t('cortes_manual')}</p>
    {#if x}<p class="num"><strong>{etapa(x)} {Math.round(x.prog * 100)}%</strong></p>{/if}
  {:else}
    <div class="resumo">
      <span class="g num">{tempo(E.p.duracao - fora)}</span>
      <span class="fraco num">{t('cortes_resumo', { a: tempo(E.p.duracao), b: tempo(fora) })}</span>
      <div class="barra" aria-hidden="true"><span style:width="{(1 - fora / E.p.duracao) * 100}%"></span></div>
    </div>
    {#each GRUPOS as [k, m]}
      <div class="lin">
        <Chave bind:v={r[k]} rotulo={t('grupo.' + k)} dica={t('grupo_dica.' + k)} muda={sugere} cor="var(--corte)" />
        <button class="num" class:ab={ver === m} disabled={!conta[m]} title={t('ver_lista')} onclick={() => (ver = ver === m ? '' : m)}>{lado(m)}<Icone n="seta" t={14} /></button>
      </div>
      {#if ver === m}
        <ul>
          {#each lista as i (i.id)}
            <li><label><input type="checkbox" bind:checked={i.ativo} onchange={itens} /><span class="num">{tempo(i.ini, 1)}</span><span class="tx">{i.txt || sg(i.fim - i.ini)}</span></label>
              <button aria-label={t('ouvir')} title={t('ouvir')} onclick={() => { chama('vai', { s: Math.max(0, i.ini - 1.2) }); chama('toca', { liga: true }); }}><Icone n="toca" t={13} /></button></li>
          {/each}
        </ul>
      {/if}
    {/each}
    <button class="b largo ia" disabled={!!x} onclick={() => faz({ tarefa: 'revisa_erros', arq: E.atual })}><Icone n="varinha" t={17} />{x ? `${etapa(x)} ${Math.round(x.prog * 100)}%` : t('revisar_ia')}</button>
    <p class="pequeno fraco">{t('revisar_ia_dica')}</p>

    <button class="abre" onclick={() => (aberto = !aberto)} aria-expanded={aberto}><h3>{t('ajuste_fino')}</h3><span class:vira={aberto}><Icone n="seta" /></span></button>
    {#if aberto}
      <Fader rotulo={t('silencio_min')} bind:v={r.min_silencio} min={0.2} max={2.5} passo={0.05} padrao={0.55} mostra={sg} muda={sugere} cor="var(--corte)" />
      <Fader rotulo={t('folga_depois')} bind:v={r.folga_depois} min={0} max={0.6} passo={0.01} padrao={0.14} mostra={sg} muda={sugere} cor="var(--corte)" />
      <Fader rotulo={t('folga_antes')} bind:v={r.folga_antes} min={0} max={0.6} passo={0.01} padrao={0.1} mostra={sg} muda={sugere} cor="var(--corte)" />
      <Fader rotulo={t('sensibilidade')} bind:v={r.sensibilidade} min={18} max={48} passo={1} padrao={32} mostra={(v) => `−${numero(v)} dB`} muda={sugere} cor="var(--corte)" dica={t('sensibilidade_dica')} />
      <label class="cx">{t('palavras_extras')}<input class="campo" bind:value={extras} placeholder={t('palavras_extras_ex')} onchange={() => { r.extras = extras.split(',').map((q) => q.trim()).filter(Boolean); sugere(); }} /></label>
      <button class="b largo" onclick={() => { E.cfg.regras = $state.snapshot(r); salvaCfg(); avisa(t('guardado'), 'certo'); }}>{t('usar_sempre')}</button>
    {/if}

    <h3 class="p">{t('texto_e_legenda')}</h3>
    <div class="tres"><button class="b" onclick={() => legenda('srt')}>SRT</button><button class="b" onclick={() => legenda('vtt')}>VTT</button><button class="b" onclick={() => legenda('txt')}>{t('texto')}</button></div>
    <label class="cx">{t('idioma_falado')}
      <select class="campo" value={ed.idioma_fala.slice(0, 2)} onchange={(e) => faz({ tarefa: 'transcreve', arq: E.atual, idioma: e.target.value })} disabled={!!x}>
        {#each LINGUAS as l}<option value={l}>{nomeIdioma(l)}</option>{/each}
      </select>
    </label>
    <p class="pequeno fraco">{t('idioma_falado_dica')}</p>
  {/if}
</div>
{#if ed.itens.length}
  <div class="pe">
    {#if desfaz && !ed.itens.some((i) => i.ativo)}<button class="b largo" onclick={refaz}><Icone n="refaz" t={16} />{t('refazer_cortes')}</button>
    {:else}<button class="b largo" onclick={restaura} disabled={!E.p.cortes.length}><Icone n="volta" t={16} />{t('desfazer_cortes')}</button>{/if}
  </div>
{/if}

<style>
  .rola { flex: 1; overflow-y: auto; padding: 16px 18px 18px; display: flex; flex-direction: column; gap: 4px; }
  .rola > :global(*) { flex: none; }
  .p { margin: 14px 0 4px; }
  .p:first-child { margin-top: 0; }
  p + p { margin-top: 8px; }
  .resumo { margin-bottom: 10px; display: grid; gap: 2px; }
  .g { font: 750 34px/1.1 var(--titulo); }
  .barra { height: 6px; border-radius: 3px; background: var(--corte); overflow: hidden; margin-top: 6px; }
  .barra span { display: block; height: 100%; background: var(--voz); transition: width 0.25s; box-shadow: 2px 0 0 var(--painel); }
  .lin { display: grid; grid-template-columns: 1fr auto; align-items: center; }
  .lin > button { display: flex; align-items: center; gap: 4px; padding: 4px 4px 4px 9px; border-radius: 6px; color: var(--fraco); }
  .lin > button:hover:not(:disabled), .ab { background: var(--painel2); color: var(--texto) !important; }
  ul { list-style: none; margin: 0 -6px 6px; padding: 4px; max-height: 190px; overflow-y: auto; background: var(--fundo); border-radius: 8px; }
  li { display: flex; align-items: center; border-radius: 6px; }
  li:hover { background: var(--painel2); }
  li label { flex: 1; min-width: 0; display: flex; gap: 8px; align-items: center; padding: 4px 8px; cursor: pointer; }
  li input { accent-color: var(--corte); width: 15px; height: 15px; margin: 0; flex: none; }
  .tx { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fraco); }
  li > button { padding: 6px; border-radius: 6px; color: var(--fraco); }
  li > button:hover { color: var(--texto); }
  .ia { margin: 12px 0 4px; }
  .abre { width: 100%; display: flex; justify-content: space-between; align-items: center; margin-top: 12px; }
  .abre span { transition: transform 0.15s; display: grid; }
  .vira { transform: rotate(180deg); }
  .cx { display: grid; gap: 5px; margin: 8px 0; }
  .tres { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; margin-bottom: 6px; }
  .pe { padding: 10px 18px; background: var(--painel2); }
  .pe .b { background: var(--painel3); }
</style>
