<script>
  let { v = $bindable(), rotulo = '', dica = '', muda, desligado = false, lado, cor = 'var(--voz)' } = $props();
</script>

<label class="c" title={dica} class:desligado={desligado}>
  <input type="checkbox" role="switch" bind:checked={v} onchange={() => muda?.()} disabled={desligado} />
  <span class="sw" style:--c={cor}></span>
  <span class="r">{rotulo}</span>
  {#if lado}<span class="lado num fraco">{lado}</span>{/if}
</label>

<style>
  .c { display: flex; align-items: center; gap: 10px; min-height: 32px; cursor: pointer; }
  .desligado { opacity: 0.5; cursor: default; }
  input { position: absolute; opacity: 0; }
  .sw { flex: none; width: 32px; height: 18px; border-radius: 9px; background: var(--painel3); position: relative; transition: background 0.15s; }
  .sw::after { content: ''; position: absolute; top: 3px; inset-inline-start: 3px; width: 12px; height: 12px; border-radius: 50%; background: var(--fraco); transition: inset-inline-start 0.15s, background 0.15s; }
  input:checked + .sw { background: var(--c); }
  input:checked + .sw::after { inset-inline-start: 17px; background: var(--painel); }
  input:focus-visible + .sw { outline: 2px solid var(--c); outline-offset: 2px; }
  .r { flex: 1; }
</style>
