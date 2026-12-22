// Todos os textos ficam em src/textos/<idioma>.json. O que faltar num idioma aparece em inglês.
const arqs = import.meta.glob('./textos/*.json', { eager: true, import: 'default' });
export const TEXTOS = Object.fromEntries(Object.entries(arqs).map(([k, v]) => [k.match(/([^/]+)\.json$/)[1], v]));
export const IDIOMAS_UI = ['pt-BR', 'en', 'es', 'fr', 'de', 'it', 'hi', 'zh-CN', 'ja', 'ko', 'id', 'ms', 'ru', 'tr', 'vi', 'ar'].filter((c) => TEXTOS[c]);
const I = $state({ cod: 'pt-BR' });

export function acha(c) {
  c = c || '';
  return IDIOMAS_UI.find((i) => i.toLowerCase() === c.toLowerCase()) || IDIOMAS_UI.find((i) => i.slice(0, 2) === c.slice(0, 2).toLowerCase()) || 'en';
}
export function usa(c) {
  I.cod = acha(c);
  document.documentElement.lang = I.cod;
  document.documentElement.dir = I.cod === 'ar' ? 'rtl' : 'ltr';
  document.title = t('app');
}
export const idioma = () => I.cod;
export function t(k, v) {
  let s = TEXTOS[I.cod]?.[k] ?? TEXTOS.en?.[k] ?? TEXTOS['pt-BR'][k] ?? k;
  if (v) for (const a in v) s = s.replaceAll(`{${a}}`, v[a]);
  return s;
}
export const existe = (k) => k in TEXTOS['pt-BR'];
export const numero = (n, casas = 0) => new Intl.NumberFormat(I.cod === 'ar' ? 'ar-u-nu-latn' : I.cod, { minimumFractionDigits: casas, maximumFractionDigits: casas }).format(n).replace('-', '−');
export function tamanho(b) {
  return b > 9.95e8 ? `${numero(b / 1e9, 1)} GB` : b > 9.5e5 ? `${numero(b / 1e6)} MB` : `${numero(Math.max(1, b / 1e3))} KB`;
}
/** 75.3 → 1:15 ou 1:15,3 */
export function tempo(s, dec = 0) {
  s = Math.max(0, s || 0);
  const p = 10 ** dec;
  let x = Math.round(s * p);
  const f = x % p;
  x = Math.floor(x / p);
  const h = Math.floor(x / 3600), m = Math.floor(x / 60) % 60, g = x % 60;
  return (h ? h + ':' + String(m).padStart(2, '0') : m) + ':' + String(g).padStart(2, '0') + (dec ? (I.cod === 'en' || I.cod === 'zh-CN' || I.cod === 'ja' ? '.' : ',') + String(f).padStart(dec, '0') : '');
}
export function leTempo(s) {
  const v = String(s).trim().replace(',', '.').split(':').map(Number);
  if (!v.length || v.some((x) => !Number.isFinite(x))) return null;
  return v.reduce((a, b) => a * 60 + b, 0);
}
const nomes = {};
export function nomeIdioma(c) {
  try {
    nomes[I.cod] ??= new Intl.DisplayNames([I.cod], { type: 'language', languageDisplay: 'standard' });
    const s = nomes[I.cod].of(c);
    return s.charAt(0).toUpperCase() + s.slice(1);
  } catch {
    return c;
  }
}
