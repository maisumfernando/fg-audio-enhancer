<script>
  import { t } from '../i18n.svelte.js';
  import Dialogo from '../pecas/Dialogo.svelte';
  import pix from '../pix.svg';
  let ok = $state(false);
  const CHAVE = 'fjgs@outlook.com';
</script>

<Dialogo titulo={t('apoio_titulo')} largura={560}>
  <div class="g">
    <img src={pix} alt={t('apoio_qr')} />
    <div>
      <p>{t('apoio_texto')}</p>
      <p class="fraco">{t('apoio_nao')}</p>
      <p class="k"><span class="fraco pequeno">{t('apoio_chave')}</span><strong>{CHAVE}</strong></p>
      <button class="b forte" onclick={async () => { await navigator.clipboard.writeText(CHAVE).catch(() => {}); ok = true; setTimeout(() => (ok = false), 2200); }}>{t(ok ? 'copiado' : 'copiar_chave')}</button>
    </div>
  </div>
</Dialogo>

<style>
  .g { display: grid; grid-template-columns: 196px 1fr; gap: 24px; align-items: center; padding-top: 6px; }
  img { width: 196px; height: 196px; background: #fff; border-radius: 12px; padding: 10px; }
  p { margin-bottom: 10px; user-select: text; }
  .k { display: grid; }
  .k strong { font-size: 17px; }
</style>
