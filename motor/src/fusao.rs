//! Camada própria do FG: une a voz real (só limpa) com a voz regenerada.
//!
//! A limpeza guarda a sua voz de verdade, mas deixa sala e restos de barulho. A regenerada sai limpa e seca, mas só
//! vai até 8 kHz e pode mudar o equilíbrio de graves e agudos. Aqui a regenerada serve de molde: mostra em cada
//! instante e faixa quanta energia é voz, e a voz real é esculpida por esse molde. Para gravação difícil, os graves e
//! médios vêm da regenerada, com o timbre devolvido à curva da voz real, e os agudos vêm da real esculpida.
use crate::dsp::*;
use crate::projeto::Diagnostico;
use rayon::prelude::*;

const SR: f32 = 48000.0;
/// até onde a regenerada tem informação confiável
const CORTE: f32 = 7300.0;

pub struct Fusao {
    /// desacordo entre as duas vozes, a cada 256 amostras
    pub dif: Vec<f32>,
    pub voz: Vec<f32>,
    pub estudio: Vec<f32>,
    pub diag: Diagnostico,
}

type Q = Vec<Vec<C32>>;
fn pot(q: &Q) -> Vec<Vec<f32>> {
    q.par_iter().map(|l| l.iter().map(|c| c.norm_sqr()).collect()).collect()
}
/// Suaviza na frequência, com largura que cresce para o agudo (como o ouvido).
fn suaviza(p: &[Vec<f32>], larg: f32, res: f32) -> Vec<Vec<f32>> {
    p.par_iter()
        .map(|l| {
            let n = l.len();
            let mut c = vec![0f64; n + 1];
            for i in 0..n {
                c[i + 1] = c[i] + l[i] as f64;
            }
            (0..n)
                .map(|i| {
                    let bw = larg.max(i as f32 * res * 0.12) / res / 2.0;
                    let a = (i as f32 - bw).floor().max(0.0) as usize;
                    let b = ((i as f32 + bw).ceil() as usize + 1).min(n);
                    ((c[b] - c[a]) / (b - a) as f64) as f32
                })
                .collect()
        })
        .collect()
}
fn media3(p: &[Vec<f32>]) -> Vec<Vec<f32>> {
    let t = p.len();
    (0..t).into_par_iter().map(|i| { let (a, b) = (&p[i.saturating_sub(1)], &p[(i + 1).min(t - 1)]); (0..p[i].len()).map(|k| (a[k] + p[i][k] + b[k]) / 3.0).collect() }).collect()
}

/// Curva (dB por raia) que leva o timbre de `b` ao de `a`, medida só onde há fala forte.
fn timbre(a: &[Vec<f32>], b: &[Vec<f32>], res: f32, lim: f32) -> Vec<f32> {
    let n = a[0].len();
    let (k0, k1) = ((100.0 / res) as usize, ((4000.0 / res) as usize).min(n));
    let e: Vec<f32> = a.iter().map(|l| l[k0..k1].iter().sum()).collect();
    let q = percentil(&e, 70.0);
    let (mut sa, mut sb) = (vec![1e-12f64; n], vec![1e-12f64; n]);
    for (i, v) in e.iter().enumerate() {
        if *v >= q {
            for k in 0..n {
                sa[k] += a[i][k] as f64;
                sb[k] += b[i][k] as f64;
            }
        }
    }
    let mut h: Vec<f32> = (0..n).map(|k| (10.0 * (sa[k] / sb[k]).log10()) as f32).collect();
    // suaviza em ~1/4 de oitava, para não copiar ressonância de sala como se fosse timbre
    let c = h.clone();
    for (k, v) in h.iter_mut().enumerate() {
        let bw = ((k as f32 * 0.16).max(140.0 / res)) as usize + 1;
        let (i, j) = (k.saturating_sub(bw), (k + bw + 1).min(n));
        *v = (c[i..j].iter().sum::<f32>() / (j - i) as f32).clamp(-lim, lim);
    }
    let kb = (CORTE / res) as usize;
    if kb + 1 < n {
        let m = h[kb.saturating_sub(6)..kb].iter().sum::<f32>() / 6.0;
        h[kb..].iter_mut().for_each(|v| *v = m);
    }
    h
}

/// Esculpe `nat` com o molde `ger`. `piso`/`teto` limitam quanto cada faixa pode descer ou subir, em dB.
fn esculpe(a: &Q, pa: &[Vec<f32>], pb: &[Vec<f32>], res: f32, piso: f32, teto: f32) -> Q {
    let (sa, sb) = (media3(&suaviza(pa, 170.0, res)), media3(&suaviza(pb, 170.0, res)));
    let (k0, kb) = ((3500.0 / res) as usize, (CORTE / res) as usize);
    a.par_iter()
        .enumerate()
        .map(|(i, l)| {
            let g: Vec<f32> = (0..l.len()).map(|k| (10.0 * ((sb[i][k] + 1e-13) / (sa[i][k] + 1e-13)).log10()).clamp(piso, teto)).collect();
            // acima do alcance do molde, segue o que a faixa vizinha fez
            let viz = (g[k0..kb].iter().sum::<f32>() / (kb - k0) as f32).min(0.0);
            l.iter()
                .enumerate()
                .map(|(k, c)| {
                    let r = ((k as f32 * res - CORTE + 800.0) / 800.0).clamp(0.0, 1.0);
                    c * lin(g[k] * (1.0 - r) + viz * r)
                })
                .collect()
        })
        .collect()
}

/// Diferença de articulação entre a voz real e a regenerada, em dB por quadro de 256 amostras.
/// Compara o desenho do espectro (o que distingue uma sílaba de outra), sem olhar volume nem timbre.
fn desacordo(pa: &[Vec<f32>], pb: &[Vec<f32>], res: f32) -> Vec<f32> {
    let erb = |f: f32| 21.4 * (1.0 + 0.00437 * f).log10();
    let (e0, e1) = (erb(180.0), erb(6500.0));
    const B: usize = 18;
    let lim: Vec<usize> = (0..=B).map(|i| ((10f32.powf((e0 + (e1 - e0) * i as f32 / B as f32) / 21.4) - 1.0) / 0.00437 / res).round() as usize).collect();
    let faixas = |p: &[Vec<f32>]| -> Vec<[f32; B]> {
        let v: Vec<[f32; B]> = p.par_iter().map(|l| std::array::from_fn(|b| l[lim[b]..lim[b + 1].max(lim[b] + 1)].iter().sum::<f32>() / (lim[b + 1] - lim[b]).max(1) as f32)).collect();
        let t = v.len();
        (0..t).into_par_iter().map(|i| { let (a, z) = (i.saturating_sub(3), (i + 4).min(t)); std::array::from_fn(|b| v[a..z].iter().map(|q| q[b]).sum::<f32>() / (z - a) as f32) }).collect()
    };
    let (fa, fb) = (faixas(pa), faixas(pb));
    let niv = |f: &[[f32; B]]| -> Vec<f32> { f.iter().map(|q| 10.0 * (q.iter().sum::<f32>() + 1e-12).log10()).collect() };
    let (na, nb) = (niv(&fa), niv(&fb));
    let (ta, tb) = (percentil(&na, 95.0), percentil(&nb, 95.0));
    let (pisoa, pisob) = (10f32.powf((ta - 48.0) / 10.0) / B as f32, 10f32.powf((tb - 48.0) / 10.0) / B as f32);
    let (mut d, mut w) = (vec![0f32; fa.len()], vec![0f32; fa.len()]);
    for i in 0..fa.len() {
        if na[i] < ta - 24.0 && nb[i] < tb - 24.0 {
            continue;
        }
        let l: [f32; B] = std::array::from_fn(|b| 10.0 * ((fa[i][b] + pisoa) / (fb[i][b] + pisob)).log10());
        let m = l.iter().sum::<f32>() / B as f32;
        d[i] = (l.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / B as f32).sqrt();
        w[i] = 1.0;
    }
    // média em ±110 ms, o tamanho de uma sílaba
    let r = 21;
    let ac = |v: &[f32]| { let mut c = vec![0f32; v.len() + 1]; for i in 0..v.len() { c[i + 1] = c[i] + v[i]; } c };
    let (cd, cw) = (ac(&d), ac(&w));
    (0..d.len()).map(|i| { let (a, b) = (i.saturating_sub(r), (i + r + 1).min(d.len())); let q = cw[b] - cw[a]; if q > 6.0 { (cd[b] - cd[a]) / q } else { 0.0 } }).collect()
}

/// `nat`: voz limpa; `ger`: voz regenerada; `x`: gravação original. Todas em 48 kHz e alinhadas no começo.
pub fn funde(nat: &[f32], ger: &[f32], x: &[f32]) -> Fusao {
    let n = nat.len();
    // o alinhamento é medido no trecho mais forte
    let e = envelope_db(nat, 48000);
    let forte = (0..e.len()).max_by(|a, b| e[*a].total_cmp(&e[*b])).unwrap_or(0) * 48000;
    let (i, j) = (forte.saturating_sub(96000), (forte + 192000).min(n));
    let d = if j > i { atraso(&nat[i..j], &ger[i..j], 1440) } else { 0 };
    let ger: Vec<f32> = (0..n as isize).map(|k| ger.get((k + d) as usize).copied().unwrap_or(0.0)).collect();

    let st = Stft::nova(1024, 256, hann(1024));
    let res = SR / 1024.0;
    let (a, b) = (st.analisa(nat, true), st.analisa(&ger, true));
    let (pa, mut pb) = (pot(&a), pot(&b));
    let h = timbre(&suaviza(&pa, 100.0, res), &suaviza(&pb, 100.0, res), res, 12.0);
    let g2: Vec<f32> = h.iter().map(|v| 10f32.powf(v / 10.0)).collect();
    pb.par_iter_mut().for_each(|l| l.iter_mut().zip(&g2).for_each(|(v, g)| *v *= g));

    let dif = desacordo(&pa, &pb, res);
    let voz = st.sintetiza(&esculpe(&a, &pa, &pb, res, -18.0, 3.0), true, n);
    let funda = st.sintetiza(&esculpe(&a, &pa, &pb, res, -34.0, 6.0), true, n);
    drop((a, b, pa, pb));

    // estúdio: graves e médios regenerados, agudos reais esculpidos
    let st = Stft::nova(2048, 512, hann(2048));
    let res = SR / 2048.0;
    let (e, g, r) = (st.analisa(&funda, true), st.analisa(&ger, true), st.analisa(nat, true));
    let h = timbre(&pot(&r), &pot(&g), res, 9.0);
    let gl: Vec<f32> = h.iter().map(|v| lin(*v)).collect();
    let s: Q = e
        .par_iter()
        .zip(&g)
        .map(|(e, g)| {
            (0..e.len())
                .map(|k| {
                    let r = ((k as f32 * res - 6500.0) / 500.0).clamp(0.0, 1.0);
                    g[k] * gl[k] * (1.0 - r) + e[k] * r
                })
                .collect()
        })
        .collect();
    let estudio = st.sintetiza(&s, true, n);
    drop((e, g, r, s));

    let diag = diagnostica(nat, &ger, x, &estudio);
    Fusao { voz, estudio, diag, dif }
}

/// Onde a regenerada diz outra coisa, usa a voz real.
pub fn confere(voz: &[f32], est: &[f32], dif: &[f32], lim: f32) -> (Vec<f32>, f32) {
    let alvo: Vec<f32> = dif.iter().map(|d| ((d - lim) / 1.5).clamp(0.0, 1.0)).collect();
    // sobe e desce em ~50 ms, para a troca não dar estalo
    let t = alvo.len();
    let m: Vec<f32> = (0..t).map(|i| { let (a, b) = (i.saturating_sub(5), (i + 6).min(t)); alvo[a..b].iter().sum::<f32>() / (b - a) as f32 }).collect();
    let o = (0..est.len()).map(|i| { let q = i as f32 / 256.0; let k = (q as usize).min(t - 1); let w = m[k] + (m[(k + 1).min(t - 1)] - m[k]) * q.fract(); est[i] * (1.0 - w) + voz[i] * w }).collect();
    (o, m.iter().sum::<f32>() / t.max(1) as f32)
}

fn diagnostica(nat: &[f32], ger: &[f32], x: &[f32], est: &[f32]) -> Diagnostico {
    let p = 480;
    let (en, eg, ex, es) = (envelope_db(nat, p), envelope_db(ger, p), envelope_db(x, p), envelope_db(est, p));
    let fundo: Vec<f32> = x.iter().zip(nat).map(|(a, b)| a - b).collect();
    let ef = envelope_db(&fundo, p);
    let (tn, tg) = (percentil(&en, 92.0), percentil(&eg, 92.0));
    // logo depois da fala (até 250 ms), quando a regenerada já calou: o que sobra na limpa é sala
    let mut cauda = vec![];
    let mut desde = 999;
    for i in 0..eg.len() {
        if eg[i] > tg - 18.0 {
            desde = 0;
        } else {
            desde += 1;
            if (3..25).contains(&desde) && eg[i] < tg - 32.0 {
                cauda.push(en[i] - tn);
            }
        }
    }
    let pausas: Vec<usize> = (0..eg.len()).filter(|i| eg[*i] < tg - 35.0).collect();
    let nivel = |v: &[f32]| if pausas.len() > 20 { percentil(&pausas.iter().map(|i| v[*i]).collect::<Vec<_>>(), 50.0) } else { percentil(v, 8.0) };
    // até onde a voz original tem conteúdo
    let st = Stft::nova(2048, 2048, hann(2048));
    let q = st.analisa(nat, true);
    let mut m = vec![0f64; 1025];
    for (i, l) in q.iter().enumerate() {
        if en.get(i * 2048 / p).map(|v| *v > tn - 14.0).unwrap_or(false) {
            for (a, c) in m.iter_mut().zip(l) {
                *a += c.norm_sqr() as f64;
            }
        }
    }
    let topo = m[10..200].iter().cloned().fold(1e-12, f64::max);
    let alcance = (0..1025).rev().find(|k| m[*k] > topo * 1e-6).unwrap_or(0) as f32 * SR / 2048.0;
    let ruido_db = tn - percentil(&ef, 50.0);
    let eco_db = if cauda.len() > 8 { percentil(&cauda, 60.0) } else { -60.0 };
    Diagnostico {
        ruido_db,
        eco_db,
        reducao_db: (nivel(&ex) - nivel(&es)).clamp(0.0, 90.0),
        alcance,
        // sala audível ou barulho perto da voz pedem a regenerada; gravação já boa fica com a voz real.
        // limites tirados da bancada: acima de 26 dB a voz real só perde para a regenerada em naturalidade quando há sala
        regenerado: if eco_db > -34.0 || ruido_db < 26.0 { 1.0 } else { 0.0 },
        ..Default::default()
    }
}
