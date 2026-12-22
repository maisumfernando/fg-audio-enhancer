<script>
  import { E } from '../estado.svelte.js';
  import { t } from '../i18n.svelte.js';
  import Icone from './Icone.svelte';
  let { titulo, largura = 720, children, pe } = $props();
  let d;
  $effect(() => { d.showModal(); return () => d.close(); });
</script>

<dialog bind:this={d} style:width="min({largura}px, calc(100vw - 48px))" onclose={() => (E.dialogo = null)} onmousedown={(e) => e.target === d && (E.dialogo = null)} aria-label={titulo}>
  <div class="dentro">
    <header><h2>{titulo}</h2><button class="b chapado icone" onclick={() => (E.dialogo = null)} aria-label={t('fechar')}><Icone n="fecha" /></button></header>
    <div class="corpo">{@render children()}</div>
    {#if pe}<footer>{@render pe()}</footer>{/if}
  </div>
</dialog>

<style>
  dialog { padding: 0; border: 0; border-radius: 14px; background: var(--painel); color: var(--texto); box-shadow: var(--sombra); max-height: calc(100vh - 48px); overflow: hidden; }
  dialog[open] { display: flex; animation: abre 0.16s ease-out; }
  dialog::backdrop { background: rgb(15 9 8 / 0.62); }
  @keyframes abre { from { opacity: 0; transform: translateY(8px); } }
  .dentro { display: flex; flex-direction: column; min-height: 0; width: 100%; }
  header { display: flex; align-items: center; justify-content: space-between; padding: 16px 16px 10px 24px; }
  :global([dir='rtl']) header { padding: 16px 24px 10px 16px; }
  h2 { font-size: 20px; }
  .corpo { padding: 4px 24px 22px; overflow-y: auto; min-height: 0; }
  footer { display: flex; gap: 10px; justify-content: flex-end; align-items: center; padding: 14px 24px; background: var(--painel2); }
</style>
