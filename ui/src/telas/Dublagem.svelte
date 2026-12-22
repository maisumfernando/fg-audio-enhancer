<script>
  import { E, faz, andando, etapa, cancela, salvaCfg, tenta, avisa } from '../estado.svelte.js';
  import { chama, escolhePasta } from '../api.js';
  import { t, nomeIdioma, tempo } from '../i18n.svelte.js';
  import Chave from '../pecas/Chave.svelte';
  import Icone from '../pecas/Icone.svelte';
  const x = $derived(andando(E.atual, 'dubla'));
  const feita = (c) => E.p.dublagens.find((d) => d.idioma === c);
  const FALA = $derived(E.p.edicao.idioma_fala.slice(0, 2) || 'pt');
  const PRINC = ['en-US', 'en-GB', 'es-419', 'fr-FR', 'de-DE', 'hi-IN', 'zh-CN', 'ja-JP', 'id-ID', 'ms-MY'];
  const lista = $derived(E.dubIdiomas.filter((i) => i.cod.slice(0, 2) !== FALA || E.dubSel.includes(i.cod)));
  const princ = $derived(lista.filter((i) => PRINC.includes(i.cod))), resto = $derived(lista.filter((i) => !PRINC.includes(i.cod)));
  let mais = $state(false), exato = $state(false);
  const op = $derived(E.cfg.exportacao?.dub ?? { video: true, audio: true, junto: false, formato: 'mp3', cortes: true });
  function muda(p) { E.cfg.exportacao = { ...(E.cfg.exportacao || {}), dub: { ...op, ...p } }; salvaCfg(); }
  function marca(c) { E.dubSel = E.dubSel.includes(c) ? E.dubSel.filter((q) => q !== c) : [...E.dubSel, c]; E.cfg.dub_idiomas = [...E.dubSel]; salvaCfg(); }
  let pasta = $state('');
  $effect(() => { chama('pasta_padrao', { id: E.atual }).then((p) => (pasta = p)); });
  const video = $derived(!!E.p.info.video);
  const nada = $derived(!op.audio && !(video && (op.video || op.junto)));
  function comeca(so_traduz) {
    faz({ tarefa: 'dubla', arq: E.atual, idiomas: [...E.dubSel].sort((a, b) => E.dubIdiomas.findIndex((i) => i.cod === a) - E.dubIdiomas.findIndex((i) => i.cod === b)), refaz: false, so_traduz, com_cortes: op.cortes && E.p.cortes.length > 0, exato, saida: so_traduz || nada ? null : { pasta, audio: op.audio ? op.formato : null, kbps: 320, video: video && op.video, junto: video && op.junto } });
  }
</script>

{#snippet lin(i)}
  {@const d = feita(i.cod)}
  <li class:on={E.dubSel.includes(i.cod)}>
    <label><input type="checkbox" checked={E.dubSel.includes(i.cod)} onchange={() => marca(i.cod)} disabled={!!x} />
      <span class="n">{i.nome}</span>{#if !d}<span class="t pequeno fraco">{nomeIdioma(i.cod)}</span>{/if}</label>
    {#if d}<button class:ver={E.dubVer === i.cod} title={t('ver_falas')} onclick={() => (E.dubVer = i.cod)}><Icone n={d.falada ? 'som' : 'nota'} t={14} />{t(d.falada ? 'dub_pronta' : 'dub_traduzida')}</button>{/if}
  </li>
{/snippet}

<div class="rola">
  <h3>{t('dub_titulo')}</h3>
  <p class="fraco pequeno">{t('dub_texto')}</p>
  <ul>{#each princ as i (i.cod)}{@render lin(i)}{/each}</ul>
  {#if mais || resto.some((i) => E.dubSel.includes(i.cod))}<ul>{#each resto as i (i.cod)}{@render lin(i)}{/each}</ul>
  {:else}<button class="mais" onclick={() => (mais = true)}><Icone n="mais" t={15} />{t('mais_idiomas', { n: resto.length })}</button>{/if}

  <h3 class="p">{t('dub_saida')}</h3>
  {#if video}
    <Chave v={op.video} rotulo={t('dub_video')} muda={() => muda({ video: !op.video })} />
    <Chave v={op.junto} rotulo={t('dub_junto')} dica={t('dub_junto_dica')} muda={() => muda({ junto: !op.junto })} />
  {/if}
  <Chave v={op.audio} rotulo={t('dub_audio')} muda={() => muda({ audio: !op.audio })} />
  {#if op.audio}
    <select class="campo" value={op.formato} onchange={(e) => muda({ formato: e.target.value })} aria-label={t('formato')}>
      <option value="mp3">MP3 320 kbps</option><option value="wav24">WAV 24 bit</option><option value="flac">FLAC</option><option value="m4a">M4A (AAC 320 kbps)</option><option value="opus">Opus</option>
    </select>
  {/if}
  {#if E.p.cortes.length}<Chave v={op.cortes} rotulo={t('dub_cortes')} dica={t('dub_cortes_dica')} muda={() => muda({ cortes: !op.cortes })} />{/if}
  <button class="pasta" title={pasta} onclick={async () => { const p = await escolhePasta(pasta); if (p) pasta = p; }}><Icone n="pasta" t={17} /><span>{pasta}</span></button>
</div>
<div class="pe">
  {#if x}
    <p class="num"><strong>{etapa(x)}</strong></p>
    <div class="barra"><span style:width="{x.prog * 100}%"></span></div>
    <button class="b largo" onclick={() => cancela(x.id)}>{t('cancelar')}</button>
  {:else}
    <button class="b forte largo" disabled={!E.dubSel.length || nada} onclick={() => comeca(false)}>{E.dubSel.length > 1 ? t('dublar_n', { n: E.dubSel.length }) : t('dublar')}</button>
    <button class="b largo" disabled={!E.dubSel.length} onclick={() => comeca(true)} title={t('so_traduzir_dica')}>{t('so_traduzir')}</button>
  {/if}
</div>

<style>
  .rola { flex: 1; overflow-y: auto; padding: 16px 18px; }
  h3 + p { margin-top: 4px; }
  .p { margin: 18px 0 4px; }
  ul { list-style: none; padding: 0; margin: 10px -8px 0; }
  ul + ul { margin-top: 0; }
  li { display: flex; align-items: center; border-radius: 8px; }
  li:hover { background: var(--painel2); }
  label { flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; padding: 6px 8px; cursor: pointer; }
  li input { accent-color: var(--voz); width: 16px; height: 16px; margin: 0; flex: none; }
  .n { font-weight: 550; white-space: nowrap; }
  .on .n { font-weight: 700; }
  .t { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  li button { display: flex; gap: 5px; align-items: center; font-size: 12.5px; font-weight: 600; padding: 4px 8px; margin-inline-end: 4px; border-radius: 6px; color: var(--certo); }
  li button:hover, .ver { background: var(--painel3); }
  .mais { display: flex; gap: 8px; align-items: center; padding: 7px 0; font-weight: 600; color: var(--fraco); }
  .mais:hover { color: var(--texto); }
  .pasta { display: flex; align-items: center; gap: 8px; margin-top: 8px; width: 100%; padding: 7px 10px; border-radius: 8px; background: var(--fundo); color: var(--fraco); }
  .pasta:hover { color: var(--texto); }
  .pasta span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: rtl; text-align: left; }
  .pe { padding: 12px 18px; background: var(--painel2); display: grid; gap: 8px; }
  .pe .b:not(.forte) { background: var(--painel3); }
  .barra { height: 6px; border-radius: 3px; background: var(--fundo); overflow: hidden; }
  .barra span { display: block; height: 100%; background: var(--voz); transition: width 0.3s; }
</style>
