// Estado da janela. O motor guarda a verdade; aqui fica o que a tela precisa para desenhar.
import { chama, ouve, aoSoltar, escolheArquivos, titulo } from './api.js';
import { t, usa, existe } from './i18n.svelte.js';

export const E = $state({
  cfg: null, versao: '', ext: [], dubIdiomas: [],
  lista: [], atual: null, p: null, abrindo: false,
  tarefas: [], brutas: {},
  pos: 0, tocando: false, pico: 0, original: false, pular: true, laco: false,
  aba: 'som', sel: null, vista: { ini: 0, fim: 1 },
  ganho: 0, lufs: null,
  dialogo: null, soltando: false, avisos: [], versaoOnda: 0, dubVer: null, dubSel: [],
});

let nAviso = 0;
export function avisa(txt, tipo = 'info', acao) {
  const id = ++nAviso;
  E.avisos.push({ id, txt, tipo, acao });
  setTimeout(() => (E.avisos = E.avisos.filter((a) => a.id !== id)), tipo === 'erro' ? 12000 : 6000);
}
export function explica(e) {
  const s = String(e?.message ?? e);
  const c = s.match(/^([a-z_]+)(?::\s*([\s\S]*))?$/);
  if (c && existe('erro.' + c[1])) return t('erro.' + c[1], { d: c[2] || '' });
  for (const p of s.split(':')) if (existe('erro.' + p.trim())) return t('erro.' + p.trim(), { d: '' });
  return t('erro.outro', { d: s.slice(0, 300) });
}
export const tenta = async (f) => {
  try { return await f(); } catch (e) { avisa(explica(e), 'erro'); }
};

let salvaT;
export function salvaCfg() {
  clearTimeout(salvaT);
  salvaT = setTimeout(() => chama('config', { nova: $state.snapshot(E.cfg) }), 250);
}
export function tema() {
  document.documentElement.dataset.tema = E.cfg.tema;
}

// ------------------------------------------------------------ arquivos
export async function adiciona(caminhos) {
  if (!caminhos?.length) return;
  const v = await tenta(() => chama('adiciona', { caminhos }));
  if (!v) return;
  if (!v.length) return avisa(t('nada_aberto'), 'erro');
  if (E.atual == null || v.length === 1) seleciona(v[0]);
}
export const pede = async () => adiciona(await escolheArquivos(t('filtro_midia'), E.ext));
export async function seleciona(id) {
  if (E.atual === id && E.p) return;
  E.atual = id;
  E.p = null;
  E.sel = null;
  const a = E.lista.find((x) => x.id === id);
  if (a?.estado === 'pronto') await abre(id);
}
async function abre(id) {
  E.abrindo = true;
  const p = await tenta(() => chama('abre', { id }));
  E.abrindo = false;
  if (!p || E.atual !== id) return;
  E.p = p;
  E.pos = 0;
  E.vista = { ini: 0, fim: p.duracao };
  E.versaoOnda++;
  E.dubVer = p.dublagens[0]?.idioma ?? null;
  nomeia();
  ouveOriginal(false);
}
async function recarrega(id) {
  if (E.atual !== id || !E.p) return;
  const p = await tenta(() => chama('abre', { id }));
  if (p && E.atual === id) {
    E.p = p;
    if (!E.dubVer || !p.dublagens.some((d) => d.idioma === E.dubVer)) E.dubVer = p.dublagens[0]?.idioma ?? null;
  }
}
export const nomeia = () => titulo(E.p ? `${E.p.info.nome} — ${t('app')}` : t('app'));
export async function remove(id) {
  await chama('remove', { id });
  if (E.atual === id) {
    E.atual = null;
    E.p = null;
    nomeia();
    const o = E.lista.find((a) => a.id !== id);
    if (o) seleciona(o.id);
  }
}

// ------------------------------------------------------------ edição
let ajT;
export function ajusta() {
  clearTimeout(ajT);
  ajT = setTimeout(async () => {
    const id = E.atual, e = E.p?.edicao;
    if (!e) return;
    const c = await tenta(() => chama('ajusta', { id, ajustes: $state.snapshot(e.ajustes), zonas: $state.snapshot(e.zonas) }));
    if (c && E.atual === id && E.p) E.p.cortes = c;
  }, 30);
}
export async function itens() {
  const id = E.atual;
  const c = await tenta(() => chama('itens', { id, itens: $state.snapshot(E.p.edicao.itens) }));
  if (c && E.atual === id && E.p) E.p.cortes = c;
}
let sgT;
export function sugere() {
  clearTimeout(sgT);
  sgT = setTimeout(async () => {
    const id = E.atual;
    const r = await tenta(() => chama('sugere', { id, regras: $state.snapshot(E.p.edicao.regras) }));
    if (r && E.atual === id && E.p) {
      E.p.edicao.itens = r.itens;
      E.p.cortes = r.cortes;
    }
  }, 160);
}
export const partes = () => tenta(() => chama('partes', { id: E.atual, partes: $state.snapshot(E.p.edicao.partes) }));

export const novoId = () => E.p.edicao.itens.reduce((a, i) => Math.max(a, i.id), 0) + 1;
export function corta(ini, fim, pal = null, txt = '') {
  E.p.edicao.itens.push({ id: novoId(), ini, fim, motivo: 'manual', txt, ativo: true, pal });
  itens();
}
/** Traz de volta tudo que foi cortado entre ini e fim. */
export function devolve(ini, fim) {
  const novo = [];
  for (const i of E.p.edicao.itens) {
    if (i.fim <= ini + 0.001 || i.ini >= fim - 0.001) { novo.push(i); continue; }
    if (i.motivo !== 'manual') { novo.push({ ...i, ativo: false }); continue; }
    if (i.ini < ini - 0.02) novo.push({ ...i, fim: ini, pal: null });
    if (i.fim > fim + 0.02) novo.push({ ...i, id: novoId() + novo.length, ini: fim, pal: null });
  }
  E.p.edicao.itens = novo;
  itens();
}
export function zona(ini, fim, modo) {
  const z = E.p.edicao.zonas.filter((z) => z.fim <= ini || z.ini >= fim);
  z.push({ ini, fim, modo, nivel: 1 });
  E.p.edicao.zonas = z.sort((a, b) => a.ini - b.ini);
  ajusta();
}

// ------------------------------------------------------------ reprodução
export const toca = (liga = !E.tocando) => { if (E.p) chama('toca', { liga }); };
export function vai(s) {
  if (!E.p) return;
  E.pos = Math.min(Math.max(0, s), E.p.duracao);
  chama('vai', { s: E.pos });
}
export function ouveOriginal(sim) { E.original = sim; chama('ouve_original', { sim }); }
export function pulaCortes(sim) { E.pular = sim; chama('pula_cortes', { sim }); }
export function laco(liga) {
  E.laco = liga && !!E.sel;
  chama('laco', { trecho: E.laco ? [E.sel.ini, E.sel.fim] : null });
  if (E.laco) { vai(E.sel.ini); toca(true); }
}
export function ouveTrecho(ini, fim) {
  E.sel = { ini, fim };
  laco(true);
}

// ------------------------------------------------------------ tarefas
export const faz = (x) => tenta(() => chama('tarefa', { t: x }));
export const cancela = (id) => chama('cancela', { id });
export const andando = (arq, ...tipos) => E.tarefas.find((x) => (x.estado === 'fila' || x.estado === 'rodando') && (arq == null || x.t.arq === arq) && (!tipos.length || tipos.includes(x.t.tarefa)));

export function etapa(x) {
  const [k, c] = (x.etapa || '').split(':');
  if (x.estado === 'fila') return t('na_fila');
  return k ? t('etapa.' + k, { i: c || '' }) : t('etapa.comecando');
}

function chegou(x) {
  const k = E.tarefas.findIndex((a) => a.id === x.id);
  const antes = k >= 0 ? E.tarefas[k].estado : null;
  if (k >= 0) E.tarefas[k] = x;
  else E.tarefas.push(x);
  if (x.estado === antes || x.estado === 'fila' || x.estado === 'rodando') return;
  const q = x.t.tarefa;
  if (x.estado === 'erro') avisa(explica(x.erro), 'erro');
  if (x.estado === 'pronto') {
    if (['transcreve', 'revisa_erros', 'dubla'].includes(q)) recarrega(x.t.arq);
    if (x.saidas.length) avisa(t(x.saidas.length > 1 ? 'salvos' : 'salvo', { n: x.saidas.length, a: x.saidas[0].split(/[\\/]/).pop() }), 'certo', { txt: t('mostrar_pasta'), arq: x.saidas[0] });
  }
  if (q === 'dubla' && x.estado !== 'pronto') recarrega(x.t.arq);
}

export async function comeca() {
  const i = await chama('inicio');
  E.cfg = i.config;
  E.lista = i.lista;
  E.versao = i.versao;
  E.ext = i.extensoes;
  E.dubIdiomas = i.dub_idiomas;
  E.dubSel = [...(i.config.dub_idiomas || [])];
  usa(E.cfg.idioma || i.idioma_sistema);
  nomeia();
  tema();
  E.tarefas = await chama('lista_tarefas');
  await ouve('pos', ([p, l, m]) => { E.pos = p; E.tocando = l; E.pico = m; });
  await ouve('volume', (v) => { E.lufs = v.lufs; E.ganho = v.ganho; });
  await ouve('tarefa', chegou);
  await ouve('bruta', (b) => { E.brutas[b.arq] = b.picos; });
  await ouve('projeto', recarrega);
  await ouve('lista', (v) => {
    E.lista = v;
    const a = v.find((x) => x.id === E.atual);
    if (a?.estado === 'pronto' && !E.p && !E.abrindo) abre(a.id);
    if (E.atual == null && v.length) seleciona(v[0].id);
  });
  aoSoltar((tipo, c) => {
    E.soltando = tipo === 'enter' || tipo === 'over';
    if (tipo === 'drop') adiciona(c);
  });
  if (E.lista.length) seleciona(E.lista[0].id);
  requestAnimationFrame(() => setTimeout(() => chama('mostra_janela'), 30));
}
