// Dados inventados para abrir a tela no navegador durante o desenvolvimento. Não entram no programa.
const ouv = {};
const manda = (e, v) => (ouv[e] || []).forEach((g) => g(v));
export const ouve = async (e, g) => { (ouv[e] ??= []).push(g); return () => {}; };
const P = new URLSearchParams(location.search);
const DUR = 184.6;
const TXT = `Muita gente compra uma impressora nova e desiste na hora de colocar no Wi-Fi. O problema quase nunca é a impressora. Normalmente o celular está na rede de cinco giga, né, e a impressora só enxerga a de dois ponto quatro. Então, antes de qualquer coisa, abra as configurações do roteador e separe as as duas redes. Depois disso, segure o botão de Wi-Fi por, segure o botão de Wi-Fi por cinco segundos até a luz começar a piscar. O bipe que você ouviu agora quer dizer que ela entrou no modo de conexão. Se não funcionar, calma, porque existe um segundo caminho. Você consegue economizar quase duzentos reais por ano só trocando o cartucho pela versão de tanque de tinta. E aqui vai uma ressalva importante: a garantia cobre defeito de fábrica, mas não cobre mau uso. Se este vídeo ajudou, deixe o seu gostei, inscreva-se no canal e conte nos comentários qual é a marca da sua impressora.`;
const pal = [];
let s = 1.2;
for (const w of TXT.split(' ')) {
  const d = 0.1 + w.length * 0.055;
  pal.push({ ini: +s.toFixed(2), fim: +(s + d).toFixed(2), txt: w, conf: w === 'cartucho' ? 0.4 : 0.95 });
  s += d + (/[.:]$/.test(w) ? 1.3 : /,$/.test(w) ? 0.42 : 0.07);
}
const k = (DUR - 3) / s;
pal.forEach((p) => { p.ini = +(p.ini * k).toFixed(2); p.fim = +(p.fim * k).toFixed(2); });
const itens = [];
let id = 0;
const poe = (ini, fim, motivo, txt = '', ativo = true, pl = null) => itens.push({ id: ++id, ini, fim, motivo, txt, ativo, pal: pl });
poe(0, pal[0].ini - 0.1, 'silencio');
pal.forEach((p, i) => {
  const q = pal[i + 1];
  if (p.txt === 'né,') poe(p.ini, p.fim, 'muleta', p.txt, true, [i, i + 1]);
  if (p.txt === 'Então,') poe(p.ini, p.fim, 'muleta', p.txt, false, [i, i + 1]);
  if (p.txt === 'as' && q?.txt === 'as') poe(p.ini, p.fim, 'repeticao', p.txt, true, [i, i + 1]);
  if (p.txt === 'segure' && pal[i + 6]?.txt === 'segure') poe(p.ini, pal[i + 5].fim, 'recomeco', 'segure o botão de Wi-Fi por,', true, [i, i + 6]);
  if (q && q.ini - p.fim > 0.8) { poe(p.fim + 0.1, q.ini - 0.1, 'silencio'); if (i % 3 === 0) poe(q.ini - 0.5, q.ini - 0.2, 'respiro'); }
});
itens.sort((a, b) => a.ini - b.ini);
const cortes = () => { const v = itens2().filter((i) => i.ativo).map((i) => [i.ini, i.fim]).sort((a, b) => a[0] - b[0]); const r = []; for (const c of v) { const u = r.at(-1); if (u && c[0] <= u[1] + 0.02) u[1] = Math.max(u[1], c[1]); else r.push([...c]); } return r; };
const ajustes = { voz: 0, sons: 0, ruido: 0, musica: 0, estudio: -1, graves: 0, medios: 0, presenca: 0, brilho: 0, sibilos: 0.25, compressao: 0.25, nivelar: 0.45, respiros: 0.3, alvo: -14, teto: -1 };
const regras = { silencios: true, min_silencio: 0.55, folga_depois: 0.14, folga_antes: 0.1, respiros: true, hesitacoes: true, muletas: true, repeticoes: true, recomecos: true, sensibilidade: 32, extras: [], idioma: 'pt' };
const comTexto = P.get('texto') !== '0';
const bip = pal.find((p) => p.txt === 'bipe').ini;
const ed = { ajustes, zonas: P.has('zona') ? [{ ini: bip - 2.1, fim: bip - 0.6, modo: 'sons', nivel: 1 }] : [], palavras: comTexto ? pal : [], regras, itens: comTexto ? itens : [], partes: P.has('parte') ? [{ ini: 20, fim: 64, nome: '' }, { ini: 90, fim: 131, nome: 'Tanque' }] : [], idioma_fala: comTexto ? 'pt' : '' };
const itens2 = () => ed.itens;
const DUB = [['en-US', 'English (US)'], ['en-GB', 'English (UK)'], ['es-419', 'Español (Latinoamérica)'], ['fr-FR', 'Français'], ['de-DE', 'Deutsch'], ['hi-IN', 'हिन्दी'], ['zh-CN', '中文（普通话）'], ['ja-JP', '日本語'], ['id-ID', 'Bahasa Indonesia'], ['ms-MY', 'Bahasa Melayu'], ['ko-KR', '한국어'], ['ar', 'العربية'], ['bn-BD', 'বাংলা'], ['ur-PK', 'اردو'], ['ru-RU', 'Русский'], ['it-IT', 'Italiano'], ['tr-TR', 'Türkçe'], ['vi-VN', 'Tiếng Việt'], ['th-TH', 'ไทย'], ['tl-PH', 'Filipino'], ['pl-PL', 'Polski'], ['nl-NL', 'Nederlands'], ['ta-IN', 'தமிழ்'], ['te-IN', 'తెలుగు'], ['pt-BR', 'Português (Brasil)']].map(([cod, nome]) => ({ cod, nome }));
const EN = ['Many people buy a new printer and give up when it is time to connect it to the Wi-Fi.', 'The problem is almost never the printer.', 'Usually the phone is on the five gigahertz network, and the printer only sees the two point four one.', 'So before anything else, open the router settings and separate the two networks.', 'After that, hold the Wi-Fi button for five seconds until the light starts blinking.', 'The beep you just heard means it has entered connection mode.', "If it doesn't work, relax, because there is a second way."];
const PT = TXT.split(/(?<=\.)\s/);
const dub = (idioma, falada) => ({ idioma, traduzida: true, falada, duracao: DUR, linhas: EN.map((e, i) => ({ ini: 1.3 + i * 11, fim: 6 + i * 11, ate: 8 + i * 11, orig: PT[i], txt: e, dur: 4.4, ritmo: 1, audio: falada ? 'x' : '', aviso: i === 2 ? 'corrido' : '' })) });
const H = (i, q) => { const x = Math.sin(i * 12.9898 + q * 78.233) * 43758.5453; return x - Math.floor(x); };
const fala = (t) => { const p = pal.find((p) => t >= p.ini - 0.03 && t <= p.fim + 0.05); return p ? 0.35 * Math.sin(Math.PI * Math.min(1, Math.max(0, (t - p.ini + 0.03) / (p.fim - p.ini + 0.08)))) ** 0.6 * (0.6 + 0.4 * Math.abs(Math.sin(t * 19))) : 0; };
const EVT = [{ ini: bip - 1.9, fim: bip - 1.2, forca: 24, tonal: true }, { ini: bip - 0.95, fim: bip - 0.65, forca: 21, tonal: true }, { ini: 9.4, fim: 9.5, forca: 14, tonal: false }, { ini: 77.1, fim: 77.4, forca: 12, tonal: false }, { ini: 121, fim: 121.2, forca: 11, tonal: false }];
let pos = 0, liga = false;
setInterval(() => { if (liga) { pos += 0.033; const c = cortes().find((c) => pos >= c[0] && pos < c[1]); if (c) pos = c[1]; manda('pos', [pos, true, fala(pos) * 1.6]); } }, 33);
const nomes = ['aula 12 - impressora no wifi.mp4', 'review pura 80 pro bruto.mov', 'entrevista palmas.wav'];
const lista = P.has('vazio') ? [] : nomes.map((n, i) => ({ id: i + 1, nome: n, caminho: 'C:\\Videos\\' + n, estado: i === 0 && !P.has('trata') ? 'pronto' : i === 0 || (i === 1 && !P.has('trata')) ? 'tratando' : 'fila', erro: '', video: i < 2, duracao: DUR }));
const tarefas = P.has('vazio') ? [] : [{ id: 1, t: { tarefa: 'trata', arq: P.has('trata') ? 1 : 2 }, estado: 'rodando', etapa: 'regenerando', prog: 0.46, erro: '', saidas: [] }, { id: 2, t: { tarefa: 'trata', arq: 3 }, estado: 'fila', etapa: '', prog: 0, erro: '', saidas: [] }];
const M = (id, funcao, nome, autor, licenca, bytes, pronto, padrao, resumo = '') => ({ id, funcao, nome, autor, licenca, comercial: true, pagina: 'https://huggingface.co', arquivos: [], adaptador: '', padrao, pronto, bytes, resumo });
export const url = () => P.get('video') || '/amostra.mp4';
export async function chama(c, a = {}) {
  await 0;
  switch (c) {
    case 'inicio': return { config: { idioma: P.get('l') || 'pt-BR', tema: P.get('tema') || 'escuro', pasta_saida: '', limite_gb: 20, usar_placa: true, volume: 1, ajustes, regras, transcricao: 'transcricao-parakeet', traducao: 'traducao-gemma4-e4b', voz: 'voz-zonos3-mini', exportacao: null, dub_idiomas: ['en-US', 'es-419', 'hi-IN'] }, lista, versao: '1.0.0', extensoes: ['mp4', 'wav'], idioma_sistema: 'pt-BR', dub_idiomas: DUB };
    case 'lista_tarefas': return tarefas;
    case 'abre': return structuredClone({ info: { caminho: 'C:\\Videos\\' + nomes[0], nome: nomes[0], duracao: DUR, tamanho: 4e8, formato: 'mp4', video: P.has('audio') ? null : { codec: 'h264', largura: 1920, altura: 1080, fps: 30 }, faixas: [{ canais: 1 }] }, diag: { ruido_db: 14, reducao_db: 38, eco_db: -24, lufs_antes: -27.3, pico_antes: -8, alcance: 17800, estourado: false, regenerado: 1 }, eventos: EVT, edicao: ed, cortes: cortes(), duracao: DUR, canais: 1, dublagens: comTexto ? [dub('en-US', true), dub('es-419', false)] : [] });
    case 'onda': { const v = new Float32Array(a.colunas * 2), p = (a.ate - a.de) / a.colunas; for (let i = 0; i < a.colunas; i++) { const t = a.de + i * p, q = Math.floor(t * 200); const e = EVT.find((e) => t >= e.ini && t <= e.fim); const f = fala(t), r = 0.022 + 0.018 * H(q, 1) + 0.008 * Math.sin(t / 7); const z = a.qual === 'sons' ? (e ? (e.tonal ? 0.2 : 0.12) * (0.7 + 0.3 * H(q, 5)) : 0.0015) : a.qual === 'original' ? f + r + (e ? 0.13 : 0) : f * 0.97 + 0.0006; v[i * 2] = -z * (0.8 + 0.2 * H(q, 3)); v[i * 2 + 1] = z * (0.8 + 0.2 * H(q, 4)); } return v.buffer; }
    case 'ajusta': ed.zonas = a.zonas; ed.ajustes = a.ajustes; return cortes();
    case 'itens': ed.itens = a.itens; return cortes();
    case 'sugere': return { itens: ed.itens, cortes: cortes() };
    case 'toca': liga = a.liga; manda('pos', [pos, liga, 0]); return;
    case 'vai': pos = a.s; manda('pos', [pos, liga, 0]); return;
    case 'pasta_padrao': return 'C:\\Videos';
    case 'previa_corte': return { ideal: 140.2, copia: 149.8, exato: 140.2, regravado: 11.6, gop: 2, pode_exato: true };
    case 'modelos': return { versao: 1, itens: [M('tratamento-fg-1', 'tratamento', 'FG Voz 1', 'MossFormer2, UniPASE', 'Apache 2.0', 1.21e9, true, true), M('transcricao-parakeet', 'transcricao', 'Parakeet TDT 0.6B v3', 'NVIDIA', 'CC BY 4.0', 6.7e8, true, true), M('transcricao-whisper', 'transcricao', 'Whisper large v3 turbo', 'OpenAI', 'MIT', 5.7e8, false, false), M('traducao-gemma4-e4b', 'traducao', 'Gemma 4 E4B', 'Google', 'Apache 2.0', 5.15e9, false, true), M('voz-zonos3-mini', 'voz', 'ZONOS3 Mini', 'Zyphra', 'Apache 2.0', 1.16e9, false, true)] };
    case 'modelo_busca': return [{ repo: 'ggerganov/whisper.cpp', licenca: 'mit', comercial: true, baixados: 912345, atualizado: '2026-11-02' }, { repo: 'alguem/whisper-nc', licenca: 'cc-by-nc-4.0', comercial: false, baixados: 2210, atualizado: '2026-08-14' }];
    case 'modelo_arquivos': return [{ nome: 'ggml-medium-q5_0.bin', bytes: 5.4e8 }, { nome: 'ggml-large-v3-turbo-q5_0.bin', bytes: 5.7e8 }];
    case 'espaco': return { trabalho: 3.4e9, modelos: 7.6e9 };
    case 'tarefa': return 9;
    case 'adiciona': return [];
  }
}
setTimeout(() => { if (P.has('trata')) manda('bruta', { arq: 1, picos: Array.from({ length: 1200 }, (_, i) => fala((i / 1200) * DUR) + 0.05 + 0.04 * H(i, 1)) }); manda('volume', { lufs: -27, ganho: 13 }); if (P.has('pos')) chama('vai', { s: +P.get('pos') }); }, 100);
