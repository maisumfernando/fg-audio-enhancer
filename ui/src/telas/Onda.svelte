<script>
  // Linha do tempo: a voz tratada em destaque sobre o ruído que saiu, com cortes, zonas e partes por cima.
  import { untrack } from 'svelte';
  import { E, toca, vai, laco, corta, devolve, zona, ajusta, itens, partes, ouveOriginal, pulaCortes, ouveTrecho, salvaCfg } from '../estado.svelte.js';
  import { chama } from '../api.js';
  import { t, tempo } from '../i18n.svelte.js';
  import Icone from '../pecas/Icone.svelte';

  let c = $state(), caixa = $state(), l = $state(0), a = $state(0);
  let dados = $state.raw(null), geral = $state.raw(null), cursor = $state('text'), dentro = $state(null);
  const REGUA = 22, SONS = 30, MAPA = 14;
  const dur = $derived(E.p.duracao);
  const ed = $derived(E.p.edicao);
  const larg = $derived(E.vista.fim - E.vista.ini);
  const x = (s) => ((s - E.vista.ini) / larg) * l;
  const s = (px) => E.vista.ini + (px / l) * larg;
  const hs = $derived(a - SONS - MAPA);

  async function busca(de, ate, col) {
    const id = E.atual;
    const [o, v, q] = await Promise.all(['original', 'estudio', 'sons'].map((qual) => chama('onda', { id, qual, de, ate, colunas: col })));
    return id === E.atual ? { de, ate, col, o: new Float32Array(o), v: new Float32Array(v), q: new Float32Array(q) } : null;
  }
  let ocupado = false, quer = null;
  async function pega() {
    if (ocupado) return;
    ocupado = true;
    while (quer) {
      const q = quer;
      quer = null;
      const r = await busca(...q).catch(() => null);
      if (r) dados = r;
    }
    ocupado = false;
  }
  $effect(() => {
    E.versaoOnda;
    const d = dur;
    untrack(() => { dados = geral = null; busca(0, d, 1600).then((r) => r && (geral = r)); });
  });
  $effect(() => {
    if (!l) return;
    E.versaoOnda;
    quer = [E.vista.ini, E.vista.fim, Math.round(l / 2)];
    pega();
  });
  // ampliação vertical pela voz, para um arquivo gravado baixo não virar uma linha
  const escala = $derived.by(() => {
    if (!geral) return 1;
    const v = Array.from(geral.v, Math.abs).sort((p, q) => p - q);
    return 0.9 / Math.max(0.002, v[Math.floor(v.length * 0.997)]);
  });

  const cores = () => {
    const g = getComputedStyle(document.documentElement);
    return Object.fromEntries(['voz', 'sons', 'ruido', 'corte', 'texto', 'fraco', 'linha', 'onda-fundo', 'painel', 'painel3'].map((k) => [k, g.getPropertyValue('--' + k).trim()]));
  };
  const comp = (v) => Math.sign(v) * Math.min(1, Math.abs(v)) ** 0.62;

  $effect(() => {
    if (!c || !l || !a) return;
    const d = window.devicePixelRatio || 1, g = c.getContext('2d'), k = cores();
    E.cfg.tema;
    c.width = Math.round(l * d); c.height = Math.round(a * d);
    g.setTransform(d, 0, 0, d, 0, 0);
    g.fillStyle = k['onda-fundo'];
    g.fillRect(0, REGUA, l, a - REGUA - MAPA);
    // régua
    const alvo = (larg / l) * 90;
    const passo = [0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1200, 1800, 3600].find((p) => p >= alvo) || 7200;
    g.font = '500 11px ' + getComputedStyle(document.body).fontFamily;
    g.textBaseline = 'middle';
    for (let q = Math.ceil(E.vista.ini / passo) * passo; q <= E.vista.fim; q += passo) {
      const px = x(q);
      g.fillStyle = k.linha; g.fillRect(px, REGUA - 6, 1, 6);
      g.globalAlpha = 0.35; g.fillRect(px, REGUA, 1, hs - REGUA); g.globalAlpha = 1;
      g.fillStyle = k.fraco; g.fillText(tempo(q, passo < 1 ? 1 : 0), px + 4, REGUA / 2);
    }
    const m = (REGUA + hs) / 2, h = (hs - REGUA) / 2 - 3;
    const tira = (r, v, cor, op, esc) => {
      const [i0, i1] = [Math.max(0, Math.floor(((E.vista.ini - r.de) / (r.ate - r.de)) * r.col)), Math.min(r.col, Math.ceil(((E.vista.fim - r.de) / (r.ate - r.de)) * r.col))];
      const px = (i) => x(r.de + (i / r.col) * (r.ate - r.de));
      g.globalAlpha = op; g.fillStyle = cor;
      g.beginPath();
      for (let i = i0; i < i1; i++) g.lineTo(px(i), m - comp(v[i * 2 + 1] * esc) * h - 0.5);
      for (let i = i1 - 1; i >= i0; i--) g.lineTo(px(i), m - comp(v[i * 2] * esc) * h + 0.5);
      g.fill();
      g.globalAlpha = 1;
    };
    const r = dados ?? geral;
    if (r) {
      tira(r, r.o, k.ruido, E.original ? 1 : 0.55, escala);
      tira(r, r.v, k.voz, E.original ? 0.35 : 1, escala * 10 ** (ed.ajustes.voz / 20));
      // faixa dos sons do ambiente
      const y = hs + SONS - 3;
      g.fillStyle = k.sons; g.globalAlpha = 0.55;
      for (let i = 0; i < r.col; i++) {
        const v = Math.max(Math.abs(r.q[i * 2]), r.q[i * 2 + 1]) * escala;
        const px = x(r.de + (i / r.col) * (r.ate - r.de));
        if (px < -3 || px > l) continue;
        const z = Math.min(1, v) ** 0.5 * (SONS - 8);
        if (z > 2) g.fillRect(px, y - z, Math.max(1, l / r.col), z);
      }
      g.globalAlpha = 1;
    }
    g.fillStyle = k.linha; g.fillRect(0, hs, l, 1);
    // zonas
    for (const z of ed.zonas) {
      const [p, q] = [x(z.ini), x(z.fim)];
      if (q < 0 || p > l) continue;
      g.fillStyle = z.modo === 'sons' ? k.sons : z.modo === 'original' ? k.ruido : k.painel3;
      g.globalAlpha = 0.22; g.fillRect(p, REGUA, q - p, hs + SONS - REGUA);
      g.globalAlpha = 1; g.fillRect(p, REGUA, q - p, 3); g.fillRect(p, REGUA, 1.5, hs + SONS - REGUA); g.fillRect(q - 1.5, REGUA, 1.5, hs + SONS - REGUA);
      if (q - p > 60) { g.save(); g.beginPath(); g.rect(p, REGUA, q - p, 24); g.clip(); g.fillStyle = k.texto; g.fillText(t('zona.' + z.modo), p + 7, REGUA + 14); g.restore(); }
    }
    // cortes: o pedaço que sai fica apagado e riscado
    for (const [i, f] of E.p.cortes) {
      const [p, q] = [x(i), x(f)];
      if (q < 0 || p > l) continue;
      const w = Math.max(1.5, q - p);
      g.globalAlpha = 0.74; g.fillStyle = k['onda-fundo']; g.fillRect(p, REGUA, w, hs - REGUA);
      g.globalAlpha = 0.16; g.fillStyle = k.corte; g.fillRect(p, REGUA, w, hs - REGUA);
      g.globalAlpha = 1; g.fillRect(p, hs - 3, w, 3);
      if (w > 9 && E.aba === 'cortes') {
        g.save(); g.beginPath(); g.rect(p, REGUA, w, hs - REGUA - 3); g.clip();
        g.strokeStyle = k.corte; g.globalAlpha = 0.42; g.lineWidth = 1; g.beginPath();
        for (let q2 = Math.max(p, -hs) - hs - (((p % 9) + 9) % 9); q2 < Math.min(p + w, l); q2 += 9) { g.moveTo(q2, hs); g.lineTo(q2 + hs, 0); }
        g.stroke(); g.restore();
      }
    }
    g.globalAlpha = 1;
    // partes
    ed.partes.forEach((p, i) => {
      const [p0, p1] = [x(p.ini), x(p.fim)];
      if (p1 < 0 || p0 > l) return;
      g.fillStyle = k.texto; g.globalAlpha = 0.9; g.fillRect(p0, REGUA - 3, p1 - p0, 3); g.fillRect(p0, 2, 1.5, REGUA - 2); g.fillRect(p1 - 1.5, 2, 1.5, REGUA - 2);
      g.globalAlpha = 1;
      const n = p.nome || t('parte_n', { n: i + 1 }), w = Math.min(p1 - p0, g.measureText(n).width + 12);
      if (p1 - p0 > 20) { g.fillRect(Math.max(p0, 0), 2, w, REGUA - 6); g.save(); g.beginPath(); g.rect(Math.max(p0, 0), 0, w, REGUA); g.clip(); g.fillStyle = k.painel; g.fillText(n, Math.max(p0, 0) + 6, REGUA / 2); g.restore(); }
    });
    // seleção
    if (E.sel) {
      const [p, q] = [x(E.sel.ini), x(E.sel.fim)];
      g.fillStyle = k.texto; g.globalAlpha = 0.17; g.fillRect(p, REGUA, q - p, hs + SONS - REGUA);
      g.globalAlpha = 0.9; g.fillRect(p, REGUA, 1.5, hs + SONS - REGUA); g.fillRect(q - 1.5, REGUA, 1.5, hs + SONS - REGUA);
      g.globalAlpha = 1;
    }
    // mapa do arquivo inteiro
    const y = a - MAPA;
    g.fillStyle = k.painel; g.fillRect(0, y, l, MAPA);
    if (geral) {
      g.fillStyle = k.fraco; g.globalAlpha = 0.5;
      for (let i = 0; i < l; i += 2) { const v = Math.abs(geral.v[Math.floor((i / l) * geral.col) * 2 + 1]) * escala; const z = Math.min(1, v) ** 0.62 * (MAPA - 3); g.fillRect(i, a - 1 - z, 1.4, z); }
      g.globalAlpha = 1;
    }
    if (larg < dur * 0.999) {
      const [p, q] = [(E.vista.ini / dur) * l, (E.vista.fim / dur) * l];
      g.fillStyle = k.voz; g.globalAlpha = 0.24; g.fillRect(p, y, Math.max(6, q - p), MAPA); g.globalAlpha = 1; g.fillRect(p, y, Math.max(6, q - p), 2);
    }
  });

  const eventos = $derived(E.p.eventos.map((e, i) => ({ ...e, i, on: ed.zonas.some((z) => z.modo === 'sons' && z.ini < e.fim && z.fim > e.ini) })).filter((e) => e.fim > E.vista.ini && e.ini < E.vista.fim));

  function amplia(f, px = l / 2) {
    const m = s(px), n = Math.min(dur, Math.max(0.4, larg * f));
    const i = Math.min(Math.max(0, m - (px / l) * n), dur - n);
    E.vista = { ini: i, fim: i + n };
  }
  function anda(d) {
    const i = Math.min(Math.max(0, E.vista.ini + d), dur - larg);
    E.vista = { ini: i, fim: i + larg };
  }
  function roda(e) {
    e.preventDefault();
    if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) anda(((e.deltaX || e.deltaY) / l) * larg);
    else amplia(Math.exp(e.deltaY * 0.0016), e.clientX - caixa.getBoundingClientRect().left);
  }

  // bordas que dá para arrastar
  function borda(px, py) {
    const perto = (q) => Math.abs(x(q) - px) < 6;
    const alvos = [];
    if (E.sel) alvos.push([E.sel, () => {}]);
    if (py < REGUA) for (const p of ed.partes) alvos.push([p, partes]);
    for (const z of ed.zonas) alvos.push([z, ajusta]);
    for (const i of ed.itens) if (i.ativo && i.motivo === 'manual') alvos.push([i, itens]);
    for (const [o, f] of alvos) for (const q of ['ini', 'fim']) if (perto(o[q])) return { o, q, f };
    return null;
  }
  let arr = null;
  function desce(e) {
    if (e.button) return;
    const r = caixa.getBoundingClientRect(), px = e.clientX - r.left, py = e.clientY - r.top;
    caixa.setPointerCapture(e.pointerId);
    if (py > a - MAPA) { arr = { tipo: 'mapa' }; mapa(px); return; }
    const b = borda(px, py);
    arr = b ? { tipo: 'borda', ...b } : { tipo: 'sel', px, de: s(px), mexeu: false };
  }
  function mapa(px) {
    const m = (px / l) * dur, i = Math.min(Math.max(0, m - larg / 2), dur - larg);
    E.vista = { ini: i, fim: i + larg };
  }
  function move(e) {
    const r = caixa.getBoundingClientRect(), px = Math.min(Math.max(0, e.clientX - r.left), l), py = e.clientY - r.top;
    dentro = { px, py };
    if (!arr) { cursor = py > a - MAPA ? 'grab' : borda(px, py) ? 'ew-resize' : 'text'; return; }
    if (arr.tipo === 'mapa') return mapa(px);
    if (arr.tipo === 'borda') {
      const { o, q, f } = arr;
      o[q] = q === 'ini' ? Math.min(Math.max(0, s(px)), o.fim - 0.04) : Math.max(Math.min(dur, s(px)), o.ini + 0.04);
      f();
      return;
    }
    if (Math.abs(px - arr.px) > 4) arr.mexeu = true;
    if (arr.mexeu) { const q = s(px); E.sel = { ini: Math.max(0, Math.min(q, arr.de)), fim: Math.min(dur, Math.max(q, arr.de)) }; }
  }
  function sobe() {
    if (arr?.tipo === 'sel' && !arr.mexeu) { if (E.laco) laco(false); E.sel = null; vai(arr.de); }
    else if (arr && E.laco) laco(true);
    arr = null;
  }
  function duplo(e) {
    const q = s(e.clientX - caixa.getBoundingClientRect().left);
    const z = ed.zonas.find((z) => q >= z.ini && q <= z.fim);
    if (z) { E.sel = { ini: z.ini, fim: z.fim }; return; }
    const k = E.p.cortes.find((k) => q >= k[0] && q <= k[1]);
    if (k) E.sel = { ini: k[0], fim: k[1] };
  }
  // a tela acompanha a reprodução
  $effect(() => {
    if (!E.tocando || arr) return;
    const p = E.pos;
    untrack(() => { if (p > E.vista.fim || p < E.vista.ini) { const i = Math.min(Math.max(0, p - larg * 0.05), dur - larg); E.vista = { ini: i, fim: i + larg }; } });
  });

  const temCorte = $derived(E.sel && E.p.cortes.some((k) => k[0] < E.sel.fim && k[1] > E.sel.ini));
  const temZona = $derived(E.sel && ed.zonas.some((z) => z.ini < E.sel.fim && z.fim > E.sel.ini));
  function marcaParte() {
    ed.partes.push({ ini: E.sel.ini, fim: E.sel.fim, nome: '' });
    ed.partes.sort((p, q) => p.ini - q.ini);
    partes();
  }
  function poeZona(m) { zona(E.sel.ini, E.sel.fim, m); }
  function tiraZona() { ed.zonas = ed.zonas.filter((z) => z.fim <= E.sel.ini || z.ini >= E.sel.fim); ajusta(); }
  function evento(e) {
    if (e.on) { ed.zonas = ed.zonas.filter((z) => !(z.modo === 'sons' && z.ini < e.fim && z.fim > e.ini)); ajusta(); }
    else zona(Math.max(0, e.ini - 0.12), Math.min(dur, e.fim + 0.2), 'sons');
  }
  const pico = $derived(Math.min(1, Math.max(0, (20 * Math.log10(E.pico + 1e-5) + 48) / 48)));
</script>

<div class="tudo">
  <div class="barra">
    <button class="b icone chapado" title={t('ao_inicio')} aria-label={t('ao_inicio')} onclick={() => vai(0)}><Icone n="inicio" /></button>
    <button class="b forte tocar" title={t(E.tocando ? 'pausar' : 'tocar')} aria-label={t(E.tocando ? 'pausar' : 'tocar')} onclick={() => toca()}><Icone n={E.tocando ? 'pausa' : 'toca'} t={20} /></button>
    <span class="num rel"><strong>{tempo(E.pos, 1)}</strong><span class="fraco">&nbsp;/ {tempo(dur)}</span></span>
    <div class="ab" role="group" aria-label={t('comparar')}>
      <button aria-pressed={E.original} onclick={() => ouveOriginal(true)}>{t('original')}</button>
      <button aria-pressed={!E.original} onclick={() => ouveOriginal(false)}>{t('tratado')}</button>
    </div>
    <button class="b icone chapado" title={t('laco')} aria-label={t('laco')} aria-pressed={E.laco} disabled={!E.sel} onclick={() => laco(!E.laco)}><Icone n="laco" /></button>
    {#if E.p.cortes.length}<label class="pula"><input type="checkbox" checked={E.pular} onchange={(e) => pulaCortes(e.target.checked)} />{t('pular_cortes')}</label>{/if}
    <span class="meio"></span>
    <span class="medidor" aria-hidden="true"><span style:width="{pico * 100}%"></span></span>
    <label class="vol" title={t('volume')}><Icone n={E.cfg.volume ? 'som' : 'mudo'} /><input type="range" min="0" max="1.25" step="0.01" bind:value={E.cfg.volume} oninput={() => { chama('volume', { v: E.cfg.volume }); salvaCfg(); }} aria-label={t('volume')} /></label>
    <button class="b icone chapado" title={t('ver_tudo')} aria-label={t('ver_tudo')} onclick={() => (E.vista = { ini: 0, fim: dur })}><Icone n="inteiro" /></button>
    <button class="b icone chapado" title={t('afastar')} aria-label={t('afastar')} onclick={() => amplia(1.6)}><span class="sinal">−</span></button>
    <button class="b icone chapado" title={t('aproximar')} aria-label={t('aproximar')} onclick={() => amplia(0.6, x(E.pos) >= 0 && x(E.pos) <= l ? x(E.pos) : l / 2)}><span class="sinal">+</span></button>
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="onda" dir="ltr" bind:this={caixa} bind:clientWidth={l} bind:clientHeight={a} style:cursor onwheel={roda} onpointerdown={desce} onpointermove={move} onpointerup={sobe} onpointercancel={sobe} onpointerleave={() => (dentro = null)} ondblclick={duplo}>
    <canvas bind:this={c}></canvas>
    {#if dentro && dentro.py < a - MAPA && !arr}<span class="fio" style:transform="translateX({dentro.px}px)" style:height="{hs + SONS}px"><i class="num pequeno" class:esq={dentro.px > l - 60}>{tempo(s(dentro.px), 1)}</i></span>{/if}
    {#each eventos as e (e.i)}
      <button class="ev" class:on={e.on} style:left="{x((e.ini + e.fim) / 2)}px" style:top="{hs + 3}px" title={`${t(e.tonal ? 'som_bipe' : 'som_batida')} ${tempo(e.ini, 1)}. ${t(e.on ? 'som_tirar' : 'som_manter')}`} aria-pressed={e.on} onpointerdown={(q) => q.stopPropagation()} onclick={() => evento(e)}><Icone n={e.on ? 'certo' : e.tonal ? 'nota' : 'som'} t={13} /></button>
    {/each}
    {#if x(E.pos) >= 0 && x(E.pos) <= l}<span class="agulha" style:transform="translateX({x(E.pos)}px)" style:height="{hs + SONS}px"></span>{/if}
  </div>

  {#if E.sel}
    {@const m = Math.min(Math.max(x((E.sel.ini + E.sel.fim) / 2), 300), l - 300)}
    <div class="menu" style:left="{m}px" dir={document.documentElement.dir}>
      <span class="num pequeno">{tempo(E.sel.fim - E.sel.ini, 1)}</span>
      <button onclick={() => laco(!E.laco)}><Icone n={E.laco ? 'pausa' : 'toca'} t={15} />{t(E.laco ? 'parar' : 'ouvir')}</button>
      {#if temCorte}<button onclick={() => { devolve(E.sel.ini, E.sel.fim); E.sel = null; }}><Icone n="volta" t={15} />{t('trazer')}</button>
      {:else}<button onclick={() => { corta(E.sel.ini, E.sel.fim); E.sel = null; }}><Icone n="corta" t={15} />{t('cortar')}</button>{/if}
      {#if temZona}<button onclick={tiraZona}><Icone n="varinha" t={15} />{t('tratar_normal')}</button>
      {:else}
        <button title={t('zona_sons_dica')} onclick={() => poeZona('sons')}>{t('manter_sons')}</button>
        <button title={t('zona_original_dica')} onclick={() => poeZona('original')}>{t('deixar_original')}</button>
        <button onclick={() => poeZona('mudo')}>{t('silenciar')}</button>
      {/if}
      <button title={t('marcar_parte_dica')} onclick={marcaParte}><Icone n="marca" t={15} />{t('marcar_parte')}</button>
      <button class="so" aria-label={t('fechar')} onclick={() => { E.sel = null; laco(false); }}><Icone n="fecha" t={15} /></button>
    </div>
  {/if}
</div>

<style>
  .tudo { height: 100%; display: flex; flex-direction: column; }
  .barra { display: flex; align-items: center; gap: 6px; padding: 8px 14px; }
  .tocar { width: 48px; padding: 6px; }
  .rel { min-width: 128px; padding: 0 8px; font-size: 15px; white-space: nowrap; }
  .ab { display: flex; background: var(--fundo); border-radius: 8px; padding: 2px; }
  .ab button { padding: 5px 13px; border-radius: 6px; font-weight: 600; color: var(--fraco); }
  .ab button[aria-pressed='true'] { background: var(--painel3); color: var(--texto); }
  .ab button:last-child[aria-pressed='true'] { background: var(--voz); color: var(--sobre-voz); }
  .pula { display: flex; gap: 7px; align-items: center; margin-inline-start: 6px; white-space: nowrap; }
  .pula input { accent-color: var(--voz); width: 15px; height: 15px; margin: 0; }
  .meio { flex: 1; }
  .medidor { width: 74px; height: 6px; border-radius: 3px; background: var(--fundo); overflow: hidden; }
  .medidor span { display: block; height: 100%; background: linear-gradient(90deg, var(--certo) 70px, var(--voz) 72px); transition: width 0.06s linear; }
  .vol { display: flex; align-items: center; gap: 6px; color: var(--fraco); margin: 0 8px; }
  .vol input { width: 76px; accent-color: var(--fraco); height: 4px; }
  .sinal { font-size: 20px; line-height: 1; font-weight: 500; }
  .onda { flex: 1; min-height: 0; position: relative; overflow: hidden; touch-action: none; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
  .agulha { position: absolute; top: 0; left: -1px; width: 2px; background: var(--texto); pointer-events: none; }
  .agulha::before { content: ''; position: absolute; top: 0; left: -5px; border: 6px solid transparent; border-top: 9px solid var(--texto); }
  .fio { position: absolute; top: 0; left: 0; width: 1px; background: var(--fraco); opacity: 0.65; pointer-events: none; }
  .fio i { position: absolute; top: 26px; left: 6px; font-style: normal; padding: 0 6px; border-radius: 4px; background: var(--painel3); }
  .fio i.esq { left: auto; right: 6px; }
  .ev { position: absolute; width: 22px; height: 22px; margin-left: -11px; border-radius: 6px; display: grid; place-items: center; background: var(--painel3); color: var(--sons); }
  .ev:hover { background: var(--sons); color: var(--sobre-sons); }
  .ev.on { background: var(--sons); color: var(--sobre-sons); }
  .menu { position: absolute; bottom: calc(100% - 5px); transform: translate(-50%, 0); display: flex; align-items: center; gap: 1px; background: var(--painel3); border-radius: 10px; padding: 4px; box-shadow: var(--sombra); white-space: nowrap; z-index: 10; }
  .menu button { display: flex; align-items: center; gap: 6px; padding: 6px 10px; border-radius: 7px; font-weight: 600; font-size: 13px; }
  .menu button:hover { background: var(--painel); }
  .menu .so { padding: 6px; }
  .menu > span { padding: 0 8px; color: var(--fraco); }
</style>
