<script>
  // Controle deslizante com cara de fader de mesa de som. Dois cliques voltam ao padrão.
  let { rotulo, v = $bindable(), min = 0, max = 1, passo = 0.01, padrao = 0, mostra, cor = 'var(--voz)', dica = '', muda, solta, pontas = null } = $props();
  const p = $derived(Math.min(1, Math.max(0, (v - min) / (max - min))));
  const zero = $derived(min < 0 ? -min / (max - min) : 0);
  const id = $props.id();
</script>

<div class="f" style:--c={cor} title={dica}>
  <div class="l">
    <label for={id}>{rotulo}</label>
    <span class="num" class:mexeu={Math.abs(v - padrao) > passo / 2}>{mostra ? mostra(v) : v}</span>
  </div>
  <div class="t">
    <div class="trilho"></div>
    <div class="cheio" style:inset-inline-start="{Math.min(p, zero) * 100}%" style:width="{Math.abs(p - zero) * 100}%"></div>
    <div class="botao" style:inset-inline-start="calc({p} * (100% - 10px))"></div>
    <input {id} type="range" {min} {max} step={passo} bind:value={v} oninput={() => muda?.()} onchange={() => solta?.()} ondblclick={() => { v = padrao; muda?.(); solta?.(); }} />
  </div>
  {#if pontas}<div class="pontas pequeno fraco"><span>{pontas[0]}</span><span>{pontas[1]}</span></div>{/if}
</div>

<style>
  .f { padding: 5px 0; }
  .l { display: flex; justify-content: space-between; gap: 10px; }
  .num { color: var(--fraco); white-space: nowrap; }
  .num.mexeu { color: var(--texto); font-weight: 650; }
  .t { position: relative; height: 24px; }
  .trilho, .cheio { position: absolute; top: 10px; height: 4px; border-radius: 2px; }
  .trilho { inset-inline: 0; background: var(--painel3); }
  .cheio { background: var(--c); }
  .botao { position: absolute; top: 3px; width: 10px; height: 18px; border-radius: 3px; background: var(--texto); box-shadow: 0 0 0 3px var(--painel); }
  .botao::after { content: ''; position: absolute; inset: 8px 1.5px; background: var(--painel); }
  input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; cursor: ew-resize; }
  .t:has(input:focus-visible) .botao { outline: 2px solid var(--c); outline-offset: 2px; }
  .pontas { display: flex; justify-content: space-between; margin-top: -1px; }
</style>
