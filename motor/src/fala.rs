//! Transcrição com o tempo de cada palavra (Parakeet TDT, 25 idiomas europeus, incluindo português).
use crate::dsp::*;
use crate::rede::{Disp, Ent, Rede};
use anyhow::{Context, Result};
use realfft::{num_complex::Complex32, RealFftPlanner};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Palavra {
    pub ini: f64,
    pub fim: f64,
    pub txt: String,
    /// confiança de 0 a 1
    pub conf: f32,
}

/// Banco de filtros mel no padrão Slaney (o mesmo do NeMo/librosa).
fn mel_slaney(sr: f32, nfft: usize, n: usize, fmin: f32, fmax: f32) -> Vec<Vec<(usize, f32)>> {
    let hz = |m: f32| if m < 15.0 { m * 200.0 / 3.0 } else { 1000.0 * ((m - 15.0) * (6.4f32.ln() / 27.0)).exp() };
    let mel = |f: f32| if f < 1000.0 { f * 3.0 / 200.0 } else { 15.0 + (f / 1000.0).ln() / (6.4f32.ln() / 27.0) };
    let (a, b) = (mel(fmin), mel(fmax));
    let p: Vec<f32> = (0..n + 2).map(|i| hz(a + (b - a) * i as f32 / (n + 1) as f32)).collect();
    (0..n)
        .map(|m| {
            let (l, c, r) = (p[m], p[m + 1], p[m + 2]);
            (0..nfft / 2 + 1)
                .filter_map(|k| {
                    let f = k as f32 * sr / nfft as f32;
                    let w = ((f - l) / (c - l)).min((r - f) / (r - c)).max(0.0) * 2.0 / (r - l);
                    (w > 0.0).then_some((k, w))
                })
                .collect()
        })
        .collect()
}

pub struct Transcritor {
    enc: Rede,
    dec: Rede,
    jun: Rede,
    fichas: Vec<String>,
    mel: Vec<Vec<(usize, f32)>>,
    n_mel: usize,
}

impl Transcritor {
    pub fn abre(dir: &Path, disp: Disp, fios: usize) -> Result<Self> {
        let ach = |p: &str| -> Result<std::path::PathBuf> {
            std::fs::read_dir(dir).with_context(|| format!("modelo_ausente: {}", dir.display()))?.filter_map(|e| e.ok()).map(|e| e.path()).find(|e| { let n = e.file_name().unwrap_or_default().to_string_lossy().to_string(); n.starts_with(p) && n.ends_with(".onnx") }).with_context(|| format!("modelo_ausente: {p}"))
        };
        let tx = std::fs::read_to_string(dir.join("tokens.txt")).context("modelo_ausente: tokens.txt")?;
        let mut fichas = vec![];
        for l in tx.split('\n') {
            // o número no fim da linha manda; há fichas que são o próprio espaço
            let Some((f, n)) = l.trim_end_matches('\r').rsplit_once(|c: char| c == ' ' || c == '\t') else { continue };
            let Ok(n) = n.parse::<usize>() else { continue };
            if fichas.len() <= n {
                fichas.resize(n + 1, String::new());
            }
            fichas[n] = f.to_string();
        }
        Ok(Self { enc: Rede::abre(&ach("encoder")?, disp, fios)?, dec: Rede::abre(&ach("decoder")?, Disp::Cpu, 1)?, jun: Rede::abre(&ach("joiner")?, Disp::Cpu, 1)?, fichas, mel: mel_slaney(16000.0, 512, 128, 0.0, 8000.0), n_mel: 128 })
    }

    fn tracos(&self, x: &[f32]) -> (Vec<f32>, usize) {
        let mut y = x.to_vec();
        for i in (1..y.len()).rev() {
            y[i] -= 0.97 * x[i - 1];
        }
        let t = x.len() / 160;
        let jan: Vec<f32> = (0..400).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / 399.0).cos()).collect();
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(512);
        let (mut b, mut o) = (fft.make_input_vec(), vec![Complex32::default(); 257]);
        let mut m = vec![0f32; self.n_mel * t];
        for q in 0..t {
            b.fill(0.0);
            let at = (q * 160) as isize - 200;
            for i in 0..400 {
                let p = at + i as isize;
                if p >= 0 && (p as usize) < y.len() {
                    b[56 + i] = y[p as usize] * jan[i];
                }
            }
            fft.process(&mut b, &mut o).unwrap();
            for (k, f) in self.mel.iter().enumerate() {
                let e: f32 = f.iter().map(|(i, w)| o[*i].norm_sqr() * w).sum();
                m[k * t + q] = (e + 5.960_464_5e-8).ln();
            }
        }
        for k in 0..self.n_mel {
            let l = &mut m[k * t..(k + 1) * t];
            let me = l.iter().sum::<f32>() / t as f32;
            let dp = (l.iter().map(|v| (v - me).powi(2)).sum::<f32>() / (t.max(2) - 1) as f32).sqrt() + 1e-5;
            l.iter_mut().for_each(|v| *v = (*v - me) / dp);
        }
        (m, t)
    }

    /// Transcreve um trecho em 16 kHz (até ~40 s) que começa em `base` segundos.
    pub fn trecho(&self, x: &[f32], base: f64) -> Result<Vec<Palavra>> {
        if x.len() < 3200 {
            return Ok(vec![]);
        }
        let (m, t) = self.tracos(x);
        if std::env::var("FG_DEBUG").is_ok() { std::fs::write("/tmp/m.raw", unsafe { std::slice::from_raw_parts(m.as_ptr() as *const u8, m.len() * 4) }).unwrap(); std::fs::write("/tmp/x.raw", unsafe { std::slice::from_raw_parts(x.as_ptr() as *const u8, x.len() * 4) }).unwrap(); }
        let r = self.enc.roda(vec![("audio_signal", Ent::F(vec![1, self.n_mel as i64, t as i64], m)), ("length", Ent::I(vec![1], vec![t as i64]))])?;
        let (d, tt) = (r[0].forma[1], r[0].forma[2]);
        let n = (r[1].i[0] as usize).min(tt);
        let vazio = self.fichas.len() - 1;
        let (mut h, mut c) = (vec![0f32; 2 * 640], vec![0f32; 2 * 640]);
        let (e1, e2) = (self.dec.entradas[2].clone(), self.dec.entradas[3].clone());
        let passo = |f: usize, h: &[f32], c: &[f32]| -> Result<(Vec<f32>, Vec<f32>, Vec<f32>)> {
            let mut o = self.dec.roda(vec![("targets", Ent::I32(vec![1, 1], vec![f as i32])), ("target_length", Ent::I32(vec![1], vec![1])), (&e1, Ent::F(vec![2, 1, 640], h.to_vec())), (&e2, Ent::F(vec![2, 1, 640], c.to_vec()))])?;
            let c = o.remove(3).f;
            let h = o.remove(2).f;
            Ok((o.remove(0).f, h, c))
        };
        let (mut g, nh, nc) = passo(vazio, &h, &c)?;
        (h, c) = (nh, nc);
        let mut fs: Vec<(usize, usize, usize, f32)> = vec![];
        let (mut q, mut rep) = (0, 0);
        while q < n {
            let e: Vec<f32> = (0..d).map(|k| r[0].f[k * tt + q]).collect();
            let o = self.jun.roda(vec![("encoder_outputs", Ent::F(vec![1, d as i64, 1], e)), ("decoder_outputs", Ent::F(vec![1, 640, 1], g.clone()))])?;
            let l = &o[0].f;
            let mx = |v: &[f32]| v.iter().enumerate().fold((0, f32::MIN), |a, (i, x)| if *x > a.1 { (i, *x) } else { a });
            let (f, lf) = mx(&l[..=vazio]);
            let (mut du, _) = mx(&l[vazio + 1..]);
            if f != vazio {
                let z: f32 = l[..=vazio].iter().map(|v| (v - lf).exp()).sum();
                fs.push((f, q, du, 1.0 / z));
                (g, h, c) = passo(f, &h, &c)?;
                rep += 1;
            }
            if du == 0 && (f == vazio || rep >= 10) {
                du = 1;
            }
            if du > 0 {
                rep = 0;
            }
            q += du;
        }
        let mut v: Vec<Palavra> = vec![];
        if std::env::var("FG_DEBUG").is_ok() { eprintln!("{:?}", fs.iter().map(|x| (x.0, x.1, x.2)).collect::<Vec<_>>()); }
        for (f, q, du, p) in fs {
            let s = &self.fichas[f];
            if s.starts_with('<') && s.ends_with('>') && s.len() > 2 {
                continue;
            }
            let (a, b) = (base + q as f64 * 0.08, base + (q + du.max(1)) as f64 * 0.08);
            let nova = s.starts_with('▁') || v.is_empty();
            let s = s.trim_start_matches('▁');
            if nova {
                v.push(Palavra { ini: a, fim: b, txt: s.into(), conf: p });
            } else {
                let u = v.last_mut().unwrap();
                u.txt.push_str(s);
                if s.chars().any(|c| c.is_alphanumeric()) {
                    u.fim = b;
                    u.conf = u.conf.min(p);
                }
            }
        }
        v.retain(|p| !p.txt.is_empty());
        for i in 1..v.len() {
            if v[i - 1].fim > v[i].ini {
                v[i - 1].fim = v[i].ini.max(v[i - 1].ini + 0.02);
            }
        }
        Ok(v)
    }

    /// Transcreve o arquivo inteiro, quebrando nas pausas.
    pub fn tudo(&self, voz48: &[f32], cancela: &AtomicBool, mut prog: impl FnMut(f32)) -> Result<Vec<Palavra>> {
        let pedacos = divide(voz48, 26.0);
        let mut v = vec![];
        let tot = voz48.len().max(1) as f32;
        for (a, b) in pedacos {
            if cancela.load(Ordering::Relaxed) {
                anyhow::bail!("cancelado");
            }
            let x = reamostra(&voz48[a..b], 48000, 16000);
            v.extend(self.trecho(&x, a as f64 / 48000.0)?);
            prog(b as f32 / tot);
        }
        ajusta_bordas(&mut v, voz48);
        Ok(v)
    }
}

/// Quebra em pedaços de até `max` segundos, sempre no ponto mais silencioso; ignora trechos longos sem voz.
pub fn divide(x: &[f32], max: f64) -> Vec<(usize, usize)> {
    let p = 2400; // 50 ms
    let e = envelope_db(x, p);
    if e.is_empty() {
        return vec![];
    }
    let lim = (percentil(&e, 97.0) - 38.0).max(-62.0);
    let m = (max * 20.0) as usize;
    let mut v = vec![];
    let mut i = 0;
    while i < e.len() {
        // pula silêncio, deixando 200 ms de folga
        let ini = (i..e.len()).find(|k| e[*k] > lim);
        let Some(ini) = ini else { break };
        let a = ini.saturating_sub(4).max(i);
        let mut b = (a + m).min(e.len());
        if b < e.len() {
            // o silêncio mais longo e mais fundo no último terço
            let mut melhor = (f32::MAX, b);
            for k in (a + m / 3)..b {
                let j = &e[k.saturating_sub(4)..(k + 5).min(e.len())];
                let s = j.iter().sum::<f32>() / j.len() as f32 - (k - a) as f32 / m as f32 * 6.0;
                if s < melhor.0 {
                    melhor = (s, k);
                }
            }
            b = melhor.1.max(a + 1);
        }
        let fim = (a..b).rev().find(|k| e[*k] > lim).map(|k| (k + 6).min(b)).unwrap_or(b);
        v.push((a * p, (fim * p).min(x.len())));
        i = b;
    }
    v
}

/// O modelo marca o tempo em passos de 80 ms; aqui as bordas vão para o vale de energia mais próximo.
pub fn ajusta_bordas(v: &mut [Palavra], x: &[f32]) {
    let p = 240; // 5 ms
    let e = envelope_db(x, p);
    if e.is_empty() || v.is_empty() {
        return;
    }
    let lim = (percentil(&e, 95.0) - 34.0).max(-60.0);
    let q = |t: f64| ((t * 200.0).round().max(0.0) as usize).min(e.len() - 1);
    let n = v.len();
    for i in 0..n {
        let ant = if i > 0 { v[i - 1].fim } else { 0.0 };
        let prox = if i + 1 < n { v[i + 1].ini } else { e.len() as f64 / 200.0 };
        let (a, b) = (q(v[i].ini), q(v[i].fim));
        // começo: recua enquanto houver som contínuo (até 160 ms) ou avança se começou no silêncio
        let mut k = a;
        if e[k] > lim {
            let ate = q((v[i].ini - 0.16).max(ant));
            while k > ate && e[k - 1] > lim {
                k -= 1;
            }
        } else {
            while k + 2 < b && e[k] <= lim {
                k += 1;
            }
        }
        v[i].ini = k as f64 / 200.0;
        let mut k = b.max(k + 2).min(e.len() - 1);
        if e[k] > lim {
            let ate = q((v[i].fim + 0.30).min(prox));
            while k < ate && e[k] > lim {
                k += 1;
            }
        } else {
            let ini = q(v[i].ini) + 4;
            while k > ini && e[k - 1] <= lim {
                k -= 1;
            }
        }
        v[i].fim = (k as f64 / 200.0).max(v[i].ini + 0.03);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Frase {
    pub ini: f64,
    pub fim: f64,
    pub txt: String,
}

/// Junta palavras em frases: fecha na pontuação final ou numa pausa longa.
pub fn frases(v: &[Palavra], max_s: f64, max_c: usize, pausa: f64) -> Vec<Frase> {
    let mut r: Vec<Frase> = vec![];
    let mut nova = true;
    for (i, p) in v.iter().enumerate() {
        let quebra = i > 0 && {
            let u = &v[i - 1];
            let f = r.last().unwrap();
            let fim_frase = u.txt.ends_with(['.', '!', '?', '…', '。', '！', '？']) && !(u.txt.len() <= 3 && u.txt.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false));
            p.ini - u.fim > pausa || (fim_frase && f.txt.chars().count() > 1) || p.fim - f.ini > max_s || f.txt.chars().count() + p.txt.chars().count() + 1 > max_c
        };
        if quebra {
            nova = true;
        }
        if nova {
            r.push(Frase { ini: p.ini, fim: p.fim, txt: p.txt.clone() });
            nova = false;
        } else {
            let f = r.last_mut().unwrap();
            f.txt.push(' ');
            f.txt.push_str(&p.txt);
            f.fim = p.fim;
        }
    }
    r
}

fn tempo(t: f64, s: char) -> String {
    let m = (t.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}{s}{:03}", m / 3600000, m / 60000 % 60, m / 1000 % 60, m % 1000)
}
fn duas_linhas(t: &str) -> String {
    let n = t.chars().count();
    if n <= 42 {
        return t.into();
    }
    let mut melhor = (usize::MAX, 0);
    for (i, _) in t.char_indices().filter(|c| c.1 == ' ') {
        let d = t[..i].chars().count().abs_diff(n / 2);
        if d < melhor.0 {
            melhor = (d, i);
        }
    }
    if melhor.0 == usize::MAX { t.into() } else { format!("{}\n{}", &t[..melhor.1], &t[melhor.1 + 1..]) }
}
pub fn srt(f: &[Frase]) -> String {
    f.iter().enumerate().map(|(i, x)| format!("{}\r\n{} --> {}\r\n{}\r\n\r\n", i + 1, tempo(x.ini, ','), tempo(x.fim, ','), duas_linhas(&x.txt).replace('\n', "\r\n"))).collect()
}
pub fn vtt(f: &[Frase]) -> String {
    let mut s = String::from("WEBVTT\n\n");
    for x in f {
        s += &format!("{} --> {}\n{}\n\n", tempo(x.ini, '.'), tempo(x.fim, '.'), duas_linhas(&x.txt));
    }
    s
}
/// Idioma provável pelo texto (palavras mais comuns e alfabeto).
pub fn adivinha_idioma(v: &[Palavra]) -> String {
    let t: Vec<String> = v.iter().take(1500).map(|p| p.txt.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect()).collect();
    let todo: String = t.concat();
    let conta = |f: &dyn Fn(char) -> bool| todo.chars().filter(|c| f(*c)).count() * 3 > todo.chars().count();
    for (l, f) in [("ja", (|c| ('\u{3040}'..='\u{30ff}').contains(&c)) as fn(char) -> bool), ("ko", |c| ('\u{ac00}'..='\u{d7af}').contains(&c)), ("zh", |c| ('\u{4e00}'..='\u{9fff}').contains(&c)), ("hi", |c| ('\u{0900}'..='\u{097f}').contains(&c)), ("ar", |c| ('\u{0600}'..='\u{06ff}').contains(&c)), ("ru", |c| ('\u{0400}'..='\u{04ff}').contains(&c)), ("el", |c| ('\u{0370}'..='\u{03ff}').contains(&c)), ("th", |c| ('\u{0e00}'..='\u{0e7f}').contains(&c))] {
        if conta(&f) {
            return l.into();
        }
    }
    let l: [(&str, &[&str]); 9] = [
        ("pt", &["não", "você", "uma", "com", "para", "os", "do", "da", "em", "isso", "é", "então", "ele", "mais", "um", "ao", "são", "muito"]),
        ("es", &["el", "los", "una", "con", "para", "es", "y", "pero", "muy", "del", "las", "esto", "está", "más", "por", "lo", "hay"]),
        ("en", &["the", "and", "is", "to", "of", "you", "that", "it", "this", "in", "for", "with", "are", "have"]),
        ("fr", &["le", "les", "des", "est", "et", "vous", "une", "dans", "que", "pour", "pas", "ce", "sur", "avec"]),
        ("de", &["der", "die", "das", "und", "ist", "nicht", "ein", "sie", "mit", "auf", "ich", "wir", "für", "auch"]),
        ("it", &["il", "che", "di", "non", "una", "per", "sono", "con", "questo", "gli", "della", "è", "anche", "più"]),
        ("nl", &["de", "het", "een", "en", "van", "niet", "dat", "ik", "je", "op", "met", "voor", "zijn"]),
        ("pl", &["i", "w", "nie", "na", "to", "się", "z", "że", "jest", "do", "jak", "ale"]),
        ("sv", &["och", "att", "det", "är", "en", "som", "på", "inte", "med", "för", "jag"]),
    ];
    l.iter().map(|(c, p)| (t.iter().filter(|w| p.contains(&w.as_str())).count(), *c)).max_by_key(|x| x.0).filter(|x| x.0 > 0).map(|x| x.1).unwrap_or("pt").into()
}

/// Texto corrido, com parágrafo nas pausas maiores.
pub fn texto(v: &[Palavra]) -> String {
    let mut s = String::new();
    for (i, p) in v.iter().enumerate() {
        if i > 0 {
            s += if p.ini - v[i - 1].fim > 1.6 && v[i - 1].txt.ends_with(['.', '!', '?']) { "\n\n" } else { " " };
        }
        s += &p.txt;
    }
    s
}
