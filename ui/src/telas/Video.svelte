<script>
  // A imagem acompanha o som que o motor toca. Se o Windows não decodifica o formato, mostra quadros parados.
  import { E, toca } from '../estado.svelte.js';
  import { chama, url } from '../api.js';
  import { t } from '../i18n.svelte.js';
  let v = $state(), falhou = $state(false), foto = $state(''), tam = $state({ l: 0, a: 0 });
  const id = $derived(E.atual);
  $effect(() => { id; falhou = false; foto = ''; });
  $effect(() => {
    const p = E.pos, liga = E.tocando;
    if (!v || falhou || v.readyState < 1) return;
    const d = v.currentTime - p;
    if (liga) {
      if (v.paused) v.play().catch(() => {});
      if (Math.abs(d) > 0.22) v.currentTime = p + 0.04;
      else v.playbackRate = Math.abs(d) > 0.045 ? (d > 0 ? 0.94 : 1.06) : 1;
    } else {
      if (!v.paused) v.pause();
      if (Math.abs(d) > 0.02) v.currentTime = p;
    }
  });
  let tm;
  $effect(() => {
    if (!falhou) return;
    const p = Math.round(E.pos * 2) / 2, i = id;
    clearTimeout(tm);
    tm = setTimeout(async () => {
      const b = await chama('miniatura', { id: i, t: p }).catch(() => null);
      if (b && i === E.atual) { URL.revokeObjectURL(foto); foto = URL.createObjectURL(new Blob([b], { type: 'image/jpeg' })); }
    }, 90);
  });
  // vídeo sem imagem decodificada (HEVC sem extensão) carrega o tempo, mas fica com tamanho zero
  const confere = () => { if (!v.videoWidth) falhou = true; };
</script>

<div class="q" role="presentation" onclick={() => toca()}>
  {#if falhou}
    {#if foto}<img src={foto} alt="" />{/if}
    <span class="nota pequeno">{t('video_sem_previa')}</span>
  {:else}
    <!-- svelte-ignore a11y_media_has_caption -->
    <video bind:this={v} src={url(E.p.info.caminho)} muted playsinline preload="auto" onerror={() => (falhou = true)} onloadeddata={confere}></video>
  {/if}
</div>

<style>
  .q { flex: 1; min-width: 0; min-height: 0; position: relative; background: #0e0a09; border-radius: 12px; overflow: hidden; display: grid; place-items: center; }
  video, img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; }
  .nota { position: absolute; bottom: 10px; inset-inline: 10px; background: rgb(15 9 8 / 0.82); color: #f3e9df; padding: 6px 12px; border-radius: 8px; text-align: center; }
</style>
