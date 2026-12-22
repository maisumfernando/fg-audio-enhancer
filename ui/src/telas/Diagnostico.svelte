<script>
  import { E } from '../estado.svelte.js';
  import { t, numero } from '../i18n.svelte.js';
  const d = $derived(E.p.diag);
  const ruido = $derived(d.ruido_db < 10 ? 3 : d.ruido_db < 20 ? 2 : d.ruido_db < 34 ? 1 : 0);
  const eco = $derived(d.eco_db > -20 ? 3 : d.eco_db > -30 ? 2 : d.eco_db > -37 ? 1 : 0);
  const tit = $derived(ruido >= 1 && eco >= 2 ? 'diag.ruido_eco' : ruido >= 1 ? 'diag.ruido' : eco >= 2 ? 'diag.eco' : 'diag.limpo');
  const voz = $derived(E.p.edicao.ajustes.estudio < 0 ? d.regenerado > 0.5 : E.p.edicao.ajustes.estudio > 0.5);
  const alvo = $derived(E.p.edicao.ajustes.alvo);
</script>

<section class:so={!E.p.info.video}>
  <h2>{t(tit)}</h2>
  <dl>
    <div><dt>{t('diag.fundo')}</dt><dd>{t('grau.' + ruido)}{#if d.reducao_db > 3}{' '}<span class="num">{t('diag.menos', { n: numero(Math.min(d.reducao_db, 60)) })}</span>{/if}</dd></div>
    <div><dt>{t('diag.sala')}</dt><dd>{t('grau.' + eco)}</dd></div>
    <div><dt>{t('diag.volume')}</dt><dd class="num">{numero(d.lufs_antes, 1)}{alvo != null ? ` → ${numero(alvo, 1)}` : ''} LUFS</dd></div>
    <div><dt>{t('diag.voz')}</dt><dd>{t(voz ? 'diag.refeita' : 'diag.limpa')}</dd></div>
  </dl>
  {#if voz && d.ruido_db < 13 && d.eco_db > -22}<p class="pequeno fraco">{t('diag.dificil')}</p>{/if}
  {#if d.estourado}<p class="pequeno fraco">{t('diag.estourado')}</p>{/if}
</section>

<style>
  section { user-select: text; }
  h2 { font-size: 17px; }
  dl { display: flex; flex-wrap: wrap; gap: 4px 30px; margin: 6px 0 0; }
  dl div { display: flex; gap: 7px; }
  dt { color: var(--fraco); }
  dd { margin: 0; font-weight: 600; }
  p { margin-top: 6px; max-width: 80ch; }
  .so { margin: auto; max-width: 620px; padding: 24px; }
  .so h2 { font-size: clamp(26px, 3vw, 38px); letter-spacing: -0.02em; text-wrap: balance; }
  .so dl { display: grid; gap: 10px; margin-top: 22px; font-size: 16px; }
  .so dl div { display: grid; grid-template-columns: 180px 1fr; }
</style>
