//! Separação do que não é voz: ruído constante (ventilador, ar-condicionado) de um lado,
//! sons que acontecem (bipe, clique, porta, moto) do outro.
use crate::dsp::*;
use rayon::prelude::*;

const N: usize = 2048;
const H: usize = 512;

/// Divide o fundo em (sons, constante). A soma dos dois é sempre igual à entrada.
pub fn divide_fundo(x: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let parte = 48000 * 30;
    let folga = 48000 * 2;
    let n = x.len();
    let pedacos: Vec<Vec<f32>> = (0..n.div_ceil(parte).max(1))
        .into_par_iter()
        .map(|p| {
            let (a, b) = (p * parte, ((p + 1) * parte).min(n));
            let (i, f) = (a.saturating_sub(folga), (b + folga).min(n));
            let s = sons(&x[i..f]);
            s[a - i..b - i].to_vec()
        })
        .collect();
    let mut s = Vec::with_capacity(n);
    for (k, p) in pedacos.into_iter().enumerate() {
        // emenda curta entre as partes; como as janelas se sobrepõem, a diferença é mínima
        if k > 0 && s.len() >= 1 && !p.is_empty() {
            let d: f32 = s[s.len() - 1] - p[0];
            let m = s.len();
            let l = 240.min(m);
            for (j, v) in s[m - l..].iter_mut().enumerate() {
                *v -= d * 0.5 * (j as f32 / l as f32);
            }
        }
        s.extend(p);
    }
    let c = x.iter().zip(&s).map(|(a, b)| a - b).collect();
    (s, c)
}

fn sons(x: &[f32]) -> Vec<f32> {
    if x.len() < N {
        return vec![0.0; x.len()];
    }
    let st = Stft::nova(N, H, hann(N));
    let mut q = st.analisa(x, true);
    let (t, b) = (q.len(), N / 2 + 1);
    // potência suavizada em frequência, para o piso não perseguir a granulação do ruído
    let pot: Vec<Vec<f32>> = q
        .par_iter()
        .map(|l| {
            let p: Vec<f32> = l.iter().map(|c| c.norm_sqr()).collect();
            (0..b).map(|k| { let (a, z) = (k.saturating_sub(1), (k + 2).min(b)); p[a..z].iter().sum::<f32>() / (z - a) as f32 }).collect()
        })
        .collect();
    // piso: mediana baixa em janelas de ~3 s, interpolada
    let salto = 24;
    let jan = 144;
    let nos = t.div_ceil(salto) + 1;
    let piso: Vec<Vec<f32>> = (0..nos)
        .into_par_iter()
        .map(|i| {
            let c = (i * salto).min(t - 1);
            let (a, z) = (c.saturating_sub(jan), (c + jan + 1).min(t));
            let mut v = Vec::with_capacity(z - a);
            (0..b)
                .map(|k| {
                    v.clear();
                    v.extend((a..z).step_by(2).map(|j| pot[j][k]));
                    let m = v.len() * 35 / 100;
                    let (_, x, _) = v.select_nth_unstable_by(m, |a, b| a.total_cmp(b));
                    *x * 1.9
                })
                .collect()
        })
        .collect();
    let g: Vec<Vec<f32>> = (0..t)
        .into_par_iter()
        .map(|i| {
            let (n0, f) = (i / salto, (i % salto) as f32 / salto as f32);
            let n1 = (n0 + 1).min(nos - 1);
            (0..b)
                .map(|k| {
                    let p = piso[n0][k] * (1.0 - f) + piso[n1][k] * f + 1e-12;
                    // passa inteiro 12 dB acima do piso, nada até 6 dB
                    let r = 10.0 * (pot[i][k] / p).max(1e-6).log10();
                    ((r - 5.0) / 7.0).clamp(0.0, 1.0)
                })
                .collect()
        })
        .collect();
    q.par_iter_mut().enumerate().for_each(|(i, l)| {
        let (a, z) = (&g[i.saturating_sub(1)], &g[(i + 1).min(t - 1)]);
        for (k, c) in l.iter_mut().enumerate() {
            let viz = g[i][k.saturating_sub(1)].max(g[i][(k + 1).min(b - 1)]);
            // um ponto isolado é granulação do ruído, não um som
            let m = g[i][k] * (0.25 + 0.75 * (a[k].max(z[k])).max(viz * 0.8));
            *c *= m;
        }
    });
    st.sintetiza(&q, true, x.len())
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Evento {
    pub ini: f64,
    pub fim: f64,
    /// quanto passa do piso do ambiente, dB
    pub forca: f32,
    /// som musical/tonal (bipe, alarme) ou batida/ruído (clique, porta)
    pub tonal: bool,
}

/// Acha os sons que se destacam, para a pessoa escolher com um clique quais quer ouvir.
pub fn eventos(sons: &[f32], fundo: &[f32], voz: &[f32]) -> Vec<Evento> {
    let p = 960;
    let (e, f, v) = (envelope_db(sons, p), envelope_db(fundo, p), envelope_db(voz, p));
    if e.is_empty() {
        return vec![];
    }
    let piso = percentil(&f, 30.0).max(-75.0);
    let voz_topo = percentil(&v, 95.0);
    // a camada de sons já vem sem o ventilador: um bipe fraco nela é audível mesmo abaixo do ruído total
    let quieto = percentil(&e, 60.0);
    let lim = (quieto + 10.0).max(piso - 3.0).max(voz_topo - 38.0).max(-58.0);
    let mut r: Vec<Evento> = vec![];
    let mut i = 0;
    while i < e.len() {
        // embaixo da fala sobra resto de consoante; só conta se for quase tão forte quanto a voz
        let vale = |k: usize| e[k] > lim && (v[k] < voz_topo - 26.0 || e[k] > v[k] - 5.0);
        if !vale(i) {
            i += 1;
            continue;
        }
        let ini = i;
        let (mut fim, mut furo, mut max) = (i, 0, e[i]);
        while i < e.len() && furo < 15 {
            if vale(i) {
                fim = i;
                furo = 0;
                max = max.max(e[i]);
            } else {
                furo += 1;
            }
            i += 1;
        }
        if fim + 1 - ini < 2 {
            continue;
        }
        let (a, b) = (ini * p, ((fim + 1) * p).min(sons.len()));
        r.push(Evento { ini: a as f64 / 48000.0, fim: b as f64 / 48000.0, forca: max - piso, tonal: tonalidade(&sons[a..b]) > 0.5 });
    }
    r.sort_by(|a, b| b.forca.total_cmp(&a.forca));
    r.truncate(80);
    r.sort_by(|a, b| a.ini.total_cmp(&b.ini));
    r
}

/// Fração da energia nas raias mais fortes: perto de 1 num bipe, perto de 0 num clique.
fn tonalidade(x: &[f32]) -> f32 {
    let mut y = x[..x.len().min(48000)].to_vec();
    if y.len() < N {
        y.resize(N, 0.0);
    }
    let q = Stft::nova(N, H, hann(N)).analisa(&y, true);
    let mut m = vec![0f32; N / 2 + 1];
    for l in &q {
        for (a, c) in m.iter_mut().zip(l) {
            *a += c.norm_sqr();
        }
    }
    let tot: f32 = m[6..].iter().sum::<f32>() + 1e-12;
    let mut s: Vec<f32> = m[6..].to_vec();
    s.sort_by(|a, b| b.total_cmp(a));
    s[..14].iter().sum::<f32>() / tot
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn bipe_vai_para_sons_e_ventilador_para_constante() {
        let n = 48000 * 12;
        let mut s = 1u32;
        let mut r = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 * 2.0 - 1.0 };
        let vent: Vec<f32> = (0..n).map(|_| r() * 0.02).collect();
        let bip: Vec<f32> = (0..n).map(|i| { let t = i as f32 / 48000.0; if (5.0..5.4).contains(&t) { (2.0 * std::f32::consts::PI * 2400.0 * t).sin() * 0.08 } else { 0.0 } }).collect();
        let x: Vec<f32> = vent.iter().zip(&bip).map(|(a, b)| a + b).collect();
        let (so, co) = divide_fundo(&x);
        let d = |a: usize, b: usize, v: &[f32]| db(rms(&v[a..b]));
        // o bipe passa quase inteiro
        assert!((d(244000, 256000, &so) - d(244000, 256000, &bip)).abs() < 1.0, "{} {}", d(244000, 256000, &so), d(244000, 256000, &bip));
        // fora dele, os sons ficam pelo menos 18 dB abaixo do ventilador
        assert!(d(48000, 200000, &so) < d(48000, 200000, &vent) - 18.0, "{}", d(48000, 200000, &so));
        assert!(x.iter().zip(so.iter().zip(&co)).all(|(a, (b, c))| (a - b - c).abs() < 1e-5));
        let ev = eventos(&so, &x, &vec![0.0; n]);
        assert_eq!(ev.len(), 1, "{ev:?}");
        assert!(ev[0].tonal && (ev[0].ini - 5.0).abs() < 0.05 && (ev[0].fim - 5.4).abs() < 0.06, "{ev:?}");
    }
}
