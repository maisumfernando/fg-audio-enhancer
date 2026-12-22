<script>
  import { E, ajusta, salvaCfg, zona, ouveTrecho } from '../estado.svelte.js';
  import { t, numero, tempo } from '../i18n.svelte.js';
  import Fader from '../pecas/Fader.svelte';
  import Icone from '../pecas/Icone.svelte';
  const PADRAO = { voz: 0, sons: 0, ruido: 0, musica: 0, estudio: -1, graves: 0, medios: 0, presenca: 0, brilho: 0, sibilos: 0.25, compressao: 0.25, nivelar: 0.45, respiros: 0.3, alvo: -14, teto: -1 };
  const ESTILOS = {
    auto: PADRAO,
    natural: { ...PADRAO, estudio: 0, sibilos: 0.15, compressao: 0.1, nivelar: 0.3, respiros: 0.1, ruido: 0.06 },
    tutorial: { ...PADRAO, sons: 0.9 },
    locucao: { ...PADRAO, estudio: 1, graves: 2, presenca: 1.5, compressao: 0.6, nivelar: 0.7, respiros: 0.6 },
  };
  const a = $derived(E.p.edicao.ajustes);
  const igual = (e) => Object.keys(PADRAO).every((k) => (a[k] == null || e[k] == null ? a[k] === e[k] : Math.abs(a[k] - e[k]) < 0.005));
  const estilo = $derived(Object.keys(ESTILOS).find((k) => igual(ESTILOS[k])));
  function usa(k) { Object.assign(a, ESTILOS[k]); ajusta(); }
  const pc = (v) => numero(v * 100) + '%';
  const db = (v) => (v > 0 ? '+' : '') + numero(v, 1) + ' dB';
  const ALVOS = [[-14, 'alvo_youtube'], [-16, 'alvo_podcast'], [-23, 'alvo_tv'], [null, 'alvo_nao']];
  const alvoSel = $derived(ALVOS.some(([v]) => v === a.alvo) ? String(a.alvo) : 'outro');
  let aberto = $state(false);
  const ev = $derived(E.p.eventos.map((e, i) => ({ ...e, i, on: E.p.edicao.zonas.some((z) => z.modo === 'sons' && z.ini < e.fim && z.fim > e.ini) })));
  const bipes = $derived(ev.filter((e) => e.tonal));
  function alterna(e) {
    const z = E.p.edicao.zonas;
    if (e.on) { E.p.edicao.zonas = z.filter((q) => !(q.modo === 'sons' && q.ini < e.fim && q.fim > e.ini)); ajusta(); }
    else zona(Math.max(0, e.ini - 0.12), Math.min(E.p.duracao, e.fim + 0.2), 'sons');
  }
  const todos = (liga) => { for (const e of ev.filter((e) => e.tonal && e.on !== liga)) alterna(e); };
  let guardou = $state(false);
  function guarda() { E.cfg.ajustes = $state.snapshot(a); salvaCfg(); guardou = true; setTimeout(() => (guardou = false), 2500); }
</script>

<div class="rola">
  <div class="estilos" role="group" aria-label={t('estilo')}>
    {#each Object.keys(ESTILOS) as k}<button aria-pressed={estilo === k} title={t('estilo_dica.' + k)} onclick={() => usa(k)}>{t('estilo.' + k)}</button>{/each}
  </div>
  <p class="pequeno fraco dica">{t(estilo ? 'estilo_dica.' + estilo : 'estilo_seu')}</p>

  <div class="voz"><span>{t('voz_estudio')}</span>
    <div class="estilos tres" role="group" aria-label={t('voz_estudio')}>
      {#each [[-1, 'voz_auto'], [0, 'so_limpa'], [1, 'estudio']] as [v, k]}<button aria-pressed={a.estudio === v} title={t(k + '_dica')} onclick={() => { a.estudio = v; ajusta(); }}>{t(k)}</button>{/each}
    </div></div>
  <p class="pequeno fraco dica2">{a.estudio < 0 ? t('voz_auto_agora', { v: t(E.p.diag.regenerado > 0.5 ? 'estudio' : 'so_limpa').toLowerCase() }) : t(a.estudio ? 'estudio_dica' : 'so_limpa_dica')}</p>
  <Fader rotulo={t('volume_voz')} bind:v={a.voz} min={-12} max={12} passo={0.5} mostra={db} muda={ajusta} />

  <h3>{t('o_que_volta')}</h3>
  <Fader rotulo={t('sons_ambiente')} bind:v={a.sons} mostra={pc} muda={ajusta} cor="var(--sons)" dica={t('sons_ambiente_dica')} />
  <Fader rotulo={t('ruido_constante')} bind:v={a.ruido} mostra={pc} muda={ajusta} cor="var(--ruido)" dica={t('ruido_constante_dica')} />

  {#if ev.length}
    <div class="cab"><h4>{t('sons_achados', { n: ev.length })}</h4>
      {#if bipes.length > 1}<button class="liga" onclick={() => todos(!bipes.every((e) => e.on))}>{t(bipes.every((e) => e.on) ? 'tirar_bipes' : 'manter_bipes')}</button>{/if}
    </div>
    <p class="pequeno fraco">{t('sons_achados_dica')}</p>
    <ul>
      {#each ev as e (e.i)}
        <li class:on={e.on}>
          <button class="oi" aria-label={t('ouvir')} title={t('ouvir')} onclick={() => ouveTrecho(Math.max(0, e.ini - 0.5), Math.min(E.p.duracao, e.fim + 0.5))}><Icone n="toca" t={14} /></button>
          <span class="num">{tempo(e.ini, 1)}</span><span class="q fraco">{t(e.tonal ? 'som_bipe' : 'som_batida')}</span>
          <label><input type="checkbox" checked={e.on} onchange={() => alterna(e)} />{t('manter')}</label>
        </li>
      {/each}
    </ul>
  {/if}

  <button class="abre" onclick={() => (aberto = !aberto)} aria-expanded={aberto}><h3>{t('acabamento')}</h3><span class:vira={aberto}><Icone n="seta" /></span></button>
  {#if aberto}
    <Fader rotulo={t('graves')} bind:v={a.graves} min={-9} max={9} passo={0.5} mostra={db} muda={ajusta} />
    <Fader rotulo={t('medios')} bind:v={a.medios} min={-9} max={9} passo={0.5} mostra={db} muda={ajusta} />
    <Fader rotulo={t('presenca')} bind:v={a.presenca} min={-9} max={9} passo={0.5} mostra={db} muda={ajusta} />
    <Fader rotulo={t('brilho')} bind:v={a.brilho} min={-9} max={9} passo={0.5} mostra={db} muda={ajusta} />
    <Fader rotulo={t('sibilos')} bind:v={a.sibilos} padrao={0.25} mostra={pc} muda={ajusta} dica={t('sibilos_dica')} />
    <Fader rotulo={t('compressao')} bind:v={a.compressao} padrao={0.25} mostra={pc} muda={ajusta} dica={t('compressao_dica')} />
    <Fader rotulo={t('nivelar')} bind:v={a.nivelar} padrao={0.45} mostra={pc} muda={ajusta} dica={t('nivelar_dica')} />
    <Fader rotulo={t('respiros_baixar')} bind:v={a.respiros} padrao={0.3} mostra={pc} muda={ajusta} />
  {/if}

  <label class="sel"><h3>{t('volume_final')}</h3>
    <select class="campo" value={alvoSel} onchange={(e) => { const v = e.target.value; a.alvo = v === 'null' ? null : v === 'outro' ? -18 : +v; ajusta(); }}>
      {#each ALVOS as [v, k]}<option value={String(v)}>{t(k)}</option>{/each}
      <option value="outro">{t('alvo_outro')}</option>
    </select>
  </label>
  {#if alvoSel === 'outro'}<Fader rotulo="LUFS" bind:v={a.alvo} min={-30} max={-8} passo={0.5} padrao={-14} mostra={(v) => numero(v, 1)} muda={ajusta} />{/if}
</div>
<div class="pe">
  <button class="b" onclick={() => usa('auto')} disabled={estilo === 'auto'}><Icone n="refaz" t={16} />{t('voltar_auto')}</button>
  <button class="b" onclick={guarda} title={t('usar_sempre_dica')}>{t(guardou ? 'guardado' : 'usar_sempre')}</button>
</div>

<style>
  .rola { flex: 1; overflow-y: auto; padding: 14px 18px 18px; }
  h3 { margin: 16px 0 4px; }
  h4 { font-size: 14px; }
  .estilos { display: grid; grid-template-columns: repeat(4, auto); background: var(--fundo); border-radius: 9px; padding: 3px; }
  .estilos button { padding: 6px 4px; border-radius: 7px; font-weight: 600; font-size: 13px; color: var(--fraco); }
  .estilos button:hover { color: var(--texto); }
  .estilos button[aria-pressed='true'] { background: var(--voz); color: var(--sobre-voz); }
  .dica { margin: 8px 0 10px; min-height: 2.8em; }
  .tres { grid-template-columns: repeat(3, 1fr); }
  .voz { display: grid; gap: 6px; }
  .dica2 { margin: 7px 0 8px; }
  .cab { display: flex; justify-content: space-between; align-items: baseline; margin-top: 10px; gap: 8px; }
  .liga { color: var(--sons); font-weight: 600; font-size: 13px; text-align: end; }
  .liga:hover { text-decoration: underline; }
  ul { list-style: none; margin: 6px -8px 0; padding: 0; max-height: 178px; overflow-y: auto; }
  li { display: flex; align-items: center; gap: 9px; padding: 3px 8px; border-radius: 7px; }
  li:hover { background: var(--painel2); }
  .q { flex: 1; }
  .oi { width: 24px; height: 24px; display: grid; place-items: center; border-radius: 6px; color: var(--sons); }
  .oi:hover { background: var(--painel3); }
  li label { display: flex; gap: 6px; align-items: center; cursor: pointer; }
  li input { accent-color: var(--sons); width: 15px; height: 15px; margin: 0; }
  .abre { width: 100%; display: flex; justify-content: space-between; align-items: center; margin-top: 12px; }
  .abre h3 { margin: 6px 0; }
  .abre span { transition: transform 0.15s; display: grid; }
  .vira { transform: rotate(180deg); }
  .sel { display: block; }
  .pe { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; padding: 10px 18px; background: var(--painel2); }
  .pe .b { background: var(--painel3); font-size: 13px; padding: 6px 8px; line-height: 1.2; }
</style>
