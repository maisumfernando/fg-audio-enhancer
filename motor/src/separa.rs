//! Redes de limpeza e restauração da voz. Cada uma recebe e devolve 48 kHz mono, em trechos curtos,
//! para o consumo de memória ser o mesmo num áudio de um minuto ou de três horas.
use crate::dsp::*;
use crate::rede::{Ent, Rede};
use anyhow::Result;
use realfft::RealFftPlanner;

/// MossFormer2 SE 48K (Alibaba, Apache 2.0): máscara espectral a partir de mel no padrão Kaldi.
pub struct Moss {
    rede: Rede,
    st: Stft,
    jan: Vec<f32>,
    mel: Vec<Vec<(usize, f32)>>,
}
const W: usize = 1920;
const H: usize = 384;
const NM: usize = 60;

fn mel_kaldi(n: usize, nfft: usize, sr: f32) -> Vec<Vec<(usize, f32)>> {
    let m = |f: f32| 1127.0 * (1.0 + f / 700.0).ln();
    let (lo, hi) = (m(20.0), m(sr / 2.0));
    let d = (hi - lo) / (n + 1) as f32;
    (0..n)
        .map(|b| {
            let (l, c, r) = (lo + b as f32 * d, lo + (b + 1) as f32 * d, lo + (b + 2) as f32 * d);
            (0..nfft / 2)
                .filter_map(|k| {
                    let x = m(sr / nfft as f32 * k as f32);
                    let w = ((x - l) / (c - l)).min((r - x) / (r - c));
                    (w > 0.0).then_some((k, w))
                })
                .collect()
        })
        .collect()
}

impl Moss {
    pub fn nova(rede: Rede) -> Self {
        let jan = (0..W).map(|i| 0.54 - 0.46 * (2.0 * std::f64::consts::PI * i as f64 / (W - 1) as f64).cos() as f32).collect();
        Self { rede, st: Stft::nova(W, H, hamming_periodica(W)), jan, mel: mel_kaldi(NM, 2048, 48000.0) }
    }
    fn tracos(&self, x: &[f32]) -> (Vec<f32>, usize) {
        use rayon::prelude::*;
        let t = 1 + (x.len() - W) / H;
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(2048);
        let mels: Vec<[f32; NM]> = (0..t)
            .into_par_iter()
            .map_init(
                || (fft.make_input_vec(), fft.make_output_vec(), fft.make_scratch_vec()),
                |(b, o, sc), q| {
                    let f = &x[q * H..q * H + W];
                    let m = f.iter().sum::<f32>() / W as f32;
                    b.fill(0.0);
                    let mut ant = f[0] - m;
                    for i in 0..W {
                        let v = f[i] - m;
                        b[i] = (v - 0.97 * ant) * 32768.0 * self.jan[i];
                        ant = v;
                    }
                    fft.process_with_scratch(b, o, sc).unwrap();
                    let mut r = [0f32; NM];
                    for (k, c) in self.mel.iter().enumerate() {
                        r[k] = c.iter().map(|(i, w)| o[*i].norm_sqr() * w).sum::<f32>().max(f32::EPSILON).ln();
                    }
                    r
                },
            )
            .collect();
        let delta = |v: &[[f32; NM]]| -> Vec<[f32; NM]> {
            let n = v.len() as isize;
            (0..n)
                .map(|i| {
                    let g = |k: isize| &v[(i + k).clamp(0, n - 1) as usize];
                    let mut r = [0f32; NM];
                    for (b, o) in r.iter_mut().enumerate() {
                        *o = ((g(1)[b] - g(-1)[b]) + 2.0 * (g(2)[b] - g(-2)[b])) / 10.0;
                    }
                    r
                })
                .collect()
        };
        let d1 = delta(&mels);
        let d2 = delta(&d1);
        let mut v = Vec::with_capacity(t * 180);
        for i in 0..t {
            v.extend_from_slice(&mels[i]);
            v.extend_from_slice(&d1[i]);
            v.extend_from_slice(&d2[i]);
        }
        (v, t)
    }
    /// Um trecho (o ideal é de 4 a 12 s).
    pub fn trecho(&self, x: &[f32]) -> Result<Vec<f32>> {
        if x.len() < W {
            return Ok(vec![0.0; x.len()]);
        }
        let (f, t) = self.tracos(x);
        let m = self.rede.roda(vec![(&self.rede.entradas[0], Ent::F(vec![1, t as i64, 180], f))])?.remove(0);
        let mut s = self.st.analisa(x, false);
        let k = m.forma[2];
        for (q, l) in s.iter_mut().enumerate() {
            for (b, v) in l.iter_mut().enumerate() {
                *v *= m.f[q * k + b];
            }
        }
        Ok(self.st.sintetiza(&s, false, x.len()))
    }
}

/// "restore" (audiojs, OpenRAIL com uso comercial): completa graves, agudos e tira sala, mantendo a fase da entrada.
pub struct Restaura {
    rede: Rede,
    st: Stft,
}
impl Restaura {
    pub fn nova(rede: Rede) -> Self {
        Self { rede, st: Stft::nova(2048, 512, hann(2048)) }
    }
    /// `ganho` leva o arquivo ao nível em que a rede foi treinada (−20 dBFS RMS).
    pub fn trecho(&self, x: &[f32], ganho: f32) -> Result<Vec<f32>> {
        let y: Vec<f32> = x.iter().map(|v| v * ganho).collect();
        let s = self.st.analisa(&y, true);
        let (t, b) = (s.len(), 1025);
        let mut e = vec![0f32; 2 * b * t];
        for (q, l) in s.iter().enumerate() {
            for (k, v) in l.iter().enumerate() {
                e[k * t + q] = v.re;
                e[(b + k) * t + q] = v.im;
            }
        }
        let o = self.rede.roda(vec![(&self.rede.entradas[0], Ent::F(vec![1, 2, b as i64, t as i64], e))])?.remove(0).f;
        let q: Vec<Vec<C32>> = (0..t).map(|q| (0..b).map(|k| C32::new(o[k * t + q], o[(b + k) * t + q])).collect()).collect();
        let mut r = self.st.sintetiza(&q, true, x.len());
        r.iter_mut().for_each(|v| *v /= ganho);
        Ok(r)
    }
}

/// Aplica `f` em trechos com sobreposição e emenda por rampa de cosseno.
pub fn por_trechos(x: &[f32], tam: usize, sobra: usize, mut f: impl FnMut(&[f32]) -> Result<Vec<f32>>, mut prog: impl FnMut(f32) -> Result<()>) -> Result<Vec<f32>> {
    let n = x.len();
    let mut y = vec![0f32; n];
    let mut a = 0;
    loop {
        let b = (a + tam).min(n);
        // o último trecho nunca fica curto demais para o modelo
        let ini = if b == n { n.saturating_sub(tam) } else { a };
        let s = f(&x[ini..b])?;
        for i in ini.max(a)..b {
            let v = s[i - ini];
            let k = i - a;
            if a > 0 && k < sobra {
                let w = 0.5 - 0.5 * (std::f32::consts::PI * (k as f32 + 0.5) / sobra as f32).cos();
                y[i] = y[i] * (1.0 - w) + v * w;
            } else {
                y[i] = v;
            }
        }
        prog(b as f32 / n.max(1) as f32)?;
        if b == n {
            break;
        }
        a = b - sobra;
    }
    Ok(y)
}
