// A mesma gravação duas vezes, com ruído e tratada, tocando juntas. A divisa escolhe em que ponto uma vira a outra.
const q = (s) => document.querySelector(s);
const caixa = q('#onda'), tela = caixa.querySelector('canvas'), divisa = q('#divisa'), botao = q('#tocar'), estado = q('#estado');
const N = 900;
let picos = null, ctx, bufs, fontes = [], ganhos = [], comeco = 0, tocando = false, dur = 1, pos = 0;
const cor = (v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim();
const corta = () => divisa.value / 1000;

function desenha() {
  const d = devicePixelRatio || 1, l = caixa.clientWidth, a = caixa.clientHeight, x = tela.getContext('2d');
  tela.width = l * d; tela.height = a * d; x.scale(d, d);
  const passo = l > 700 ? 5 : 4, n = Math.floor(l / passo), m = a / 2, h = a * 0.43, k = corta();
  x.lineWidth = passo * 0.58; x.lineCap = 'round';
  for (const limpo of [0, 1]) {
    x.strokeStyle = cor(limpo ? '--voz' : '--ruido'); x.beginPath();
    for (let i = 0; i < n; i++) {
      const s = i / n;
      if ((s >= k) !== !!limpo) continue;
      const v = Math.max(0.006, (picos ? picos[limpo][Math.floor(s * N)] : 0.02) ** 0.62);
      x.moveTo(i * passo + 2, m - v * h); x.lineTo(i * passo + 2, m + v * h);
    }
    x.stroke();
  }
  const g = x.createLinearGradient(0, 0, 0, a);
  g.addColorStop(0, 'transparent'); g.addColorStop(0.2, cor('--voz')); g.addColorStop(0.8, cor('--voz')); g.addColorStop(1, 'transparent');
  x.fillStyle = g; x.fillRect(k * l - 1, 0, 2, a);
  x.fillStyle = cor('--voz'); x.beginPath(); x.roundRect(k * l - 7, m - 22, 14, 44, 7); x.fill();
  x.strokeStyle = cor('--sobre'); x.lineWidth = 1.6; x.beginPath(); for (const o of [-6, 0, 6]) { x.moveTo(k * l - 3, m + o); x.lineTo(k * l + 3, m + o); } x.stroke();
  if (tocando || pos) { x.fillStyle = cor('--texto'); x.fillRect((pos / dur) * l - 1, 0, 2, a); }
}

function quadro() {
  if (!tocando) return;
  pos = ctx.currentTime - comeco;
  if (pos >= dur) return para(true);
  const limpo = pos / dur >= corta();
  ganhos[0].gain.setTargetAtTime(limpo ? 0 : 1, ctx.currentTime, 0.02);
  ganhos[1].gain.setTargetAtTime(limpo ? 1 : 0, ctx.currentTime, 0.02);
  const t = limpo ? 'Agora, com o tratamento.' : 'Como foi gravado.';
  if (estado.textContent !== t) estado.textContent = t;
  desenha();
  requestAnimationFrame(quadro);
}
function para(fim) {
  fontes.forEach((f) => { try { f.stop(); } catch {} });
  tocando = false; botao.textContent = 'Ouvir a diferença';
  if (fim) { pos = 0; estado.textContent = 'Arraste a linha para escolher onde o tratamento começa.'; }
  desenha();
}
async function toca() {
  ctx ??= new AudioContext();
  await ctx.resume();
  if (!bufs) { botao.disabled = true; bufs = await Promise.all(['antes', 'depois'].map(async (n) => ctx.decodeAudioData(await (await fetch(`assets/som/${n}.mp3`)).arrayBuffer()))); botao.disabled = false; dur = Math.min(bufs[0].duration, bufs[1].duration); }
  const de = pos >= dur - 0.1 ? 0 : pos, em = ctx.currentTime + 0.06;
  fontes = []; ganhos = [];
  bufs.forEach((b, i) => { const f = ctx.createBufferSource(), g = ctx.createGain(); f.buffer = b; g.gain.value = (de / dur >= corta()) === !!i ? 1 : 0; f.connect(g).connect(ctx.destination); f.start(em, de); fontes.push(f); ganhos.push(g); });
  comeco = em - de; tocando = true; botao.textContent = 'Pausar';
  requestAnimationFrame(quadro);
}
botao.onclick = () => (tocando ? para(false) : toca().catch(() => { botao.disabled = false; estado.textContent = 'Não consegui tocar neste navegador.'; }));
divisa.oninput = desenha;
new ResizeObserver(desenha).observe(caixa);
fetch('assets/som/picos.json').then((r) => r.json()).then((p) => { picos = p; desenha(); }).catch(() => {});
desenha();

q('#copiar').onclick = async (e) => {
  const b = e.currentTarget;
  try { await navigator.clipboard.writeText(q('#chave').textContent); b.textContent = 'Copiada'; }
  catch { getSelection().selectAllChildren(q('#chave')); b.textContent = 'Selecionada'; }
  setTimeout(() => (b.textContent = 'Copiar a chave'), 2200);
};
