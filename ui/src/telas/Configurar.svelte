<script>
  import { E, salvaCfg, tema, nomeia } from '../estado.svelte.js';
  import { chama, escolhePasta, abreUrl } from '../api.js';
  import { t, usa, idioma, IDIOMAS_UI, TEXTOS, tamanho } from '../i18n.svelte.js';
  import Dialogo from '../pecas/Dialogo.svelte';
  import Chave from '../pecas/Chave.svelte';
  import Icone from '../pecas/Icone.svelte';
  let esp = $state(null);
  const mede = () => chama('espaco').then((e) => (esp = e));
  mede();
  const REPO = 'https://github.com/maisumfernando/fg-audio-enhancer';
</script>

<Dialogo titulo={t('configuracoes')} largura={600}>
  <div class="g">
    <label>{t('idioma')}
      <select class="campo" value={idioma()} onchange={(e) => { E.cfg.idioma = e.target.value; usa(e.target.value); nomeia(); salvaCfg(); }}>{#each IDIOMAS_UI as c}<option value={c}>{TEXTOS[c].nome_idioma}</option>{/each}</select></label>
    <div class="l"><span>{t('aparencia')}</span>
      <div class="seg">{#each ['escuro', 'claro'] as k}<button aria-pressed={E.cfg.tema === k} onclick={() => { E.cfg.tema = k; tema(); salvaCfg(); }}>{t('tema.' + k)}</button>{/each}</div></div>
    <div class="l"><span>{t('pasta_saida')}</span>
      <div class="p"><button class="b" title={E.cfg.pasta_saida} onclick={async () => { const p = await escolhePasta(E.cfg.pasta_saida); if (p) { E.cfg.pasta_saida = p; salvaCfg(); } }}><Icone n="pasta" t={17} /><span>{E.cfg.pasta_saida || t('mesma_pasta')}</span></button>
        {#if E.cfg.pasta_saida}<button class="b chapado" onclick={() => { E.cfg.pasta_saida = ''; salvaCfg(); }}>{t('mesma_pasta')}</button>{/if}</div></div>
    <Chave bind:v={E.cfg.usar_placa} rotulo={t('usar_placa')} muda={salvaCfg} />
    <p class="pequeno fraco no">{t('usar_placa_dica')}</p>
    <div class="l"><span>{t('espaco')}</span>
      <div class="p">
        {#if esp}<span class="num">{t('espaco_usado', { a: tamanho(esp.trabalho), b: tamanho(esp.modelos) })}</span>{/if}
        <button class="b" onclick={async () => { await chama('limpa_trabalho_agora'); mede(); }}>{t('limpar')}</button></div></div>
    <p class="pequeno fraco no">{t('espaco_dica')}</p>
    <div class="sobre pequeno">
      <strong>{t('app')} {E.versao}</strong>
      <p class="fraco">{t('sobre')}</p>
      <button onclick={() => abreUrl(REPO)}>{t('codigo')}</button><button onclick={() => abreUrl(REPO + '/releases')}>{t('novas_versoes')}</button><button onclick={() => abreUrl(REPO + '/blob/main/LICENCAS-DE-TERCEIROS.md')}>{t('licencas')}</button>
    </div>
  </div>
</Dialogo>

<style>
  .g { display: grid; gap: 16px; padding-top: 6px; }
  label:not(:global(.c)), .l { display: grid; gap: 6px; }
  .seg { display: grid; grid-template-columns: 1fr 1fr; background: var(--fundo); border-radius: 9px; padding: 3px; }
  .seg button { padding: 7px; border-radius: 7px; font-weight: 600; color: var(--fraco); }
  .seg button[aria-pressed='true'] { background: var(--painel3); color: var(--texto); }
  .p { display: flex; align-items: center; gap: 10px; justify-content: space-between; }
  .p .b { min-width: 0; }
  .p .b span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .no { margin-top: -12px; }
  .sobre { padding-top: 14px; border-top: 1px solid var(--linha); user-select: text; }
  .sobre button { text-decoration: underline; text-underline-offset: 3px; margin-inline-end: 16px; margin-top: 6px; }
</style>
