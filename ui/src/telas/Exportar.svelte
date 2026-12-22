<script>
  import { E, faz, salvaCfg } from '../estado.svelte.js';
  import { chama, escolhePasta } from '../api.js';
  import { t, tempo, leTempo, numero } from '../i18n.svelte.js';
  import Dialogo from '../pecas/Dialogo.svelte';
  import Chave from '../pecas/Chave.svelte';
  import Icone from '../pecas/Icone.svelte';
  const video = !!E.p.info.video;
  const g = E.cfg.exportacao?.normal ?? {};
  let video2 = $state(video && g.video !== false), audio = $state(video ? !!g.audio : true), formato = $state(g.formato ?? 'mp3'), kbps = $state(g.kbps ?? 320), taxa = $state(g.taxa ?? 0);
  let cortes = $state(E.p.cortes.length > 0), exato = $state(!!g.exato), manter = $state(!!g.manter);
  let qual = $state(E.sel ? 'sel' : E.p.edicao.partes.length ? 'partes' : 'tudo');
  let de = $state(tempo(E.sel?.ini ?? 0, 1)), ate = $state(tempo(E.sel?.fim ?? Math.min(120, E.p.duracao), 1));
  let nome = $state(E.p.info.nome.replace(/\.[^.]+$/, '') + ' ' + t('sufixo')), pasta = $state(''), previa = $state(null);
  chama('pasta_padrao', { id: E.atual }).then((p) => (pasta = p));
  const D = E.p.duracao;
  const trechos = $derived.by(() => {
    if (qual === 'tudo') return [{ nome: '', t: null }];
    if (qual === 'partes') return E.p.edicao.partes.map((p, i) => ({ nome: p.nome || t('parte_n', { n: i + 1 }), t: [p.ini, p.fim] }));
    const a = leTempo(de), b = leTempo(ate);
    return a == null || b == null || b - a < 0.05 || a >= D ? [] : [{ nome: '', t: [Math.max(0, a), Math.min(b, D)] }];
  });
  const corta = $derived(video && video2 && (qual !== 'tudo' || (cortes && E.p.cortes.length > 0)));
  $effect(() => {
    const v = trechos, c = cortes;
    previa = null;
    if (!corta || !v.length) return;
    const h = setTimeout(async () => {
      const r = await Promise.all(v.map((q) => chama('previa_corte', { id: E.atual, de: q.t?.[0] ?? 0, ate: q.t?.[1] ?? D, cortes: c }))).catch(() => null);
      if (r) previa = r.reduce((a, b) => ({ ideal: a.ideal + b.ideal, copia: a.copia + b.copia, exato: a.exato + b.exato, regravado: a.regravado + b.regravado, gop: Math.max(a.gop, b.gop), pode_exato: a.pode_exato && b.pode_exato }));
    }, 150);
    return () => clearTimeout(h);
  });
  const ideal = $derived.by(() => trechos.reduce((a, q) => {
    const [i, f] = q.t ?? [0, D];
    return a + f - i - (cortes ? E.p.cortes.reduce((s, c) => s + Math.max(0, Math.min(f, c[1]) - Math.max(i, c[0])), 0) : 0);
  }, 0));
  const EXT = { mp3: 'mp3', wav24: 'wav', wav16: 'wav', wav32f: 'wav', flac: 'flac', m4a: 'm4a', ogg: 'ogg', opus: 'opus' };
  const orig = E.p.info.caminho.split('.').pop().toLowerCase();
  const vext = ['mov', 'mkv', 'webm'].includes(orig) ? orig : ['h264', 'hevc', 'av1', 'mpeg4', 'vp9'].includes(E.p.info.video?.codec) ? 'mp4' : 'mkv';
  const limpo = (s) => s.replace(/[<>:"/\\|?*\u0000-\u001f]/g, ' ').replace(/\s+/g, ' ').trim().replace(/\.+$/, '') || 'audio';
  const perde = $derived(['mp3', 'm4a', 'ogg', 'opus'].includes(formato));
  function salva() {
    E.cfg.exportacao = { ...(E.cfg.exportacao || {}), normal: { video: video ? video2 : g.video, audio: video ? audio : g.audio, formato, kbps, taxa, exato, manter } };
    salvaCfg();
    const b = pasta + (pasta.includes('\\') ? '\\' : '/'), v = [];
    for (const q of trechos) {
      const n = limpo(nome + (q.nome ? ` - ${q.nome}` : ''));
      const c = { trecho: q.t, cortes: cortes && E.p.cortes.length > 0 };
      if (video && video2) v.push({ destino: `${b}${n}.${vext}`, tipo: 'video', kbps: 320, exato, manter_original: manter && !corta, ...c });
      if (audio || !video) v.push({ destino: `${b}${n}.${EXT[formato]}`, tipo: 'audio', formato, kbps, taxa, ...c });
    }
    faz({ tarefa: 'exporta', arq: E.atual, itens: v });
    E.dialogo = null;
  }
  const n = $derived(trechos.length * ((video && video2 ? 1 : 0) + (audio || !video ? 1 : 0)));
</script>

<Dialogo titulo={t('exportar')} largura={680}>
  <div class="g">
    <section>
      <h3>{t('exp_o_que')}</h3>
      {#if video}
        <Chave bind:v={video2} rotulo={t('exp_video')} lado={vext.toUpperCase()} />
        <Chave bind:v={audio} rotulo={t('exp_audio')} />
      {/if}
      {#if audio || !video}
        <div class="dois">
          <select class="campo" bind:value={formato} aria-label={t('formato')}>
            <option value="mp3">MP3</option><option value="wav24">WAV 24 bit</option><option value="wav16">WAV 16 bit</option><option value="wav32f">WAV 32 bit float</option><option value="flac">FLAC</option><option value="m4a">M4A (AAC)</option><option value="ogg">OGG Vorbis</option><option value="opus">Opus</option>
          </select>
          {#if perde}<select class="campo" bind:value={kbps} aria-label={t('qualidade')}>{#each [320, 256, 192, 128, 96] as k}<option value={k}>{k} kbps</option>{/each}</select>
          {:else}<select class="campo" bind:value={taxa} aria-label={t('taxa')}><option value={0}>48 kHz</option><option value={44100}>44,1 kHz</option><option value={96000}>96 kHz</option></select>{/if}
        </div>
      {/if}
    </section>

    <section>
      <h3>{t('exp_quanto')}</h3>
      <div class="ops">
        <label><input type="radio" bind:group={qual} value="tudo" />{t('exp_tudo')}<span class="fraco num">{tempo(D)}</span></label>
        <label><input type="radio" bind:group={qual} value="sel" />{t('exp_trecho')}</label>
        {#if qual === 'sel'}
          <div class="tr num"><input class="campo" bind:value={de} aria-label={t('de')} /><span>{t('ate')}</span><input class="campo" bind:value={ate} aria-label={t('ate')} />
            <button class="b" onclick={() => { de = tempo(0, 1); ate = tempo(Math.min(120, D), 1); }}>{t('primeiros_2')}</button></div>
        {/if}
        <label class:off={!E.p.edicao.partes.length}><input type="radio" bind:group={qual} value="partes" disabled={!E.p.edicao.partes.length} />{t('exp_partes')}<span class="fraco num">{E.p.edicao.partes.length || ''}</span></label>
        {#if qual === 'partes'}
          <ul>{#each E.p.edicao.partes as p, i}<li><input class="campo" placeholder={t('parte_n', { n: i + 1 })} bind:value={p.nome} onchange={() => chama('partes', { id: E.atual, partes: $state.snapshot(E.p.edicao.partes) })} /><span class="num fraco">{tempo(p.ini)} – {tempo(p.fim)}</span><button class="b chapado icone" aria-label={t('apagar')} onclick={() => { E.p.edicao.partes.splice(i, 1); chama('partes', { id: E.atual, partes: $state.snapshot(E.p.edicao.partes) }); }}><Icone n="lixo" t={16} /></button></li>{/each}</ul>
        {:else if !E.p.edicao.partes.length}<p class="pequeno fraco rec">{t('exp_partes_dica')}</p>{/if}
      </div>
      {#if E.p.cortes.length}<Chave bind:v={cortes} rotulo={t('exp_cortes')} lado={`${tempo(D)} → ${tempo(D - E.p.cortes.reduce((a, c) => a + c[1] - c[0], 0))}`} cor="var(--corte)" />{/if}
    </section>

    {#if corta}
      <section class="corte">
        <h3>{t('exp_imagem')}</h3>
        <label><input type="radio" bind:group={exato} value={false} /><span><strong>{t('exp_copia')}</strong><small>{t('exp_copia_dica')}{#if previa && previa.copia - previa.ideal > 0.3}{' '}<b class="num">{t('exp_sobra', { a: tempo(previa.copia, 1), n: numero(previa.copia - previa.ideal, 1) })}</b>{/if}</small></span></label>
        <label class:off={previa && !previa.pode_exato}><input type="radio" bind:group={exato} value={true} disabled={previa && !previa.pode_exato} /><span><strong>{t('exp_exato')}</strong><small>{previa && !previa.pode_exato ? t('exp_exato_nao') : t('exp_exato_dica')}{#if previa?.pode_exato}{' '}<b class="num">{t('exp_regrava', { n: numero(previa.regravado, 1), a: tempo(previa.exato, 1) })}</b>{/if}</small></span></label>
      </section>
    {:else if video && video2}
      <section><p class="fraco">{t('exp_intacta')}</p><Chave bind:v={manter} rotulo={t('exp_manter')} dica={t('exp_manter_dica')} /></section>
    {/if}

    <section>
      <h3>{t('exp_onde')}</h3>
      <input class="campo" bind:value={nome} aria-label={t('nome_arquivo')} />
      <button class="pasta" title={pasta} onclick={async () => { const p = await escolhePasta(pasta); if (p) pasta = p; }}><Icone n="pasta" /><span dir="ltr">{pasta}</span><em>{t('trocar')}</em></button>
    </section>
  </div>
  {#snippet pe()}
    <span class="fraco num rs">{n ? t(n > 1 ? 'exp_resumo_n' : 'exp_resumo', { n, a: tempo(previa ? (exato ? previa.exato : previa.copia) : ideal) }) : t('exp_nada')}</span>
    <button class="b" onclick={() => (E.dialogo = null)}>{t('cancelar')}</button>
    <button class="b forte" disabled={!n || !pasta} onclick={salva}>{t('exportar')}</button>
  {/snippet}
</Dialogo>

<style>
  .g { display: grid; gap: 20px; }
  h3 { margin-bottom: 6px; }
  .dois { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 4px; }
  .ops { display: grid; gap: 2px; }
  label:has(input[type='radio']) { display: flex; align-items: center; gap: 10px; min-height: 32px; cursor: pointer; }
  .ops label .fraco { margin-inline-start: auto; }
  input[type='radio'] { accent-color: var(--voz); width: 16px; height: 16px; margin: 0; flex: none; }
  .off { opacity: 0.55; }
  .tr { display: flex; align-items: center; gap: 8px; padding-inline-start: 26px; }
  .tr .campo { width: 96px; text-align: center; }
  .tr .b { margin-inline-start: auto; }
  .rec { padding-inline-start: 26px; }
  ul { list-style: none; margin: 0; padding: 0; padding-inline-start: 26px; display: grid; gap: 4px; }
  li { display: flex; align-items: center; gap: 10px; }
  li .num { white-space: nowrap; }
  .corte { background: var(--fundo); border-radius: 10px; padding: 14px 16px; }
  .corte label { align-items: flex-start !important; padding: 6px 0; }
  .corte label input { margin-top: 3px; }
  .corte small { display: block; color: var(--fraco); font-size: 13px; line-height: 1.4; }
  .corte b { color: var(--texto); font-weight: 600; }
  .pasta { display: flex; align-items: center; gap: 10px; width: 100%; margin-top: 8px; padding: 8px 10px; border-radius: 8px; background: var(--fundo); }
  .pasta span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: start; color: var(--fraco); }
  .pasta em { font-style: normal; font-weight: 600; color: var(--voz); }
  .rs { margin-inline-end: auto; }
</style>
