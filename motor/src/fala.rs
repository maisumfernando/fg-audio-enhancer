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
    /// Tamanho máximo de cada pedaço que o modelo ouve de uma vez, em segundos.
    pub pedaco: f64,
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
        Ok(Self { enc: Rede::abre(&ach("encoder")?, disp, fios)?, dec: Rede::abre(&ach("decoder")?, Disp::Cpu, 1)?, jun: Rede::abre(&ach("joiner")?, Disp::Cpu, 1)?, fichas, mel: mel_slaney(16000.0, 512, 128, 0.0, 8000.0), n_mel: 128, pedaco: PEDACO })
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
    ///
    /// `fontes` são versões do mesmo som. A primeira é a voz limpa, que diz onde há fala e marca os
    /// tempos. O modelo às vezes pula uma frase inteira quando o trecho é longo ou o som é difícil;
    /// por isso, onde há voz sem palavra, ele ouve de novo, só aquele pedaço e nas outras versões.
    /// `idioma`: vazio ou "auto" para descobrir. O modelo não aceita que se diga o idioma, e num trecho ruim
    /// escreve em outro; entre as versões, ganha a que está no idioma do resto do arquivo.
    pub fn tudo(&self, fontes: &[&[f32]], idioma: &str, cancela: &AtomicBool, mut prog: impl FnMut(f32)) -> Result<Vec<Palavra>> {
        let voz = fontes[0];
        let fala = Falado::novo(voz);
        let ouve = |a: usize, b: usize| -> Result<Vec<Vec<Palavra>>> {
            fontes
                .iter()
                .map(|f| {
                    if cancela.load(Ordering::Relaxed) {
                        anyhow::bail!("cancelado");
                    }
                    self.trecho(&reamostra(&f[a.min(f.len())..b.min(f.len())], 48000, 16000), a as f64 / 48000.0)
                })
                .collect()
        };
        let pedacos = divide(voz, self.pedaco);
        let tot = voz.len().max(1) as f32;
        let mut todos = vec![];
        for &(a, b) in &pedacos {
            todos.push(ouve(a, b)?);
            prog(b as f32 / tot * 0.85);
        }
        let s = |t: usize| t as f64 / 48000.0;
        let lingua = if idioma.is_empty() || idioma == "auto" {
            // o que cada pedaço tem de melhor, sem ainda saber o idioma
            let v: Vec<Palavra> = pedacos.iter().zip(&todos).filter_map(|(&(a, b), c)| c.iter().max_by(|x, y| fala.nota(x, s(a), s(b)).total_cmp(&fala.nota(y, s(a), s(b))))).flatten().cloned().collect();
            adivinha_idioma(&v)
        } else {
            idioma.get(..2).unwrap_or("pt").to_string()
        };
        let nota = |v: &[Palavra], a: f64, b: f64| fala.nota(v, a, b) * parecenca(v, &lingua);
        let escolhe = |c: Vec<Vec<Palavra>>, a: f64, b: f64| c.into_iter().map(|v| (nota(&v, a, b), v)).fold((0.0f32, vec![]), |m, x| if x.0 > m.0 { x } else { m });
        let mut v: Vec<Palavra> = vec![];
        for (&(a, b), c) in pedacos.iter().zip(todos) {
            let (ta, tb) = (s(a), s(b));
            let mut r = escolhe(c, ta, tb).1;
            // pedaço inteiro no idioma errado: ouve de novo em partes menores
            if parecenca(&r, &lingua) < 0.7 && tb - ta > 9.0 {
                let mut o = vec![];
                for (i, j) in divide(&voz[a..b], 9.0) {
                    o.extend(escolhe(ouve(a + i, a + j)?, s(a + i), s(a + j)).1);
                }
                if nota(&o, ta, tb) > nota(&r, ta, tb) {
                    r = o;
                }
            }
            for _ in 0..2 {
                let mut mudou = false;
                for (x, y) in fala.vaos(&r, ta, tb) {
                    // um vão comprido vai em partes, para o modelo não pular de novo
                    let (p, q) = (((x - 0.25).max(ta) * 48000.0) as usize, (((y + 0.25).min(tb) * 48000.0) as usize).min(voz.len()));
                    let partes: Vec<(usize, usize)> = if y - x > 9.0 { divide(&voz[p..q], 8.0).into_iter().map(|(i, j)| (p + i, p + j)).collect() } else { vec![(p, q)] };
                    for (p, q) in partes {
                        let mut c = ouve(p, q)?;
                        c.iter_mut().for_each(|w| w.retain(|w| { let c = (w.ini + w.fim) / 2.0; c > x - 0.05 && c < y + 0.05 }));
                        let m = escolhe(c, s(p), s(q)).1;
                        mudou |= !m.is_empty();
                        r.extend(m);
                    }
                }
                if !mudou {
                    break;
                }
                r.sort_by(|a, b| a.ini.total_cmp(&b.ini));
                for i in 1..r.len() {
                    if r[i - 1].fim > r[i].ini {
                        r[i - 1].fim = r[i].ini.max(r[i - 1].ini + 0.02);
                    }
                }
            }
            v.extend(r);
            prog(0.85 + b as f32 / tot * 0.15);
        }
        ajusta_bordas(&mut v, voz);
        Ok(v)
    }
}

const PEDACO: f64 = 26.0;

/// Onde existe voz, a cada 50 ms, sem depender das palavras.
pub struct Falado(Vec<bool>);
impl Falado {
    pub fn novo(voz: &[f32]) -> Self {
        let e = envelope_db(voz, 2400);
        let lim = (percentil(&e, 95.0) - 24.0).max(-55.0);
        Self(e.iter().map(|v| *v > lim).collect())
    }
    fn i(&self, t: f64) -> usize {
        ((t * 20.0).round().max(0.0) as usize).min(self.0.len())
    }
    /// Segundos com voz entre `a` e `b`.
    pub fn voz(&self, a: f64, b: f64) -> f64 {
        let (a, b) = (self.i(a), self.i(b));
        if b > a { self.0[a..b].iter().filter(|x| **x).count() as f64 / 20.0 } else { 0.0 }
    }
    /// Quanto da voz virou palavra, valendo mais as palavras de que o modelo tem certeza.
    fn nota(&self, v: &[Palavra], a: f64, b: f64) -> f32 {
        let tot = self.voz(a, b).max(0.05);
        (v.iter().map(|p| self.voz(p.ini - 0.1, p.fim + 0.1).min(1.2) * (0.15 + p.conf as f64)).sum::<f64>() / tot) as f32
    }
    /// Trechos com voz e sem nenhuma palavra.
    fn vaos(&self, v: &[Palavra], a: f64, b: f64) -> Vec<(f64, f64)> {
        let mut r = vec![];
        let mut ant = a;
        for (x, y) in v.iter().map(|p| (p.ini, p.fim)).chain([(b, b)]) {
            if x - ant > 0.7 && self.voz(ant + 0.1, x - 0.1) > 0.45 {
                r.push((ant, x));
            }
            ant = ant.max(y);
        }
        r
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
    let p = pontos_idioma(v);
    if p[0].0 > 0.0 { p[0].1.into() } else { "pt".into() }
}
/// De 0,4 (parece outro idioma) a 1 (parece este mesmo, ou não dá para dizer).
fn parecenca(v: &[Palavra], idioma: &str) -> f32 {
    let p = pontos_idioma(v);
    let Some(meu) = p.iter().find(|x| x.1 == idioma) else { return 1.0 };
    if v.len() < 4 || p[0].0 <= 0.0 { 1.0 } else { 0.4 + 0.6 * (meu.0 + 0.3) / (p[0].0 + 0.3) }
}
fn pontos_idioma(v: &[Palavra]) -> Vec<(f32, &'static str)> {
    let t: Vec<String> = v.iter().take(1500).map(|p| p.txt.to_lowercase().replace('’', "'").trim_matches(|c: char| !c.is_alphabetic()).to_string()).collect();
    let todo: String = t.concat();
    let conta = |f: &dyn Fn(char) -> bool| todo.chars().filter(|c| f(*c)).count() * 3 > todo.chars().count();
    for (l, f) in [("ja", (|c| ('\u{3040}'..='\u{30ff}').contains(&c)) as fn(char) -> bool), ("ko", |c| ('\u{ac00}'..='\u{d7af}').contains(&c)), ("zh", |c| ('\u{4e00}'..='\u{9fff}').contains(&c)), ("hi", |c| ('\u{0900}'..='\u{097f}').contains(&c)), ("ar", |c| ('\u{0600}'..='\u{06ff}').contains(&c)), ("ru", |c| ('\u{0400}'..='\u{04ff}').contains(&c)), ("el", |c| ('\u{0370}'..='\u{03ff}').contains(&c)), ("th", |c| ('\u{0e00}'..='\u{0e7f}').contains(&c))] {
        if conta(&f) {
            return vec![(1000.0, l)];
        }
    }
    // as palavras mais comuns de cada idioma; as que existem em vários contam para todos, e as próprias desempatam
    const L: &[(&str, &str)] = &[
        ("pt", "que de a o e não do da em um para é com uma os no se na por mais as dos como mas foi ao ele das tem à seu sua ou ser quando muito há nos já está eu também só pelo pela até isso ela entre era depois sem mesmo aos ter seus quem nas me esse eles estão você tinha foram essa num nem suas meu às minha têm numa pelos elas havia seja qual será nós tenho lhe deles essas esses pelas este fosse dele então aqui vai vou gente porque são assim onde bem dar fazer certo coisa hoje aí né tá vídeo vocês dia ver muita todo toda"),
        ("es", "de la que el en y a los se del las un por con no una su para es al lo como más o pero sus le ha me si sin sobre este ya entre cuando todo esta ser son dos también fue había era muy años hasta desde está mi porque qué sólo han yo hay vez puede todos así nos ni parte tiene él uno donde bien tiempo mismo ese ahora cada e vida otro después te otros aunque esa eso hace otra gobierno tan durante siempre día tanto ella tres sí dijo sido gran país según menos"),
        ("en", "the of and to in is you that it he was for on are as with his they i at be this have from or one had by word but not what all were we when your can said there use an each which she do how their if will up other about out many then them these so some her would make like him into time has look two more go see no way could people my than first been who its now find long down day did get come made may"),
        ("fr", "de la le et les des en un du une que est pour qui dans a par plus pas au sur ne se ce il sont mais comme ou si leur y dont elle avec être cette ont ses tout nous sa même aux fait lui on son entre sans aussi ces peut vous je tu quand très où c'est qu'il n'est d'un d'une j'ai ça alors"),
        ("de", "der die und in den von zu das mit sich des auf für ist im dem nicht ein eine als auch es an werden aus er hat dass sie nach wird bei einer um am sind noch wie einem über einen so zum war haben nur oder aber vor zur bis mehr durch man sein wurde ich wir ihr was wenn kann schon hier dann"),
        ("it", "di che è e la il un a per in una non sono mi con si lo ha da ho le ma ti cosa ci questo no come al io te se del bene o i qui più della hai tutto era mio gli anche quello dei nel alla molto fare solo cui delle sua perché suo quando dal fatto essere"),
        ("nl", "de het een en van ik te dat die in is niet je zijn op aan met als voor had er maar om hem dan zou of wat mijn men dit zo door over ze zich bij ook tot heeft hebben deze naar kan geen nog wel moet zij worden meer uit"),
        ("pl", "i w nie na z do to się że jest jak o co ale po tak za od go czy przez jego tylko być może już dla są tego jej który które mnie by kiedy bardzo ten ich też jeszcze mi ma"),
        ("sv", "och i att det som en på är av för med den till inte har de ett om han men var jag sig från vi så kan när år säger hon under också efter eller nu sin där vid mot ska skulle kommer ut får finns vara hade alla andra mycket än här då"),
        ("da", "og i at det er en til af på for med der de den ikke som har et jeg vi han var kan men om så fra sig hun skal være blev nu eller når bare ud mig hvad"),
        ("ro", "și de a în la cu pe nu o că din să un mai este pentru care ce au fi se am dar ca sunt lui ei al ale prin după fost când aceasta acest până"),
        ("cs", "a se v na je že to s z do i o k ve pro za by ale si po jako podle od jsem tak jeho které který jsou jen byl nebo už jak co aby"),
        ("fi", "ja on ei se että hän oli en mutta ovat kun niin myös kuin joka ole sen tai mitä minä vain jos nyt sitä olla"),
        ("hu", "a az és hogy nem is egy ez meg de csak már volt van azt mint el még ha ki vagy lesz ami én"),
        ("hr", "i u je se na da za su od s kao ne o iz do koji što ali bi to biti koje nije ili samo ako bio"),
    ];
    let mut pontos: Vec<(f32, &'static str)> = L
        .iter()
        .map(|(c, p)| {
            let v: std::collections::HashMap<&str, usize> = p.split(' ').enumerate().map(|(i, w)| (w, i)).collect();
            // em frase curta, na dúvida, vale o idioma mais falado
            let peso = if matches!(*c, "pt" | "es" | "en" | "fr" | "de" | "it") { 1.0 } else { 0.8 };
            (t.iter().filter_map(|w| v.get(w.as_str())).map(|i| peso / (1.0 + *i as f32 / 120.0)).sum(), *c)
        })
        .collect();
    pontos.sort_by(|a, b| b.0.total_cmp(&a.0));
    pontos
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

#[cfg(test)]
mod testes_idioma {
    use super::*;
    #[test]
    fn reconhece_o_idioma() {
        for (l, x) in [
            ("pt", "E porque do caminho trabalhoso trarás a gente débil e cansada, diz que na terra podes reformá-la, que a natureza obriga a descer."),
            ("pt", "Vai dar certo, calma."),
            ("es", "El perro come en la casa porque no hay comida fuera, y su dueño está contento."),
            ("en", "I think we should go there and look at it before the end of the day."),
            ("fr", "Je ne sais pas si c'est vrai, mais il faut que tu viennes avec nous dans la voiture."),
            ("de", "Ich habe das nicht gewusst, aber wir können es noch einmal mit ihm versuchen."),
            ("it", "Non so che cosa dire, ma questo è il problema della nostra casa."),
            ("nl", "Ik weet niet wat we met het huis moeten doen, maar dat is geen probleem."),
            ("pl", "Nie wiem, co to jest, ale tylko on może to zrobić dla nas."),
            ("ru", "Я не знаю, что это такое."), ("ja", "これは日本語の文章です"), ("zh", "这是中文句子"), ("hi", "यह हिन्दी में है"), ("ko", "이것은 한국어입니다"),
        ] {
            let v: Vec<Palavra> = x.split(' ').map(|w| Palavra { ini: 0.0, fim: 0.1, txt: w.into(), conf: 1.0 }).collect();
            assert_eq!(adivinha_idioma(&v), l, "{x}");
        }
    }
}
