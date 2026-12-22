<script>
  // A onda sendo limpa. Sem `prog`, é a abertura: a limpeza passa uma vez e a onda fica viva, respirando.
  let { picos = null, prog = null } = $props();
  let c = $state(), l = $state(0), a = $state(0);
  const N = 1200;
  const sorte = (i, k) => { const x = Math.sin(i * 127.1 + k * 311.7) * 43758.5453; return x - Math.floor(x); };
  // fala inventada: sílabas agrupadas em palavras, com pausas
  const fala = Float32Array.from({ length: N }, (_, i) => {
    const s = i / N, p = Math.max(0, Math.sin(s * 46 + Math.sin(s * 17) * 2.2)) ** 0.7, f = 0.35 + 0.65 * Math.max(0, Math.sin(s * 9.4 + 0.6)) ** 0.5;
    return p * f * (0.55 + 0.45 * sorte(i, 1)) * (Math.sin(s * 5.1 + 1.2) > -0.55 ? 1 : 0.03);
  });
  const ruido = Float32Array.from({ length: N }, (_, i) => 0.16 + 0.17 * sorte(i, 2) + 0.05 * Math.sin(i / 60));
  let t0 = performance.now();
  $effect(() => {
    if (!c || !l) return;
    const x = c.getContext('2d'), d = window.devicePixelRatio || 1;
    c.width = l * d; c.height = a * d;
    const cor = (v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim();
    const [cr, cv] = [cor('--ruido'), cor('--voz')];
    const parado = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const max = picos ? Math.max(0.02, ...picos) : 1;
    let vivo = true, visto = prog ?? 0;
    const passo = 4, n = Math.floor(l / passo);
    const quadro = (agora) => {
      if (!vivo) return;
      const t = (agora - t0) / 1000;
      if (prog != null) visto += (prog - visto) * 0.08;
      const lim = prog != null ? visto : parado ? 0.62 : Math.min(0.62, 0.62 * (1 - Math.pow(1 - Math.min(1, t / 2.6), 3)));
      x.setTransform(d, 0, 0, d, 0, 0);
      x.clearRect(0, 0, l, a);
      const m = a / 2, h = a * 0.44;
      x.lineWidth = 2.4; x.lineCap = 'round';
      for (const lado of [0, 1]) {
        x.strokeStyle = lado ? cr : cv;
        x.beginPath();
        for (let i = 0; i < n; i++) {
          const s = i / n;
          if (s < lim ? lado : !lado) continue;
          const k = Math.floor(s * N);
          let v;
          if (picos) {
            const b = (picos[k] / max) ** 0.62;
            // do lado já tratado, o piso de ruído some e o corpo da voz fica
            v = lado ? b : Math.max(0.006, (b - 0.3) / 0.7) ** 1.05;
          } else {
            const o = parado ? 1 : 0.9 + 0.1 * Math.sin(t * 1.7 + i * 0.09);
            v = lado ? Math.min(1, fala[k] * 0.8 + ruido[(k + (parado ? 0 : Math.floor(t * 24) * 37)) % N]) : Math.max(0.006, fala[k] * o);
          }
          x.moveTo(i * passo + 2, m - v * h);
          x.lineTo(i * passo + 2, m + v * h);
        }
        x.stroke();
      }
      const lx = lim * l;
      const g = x.createLinearGradient(0, 0, 0, a);
      g.addColorStop(0, 'transparent'); g.addColorStop(0.25, cv); g.addColorStop(0.75, cv); g.addColorStop(1, 'transparent');
      x.fillStyle = g;
      x.fillRect(lx - 1, 0, 2, a);
      if (!parado || prog != null) requestAnimationFrame(quadro);
    };
    requestAnimationFrame(quadro);
    return () => (vivo = false);
  });
</script>

<span class="o" bind:clientWidth={l} bind:clientHeight={a}><canvas bind:this={c}></canvas></span>

<style>
  .o { flex: 1; min-height: 80px; width: 100%; position: relative; display: block; direction: ltr; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
</style>
