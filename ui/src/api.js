import { invoke as inv, convertFileSrc } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open, save } from '@tauri-apps/plugin-dialog';
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener';

export const real = '__TAURI_INTERNALS__' in window;
const f = !real && __DEMO__ ? await import('./falso.js') : null;

export const chama = real ? inv : (c, a) => f.chama(c, a);
export const ouve = real ? (e, g) => listen(e, (x) => g(x.payload)) : (e, g) => f.ouve(e, g);
export const url = (p) => (real ? convertFileSrc(p) : f.url(p));
export const abreUrl = (u) => (real ? openUrl(u) : window.open(u));
export const mostra = (p) => (real ? revealItemInDir(p) : null);
export const titulo = (s) => real && getCurrentWindow().setTitle(s);
export async function escolheArquivos(nome, ext) {
  if (!real) return ['/demo/aula 12 - impressora no wifi.mp4'];
  const r = await open({ multiple: true, filters: [{ name: nome, extensions: ext }, { name: '*', extensions: ['*'] }] });
  return r || [];
}
export async function escolhePasta(de) {
  return real ? await open({ directory: true, defaultPath: de || undefined }) : '/demo/saida';
}
export async function escolheDestino(sug, nome, ext) {
  return real ? await save({ defaultPath: sug, filters: [{ name: nome, extensions: [ext] }] }) : sug;
}
export function aoSoltar(g) {
  if (real) getCurrentWebview().onDragDropEvent((e) => g(e.payload.type, e.payload.paths || []));
}
