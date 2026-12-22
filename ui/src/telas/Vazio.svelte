<script>
  import { E, pede } from '../estado.svelte.js';
  import { t } from '../i18n.svelte.js';
  import Limpeza from '../pecas/Limpeza.svelte';
</script>

<main class:soltando={E.soltando}>
  <button class="alvo" onclick={pede}>
    <Limpeza />
    <span class="txt">
      <span class="g">{t('vazio_titulo')}</span>
      <span class="s">{t('vazio_texto')}</span>
      <span class="b forte">{t('escolher')}</span>
    </span>
  </button>
  <p class="pequeno fraco">{t('vazio_rodape')}</p>
</main>

<style>
  main { grid-area: m; display: flex; flex-direction: column; padding: 6px 24px 18px; gap: 14px; min-height: 0; }
  .alvo { flex: 1; min-height: 0; border-radius: 18px; background: var(--onda-fundo); position: relative; overflow: hidden; display: flex; flex-direction: column; align-items: stretch; transition: box-shadow 0.15s; }
  .alvo:hover, .soltando .alvo { box-shadow: inset 0 0 0 2px var(--voz); }
  .txt { display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 0 24px 7vh; }
  .g { font: 750 clamp(26px, 3.4vw, 42px)/1.12 var(--titulo); letter-spacing: -0.02em; text-wrap: balance; max-width: 22ch; }
  .s { color: var(--fraco); font-size: 16px; max-width: 58ch; text-wrap: balance; }
  .b { margin-top: 14px; min-height: 42px; padding: 8px 24px; font-size: 15px; }
  p { text-align: center; }
</style>
