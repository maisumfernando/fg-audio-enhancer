//! Blocos de processamento de sinal: STFT, reamostragem, filtros, nível.
use rayon::prelude::*;
use realfft::{num_complex::Complex32, ComplexToReal, RealFftPlanner, RealToComplex};
use std::f32::consts::PI;
use std::sync::Arc;

pub type C32 = Complex32;

pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}
pub fn lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}
pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len().max(1) as f64).sqrt() as f32
}

pub fn hann(n: usize) -> Vec<f32> {
    (0..n).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / n as f32).cos()).collect()
}
pub fn hamming_periodica(n: usize) -> Vec<f32> {
    (0..n).map(|i| 0.54 - 0.46 * (2.0 * PI * i as f32 / n as f32).cos()).collect()
}

/// STFT com quadros em ordem [quadro][frequência].
pub struct Stft {
    pub n: usize,
    pub hop: usize,
    pub jan: Vec<f32>,
    ida: Arc<dyn RealToComplex<f32>>,
    volta: Arc<dyn ComplexToReal<f32>>,
}

impl Stft {
    pub fn nova(n: usize, hop: usize, jan: Vec<f32>) -> Self {
        assert_eq!(jan.len(), n);
        let mut p = RealFftPlanner::<f32>::new();
        Self { n, hop, jan, ida: p.plan_fft_forward(n), volta: p.plan_fft_inverse(n) }
    }
    pub fn bins(&self) -> usize {
        self.n / 2 + 1
    }

    /// `centro`: preenche n/2 por reflexão dos dois lados, como o torch.stft.
    pub fn analisa(&self, x: &[f32], centro: bool) -> Vec<Vec<C32>> {
        let l = x.len() as isize;
        let (t, off) = if centro {
            (1 + x.len() / self.hop, (self.n / 2) as isize)
        } else if x.len() < self.n {
            (0, 0)
        } else {
            (1 + (x.len() - self.n) / self.hop, 0)
        };
        (0..t)
            .into_par_iter()
            .map_init(
                || (self.ida.make_input_vec(), self.ida.make_scratch_vec()),
                |(buf, scratch), k| {
                    let at = (k * self.hop) as isize - off;
                    for i in 0..self.n {
                        let mut p = at + i as isize;
                        if p < 0 || p >= l {
                            p = reflete(p, l);
                        }
                        buf[i] = x[p as usize] * self.jan[i];
                    }
                    let mut out = self.ida.make_output_vec();
                    self.ida.process_with_scratch(buf, &mut out, scratch).unwrap();
                    out
                },
            )
            .collect()
    }

    pub fn sintetiza(&self, q: &[Vec<C32>], centro: bool, len: usize) -> Vec<f32> {
        let esc = 1.0 / self.n as f32;
        let partes: Vec<Vec<f32>> = q
            .par_iter()
            .map_init(
                || (self.volta.make_input_vec(), self.volta.make_scratch_vec()),
                |(buf, scratch), f| {
                    buf.copy_from_slice(f);
                    buf[0].im = 0.0;
                    buf[self.n / 2].im = 0.0;
                    let mut out = self.volta.make_output_vec();
                    self.volta.process_with_scratch(buf, &mut out, scratch).unwrap();
                    for (o, w) in out.iter_mut().zip(&self.jan) {
                        *o *= w * esc;
                    }
                    out
                },
            )
            .collect();
        let tot = if q.is_empty() { 0 } else { (q.len() - 1) * self.hop + self.n };
        let (mut y, mut e) = (vec![0f32; tot], vec![0f32; tot]);
        for (k, p) in partes.iter().enumerate() {
            let at = k * self.hop;
            for i in 0..self.n {
                y[at + i] += p[i];
                e[at + i] += self.jan[i] * self.jan[i];
            }
        }
        let off = if centro { self.n / 2 } else { 0 };
        (0..len)
            .map(|i| match (y.get(i + off), e.get(i + off)) {
                (Some(v), Some(w)) if *w > 1e-8 => v / w,
                _ => 0.0,
            })
            .collect()
    }
}

fn reflete(mut i: isize, n: isize) -> isize {
    if n <= 1 {
        return 0;
    }
    let p = 2 * (n - 1);
    i = ((i % p) + p) % p;
    if i < n { i } else { p - i }
}

fn mdc(a: usize, b: usize) -> usize {
    if b == 0 { a } else { mdc(b, a % b) }
}
fn bessel_i0(x: f64) -> f64 {
    let (mut s, mut t, mut k) = (1.0, 1.0, 1.0);
    while t > 1e-12 * s {
        t *= (x / (2.0 * k)) * (x / (2.0 * k));
        s += t;
        k += 1.0;
    }
    s
}

/// Reamostragem polifásica com janela de Kaiser (≈ 96 dB de rejeição).
pub fn reamostra(x: &[f32], de: u32, para: u32) -> Vec<f32> {
    if de == para || x.is_empty() {
        return x.to_vec();
    }
    let g = mdc(de as usize, para as usize);
    let (up, dn) = (para as usize / g, de as usize / g);
    let corte = 0.5 / up.max(dn) as f64 * 0.965;
    let meia = 40 * up.max(dn);
    let beta = 9.6;
    let i0b = bessel_i0(beta);
    let h: Vec<f32> = (0..=2 * meia)
        .map(|i| {
            let t = i as f64 - meia as f64;
            let s = if t == 0.0 { 2.0 * corte } else { (2.0 * std::f64::consts::PI * corte * t).sin() / (std::f64::consts::PI * t) };
            let r = t / meia as f64;
            (s * bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0b * up as f64) as f32
        })
        .collect();
    // coeficientes de cada fase já em ordem de leitura
    let fases: Vec<Vec<f32>> = (0..up).map(|f| h[f..].iter().step_by(up).copied().collect()).collect();
    let n = (x.len() * up).div_ceil(dn);
    let mut y = vec![0f32; n];
    y.par_chunks_mut(4096).enumerate().for_each(|(c, saida)| {
        for (j, o) in saida.iter_mut().enumerate() {
            let pos = (c * 4096 + j) * dn + meia;
            let (f, base) = (pos % up, (pos / up) as isize);
            let k = &fases[f];
            let ini = (base - x.len() as isize + 1).max(0) as usize;
            let fim = ((base + 1).max(0) as usize).min(k.len());
            let mut s = 0f32;
            if ini < fim {
                let a = &x[(base + 1 - fim as isize) as usize..=(base - ini as isize) as usize];
                s = k[ini..fim].iter().zip(a.iter().rev()).map(|(p, q)| p * q).sum();
            }
            *o = s;
        }
    });
    y
}

/// Biquad (RBJ), forma direta II transposta.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Biquad {
    fn de(b: [f64; 3], a: [f64; 3]) -> Self {
        Self { b: [b[0] / a[0], b[1] / a[0], b[2] / a[0]], a: [a[1] / a[0], a[2] / a[0]], z: [0.0; 2] }
    }
    fn w(f: f32, sr: f32, q: f32) -> (f64, f64) {
        let w = 2.0 * std::f64::consts::PI * (f as f64 / sr as f64).min(0.499);
        (w.cos(), w.sin() / (2.0 * q as f64))
    }
    pub fn passa_alta(f: f32, q: f32, sr: f32) -> Self {
        let (c, al) = Self::w(f, sr, q);
        Self::de([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    pub fn passa_baixa(f: f32, q: f32, sr: f32) -> Self {
        let (c, al) = Self::w(f, sr, q);
        Self::de([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    pub fn passa_faixa(f: f32, q: f32, sr: f32) -> Self {
        let (c, al) = Self::w(f, sr, q);
        Self::de([al, 0.0, -al], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    pub fn rejeita(f: f32, q: f32, sr: f32) -> Self {
        let (c, al) = Self::w(f, sr, q);
        Self::de([1.0, -2.0 * c, 1.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }
    pub fn sino(f: f32, q: f32, g: f32, sr: f32) -> Self {
        let (c, al) = Self::w(f, sr, q);
        let a = 10f64.powf(g as f64 / 40.0);
        Self::de([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a])
    }
    pub fn prateleira(f: f32, g: f32, alta: bool, sr: f32) -> Self {
        let (c, al) = Self::w(f, sr, 0.707);
        let a = 10f64.powf(g as f64 / 40.0);
        let (r, s) = (2.0 * a.sqrt() * al, if alta { 1.0 } else { -1.0 });
        Self::de(
            [a * ((a + 1.0) + s * (a - 1.0) * c + r), -2.0 * s * a * ((a - 1.0) + s * (a + 1.0) * c), a * ((a + 1.0) + s * (a - 1.0) * c - r)],
            [(a + 1.0) - s * (a - 1.0) * c + r, 2.0 * s * ((a - 1.0) - s * (a + 1.0) * c), (a + 1.0) - s * (a - 1.0) * c - r],
        )
    }
    #[inline]
    pub fn passo(&mut self, x: f32) -> f32 {
        let x = x as f64;
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y as f32
    }
    /// Continua de onde outro filtro parou (troca de ajuste sem estalo).
    pub fn herda(&mut self, o: &Self) {
        self.z = o.z;
    }
    pub fn aplica(&mut self, x: &mut [f32]) {
        for v in x {
            *v = self.passo(*v);
        }
    }
}

/// Energia em dB por janelas de `passo` amostras.
pub fn envelope_db(x: &[f32], passo: usize) -> Vec<f32> {
    x.par_chunks(passo).map(|c| db(rms(c))).collect()
}

pub fn percentil(v: &[f32], p: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((s.len() - 1) as f32 * p / 100.0).round() as usize]
}

/// Encontra o atraso (em amostras) de `y` em relação a `x`, até `max`.
pub fn atraso(x: &[f32], y: &[f32], max: usize) -> isize {
    let n = (x.len().min(y.len())).min(1 << 19).next_power_of_two() * 2;
    let mut p = RealFftPlanner::<f32>::new();
    let (f, i) = (p.plan_fft_forward(n), p.plan_fft_inverse(n));
    let t = |v: &[f32]| {
        let mut b = f.make_input_vec();
        let k = v.len().min(n / 2);
        b[..k].copy_from_slice(&v[..k]);
        let mut o = f.make_output_vec();
        f.process(&mut b, &mut o).unwrap();
        o
    };
    let (a, b) = (t(x), t(y));
    let mut c: Vec<C32> = a.iter().zip(&b).map(|(a, b)| b * a.conj()).collect();
    c[0].im = 0.0;
    c[n / 2].im = 0.0;
    let mut o = i.make_output_vec();
    i.process(&mut c, &mut o).unwrap();
    let (mut best, mut at) = (f32::MIN, 0isize);
    for k in -(max as isize)..=(max as isize) {
        let v = o[((k + n as isize) % n as isize) as usize];
        if v > best {
            best = v;
            at = k;
        }
    }
    at
}

#[cfg(test)]
mod testes {
    use super::*;
    fn tom(f: f32, sr: u32, n: usize) -> Vec<f32> {
        (0..n).map(|i| ((2.0 * std::f64::consts::PI * f as f64 * i as f64 / sr as f64).sin() * 0.5) as f32).collect()
    }
    fn snr(a: &[f32], b: &[f32]) -> f32 {
        let e: f64 = a.iter().zip(b).map(|(x, y)| ((x - y) as f64).powi(2)).sum();
        let s: f64 = a.iter().map(|x| (*x as f64).powi(2)).sum();
        (10.0 * (s / e.max(1e-20)).log10()) as f32
    }
    #[test]
    fn stft_reconstroi() {
        let x = tom(440.0, 48000, 50000);
        for (n, h) in [(2048, 512), (1920, 384), (960, 480)] {
            let s = Stft::nova(n, h, hann(n));
            let y = s.sintetiza(&s.analisa(&x, true), true, x.len());
            assert!(snr(&x[..49000], &y[..49000]) > 90.0, "{n}/{h}");
        }
    }
    #[test]
    fn reamostragem_preserva_tom() {
        for (a, b) in [(48000, 16000), (48000, 44100), (44100, 48000), (16000, 48000)] {
            let y = reamostra(&tom(1000.0, a, a as usize), a, b);
            let r = tom(1000.0, b, b as usize);
            assert!((y.len() as i64 - b as i64).abs() <= 1);
            let m = b as usize / 10;
            assert!(snr(&r[m..b as usize - m], &y[m..b as usize - m]) > 70.0, "{a}->{b}: {}", snr(&r[m..b as usize - m], &y[m..b as usize - m]));
        }
        // nada acima de 8 kHz pode dobrar para dentro da faixa
        let y = reamostra(&tom(11000.0, 48000, 48000), 48000, 16000);
        assert!(db(rms(&y[2000..14000])) < -85.0);
    }
    #[test]
    fn acha_atraso() {
        let x: Vec<f32> = (0..40000).map(|i| ((i * 7919) % 1000) as f32 / 1000.0 - 0.5).collect();
        let mut y = vec![0.0; 300];
        y.extend_from_slice(&x);
        assert_eq!(atraso(&x, &y, 2000), 300);
    }
}
