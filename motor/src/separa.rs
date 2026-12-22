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

/// UniPASE (Universidade de Nanjing, Apache 2.0/MIT): ouve a fala no meio do barulho e da sala e a pronuncia de novo,
/// limpa, com o mesmo timbre. Trabalha em 16 kHz, em janelas de 8 s.
pub struct Regenera {
    enc: Rede,
    voc: Rede,
}
const JAN: usize = 128_000;
const RN: usize = 1280;
const RH: usize = 320;

impl Regenera {
    pub fn nova(enc: Rede, voc: Rede) -> Self {
        Self { enc, voc }
    }
    fn janela(&self, x: &[f32]) -> Result<Vec<f32>> {
        let mut p = x.to_vec();
        p.resize(JAN, 0.0);
        let r = self.enc.roda(vec![(&self.enc.entradas[0], Ent::F(vec![1, JAN as i64], p))])?.remove(0);
        let (t, d) = (r.forma[1], r.forma[2]);
        let mut f = vec![0f32; t * d];
        for q in 0..t {
            for k in 0..d {
                f[k * t + q] = r.f[q * d + k];
            }
        }
        let s = self.voc.roda(vec![(&self.voc.entradas[0], Ent::F(vec![1, d as i64, t as i64], f))])?.remove(0);
        let (b, t) = (RN / 2 + 1, s.forma[2]);
        let q: Vec<Vec<C32>> = (0..t).map(|q| (0..b).map(|k| C32::from_polar(s.f[k * t + q].clamp(-20.0, 5.0).exp(), s.f[(b + k) * t + q])).collect()).collect();
        let y = Stft::nova(RN, RH, hann(RN)).sintetiza(&q, false, (t - 1) * RH + RN);
        let corta = (RN - RH) / 2;
        let mut y = y[corta..].to_vec();
        y.resize(x.len(), 0.0);
        Ok(y)
    }
    /// Arquivo inteiro em 16 kHz. As janelas se sobrepõem 1 s e a emenda cai no ponto mais silencioso.
    pub fn tudo(&self, x: &[f32], mut prog: impl FnMut(f32) -> Result<()>) -> Result<Vec<f32>> {
        let n = x.len();
        let pico = x.iter().fold(0f32, |a, v| a.max(v.abs()));
        if n == 0 || pico < 1e-6 {
            return Ok(vec![0.0; n]);
        }
        let (sobra, borda, p) = (16000, 3200, 320);
        // a última janela recua para nunca ficar curta: o modelo se perde com pouco contexto
        let mut inicios = vec![0usize];
        while inicios.last().unwrap() + JAN < n {
            inicios.push((inicios.last().unwrap() + JAN - sobra).min(n - JAN));
        }
        let mut y: Vec<f32> = Vec::with_capacity(n);
        for &a in &inicios {
            let b = (a + JAN).min(n);
            let s = self.janela(&x[a..b])?;
            if a == 0 {
                y = s;
            } else {
                // emenda no ponto mais silencioso da sobra, longe das bordas de cada janela
                let (j0, j1) = (a + borda, y.len() - borda - p);
                let e = |k: usize| rms(&y[k..k + p]) + rms(&s[k - a..k - a + p]);
                let c = (j0..j1).step_by(p).min_by(|i, j| e(*i).total_cmp(&e(*j))).unwrap_or(j0);
                y.truncate(c + p);
                for k in 0..p {
                    let w = 0.5 - 0.5 * (std::f32::consts::PI * k as f32 / p as f32).cos();
                    y[c + k] = y[c + k] * (1.0 - w) + s[c + k - a] * w;
                }
                y.extend_from_slice(&s[c + p - a..]);
            }
            prog(b as f32 / n as f32)?;
        }
        y.resize(n, 0.0);
        Ok(y)
    }
}
