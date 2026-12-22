//! Mesa de som: junta as camadas separadas e aplica os acabamentos. O mesmo código roda na prévia e na exportação,
//! então o que se ouve é exatamente o que sai no arquivo.
use crate::dsp::*;
use serde::{Deserialize, Serialize};

const SR: f32 = 48000.0;
pub const BLOCO: usize = 256;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    /// ganho da voz, dB
    pub voz: f32,
    /// quanto dos sons do ambiente (bipes, cliques, passos) volta, 0 a 1
    pub sons: f32,
    /// quanto do ruído constante (ventilador, ar-condicionado) volta, 0 a 1
    pub ruido: f32,
    /// quanto da música de fundo volta, 0 a 1
    pub musica: f32,
    /// 1 = voz de estúdio, 0 = voz só limpa, negativo = o programa escolhe pela gravação
    pub estudio: f32,
    pub graves: f32,
    pub medios: f32,
    pub presenca: f32,
    pub brilho: f32,
    /// controle dos "s" estridentes, 0 a 1
    pub sibilos: f32,
    pub compressao: f32,
    /// iguala trechos falados mais baixo e mais alto, 0 a 1
    pub nivelar: f32,
    /// abaixa respirações e estalos entre as frases, 0 a 1
    pub respiros: f32,
    /// volume final em LUFS; None = não mexe
    pub alvo: Option<f32>,
    /// teto de pico, dBTP
    pub teto: f32,
}
impl Default for Ajustes {
    fn default() -> Self {
        Self {
            voz: 0.0,
            sons: 0.0,
            ruido: 0.0,
            musica: 0.0,
            estudio: -1.0,
            graves: 0.0,
            medios: 0.0,
            presenca: 0.0,
            brilho: 0.0,
            sibilos: 0.25,
            compressao: 0.25,
            nivelar: 0.45,
            respiros: 0.3,
            alvo: Some(-14.0),
            teto: -1.0,
        }
    }
}

/// Trecho em que o som original (ou os sons do ambiente) deve voltar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zona {
    pub ini: f64,
    pub fim: f64,
    pub modo: ModoZona,
    #[serde(default = "um")]
    pub nivel: f32,
}
fn um() -> f32 {
    1.0
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModoZona {
    /// mantém os sons do ambiente, com a voz tratada
    Sons,
    /// deixa o áudio original inteiro
    Original,
    /// silencia tudo
    Mudo,
}

#[derive(Clone)]
struct Seg {
    v: f32,
    a: f32,
}
impl Seg {
    fn novo(v: f32, ms: f32) -> Self {
        Self { v, a: 1.0 - (-1.0 / (SR * ms / 1000.0)).exp() }
    }
    #[inline]
    fn passo(&mut self, alvo: f32) -> f32 {
        self.v += (alvo - self.v) * self.a;
        self.v
    }
}

/// Compressor suave com detector RMS.
#[derive(Clone)]
struct Compressor {
    env: f32,
    g: f32,
    limiar: f32,
    razao: f32,
    joelho: f32,
    at: f32,
    rl: f32,
    ganho: f32,
}
impl Compressor {
    fn novo(q: f32) -> Self {
        let limiar = -24.0 + 2.0 * (1.0 - q);
        let razao = 1.0 + 3.0 * q;
        let c = |ms: f32| 1.0 - (-1.0 / (SR * ms / 1000.0)).exp();
        // compensa o que uma voz já nivelada perde, para o ajuste não parecer "mais baixo"
        Self { env: 0.0, g: 0.0, limiar, razao, joelho: 10.0, at: c(8.0), rl: c(140.0), ganho: (-18.0f32 - limiar).max(0.0) * (1.0 - 1.0 / razao) * 0.7 }
    }
    #[inline]
    fn passo(&mut self, x: f32) -> f32 {
        self.env += (x * x - self.env) * 0.004;
        let n = 10.0 * (self.env + 1e-10).log10();
        let d = n - self.limiar;
        let k = self.joelho / 2.0;
        let red = if d <= -k { 0.0 } else if d >= k { d * (1.0 / self.razao - 1.0) } else { (1.0 / self.razao - 1.0) * (d + k) * (d + k) / (2.0 * self.joelho) };
        self.g += (red - self.g) * if red < self.g { self.at } else { self.rl };
        x * lin(self.g + self.ganho)
    }
}

/// Reduz só a faixa dos sibilos, e só quando ela dispara acima do resto da voz.
#[derive(Clone)]
struct Sibilos {
    faixa: Biquad,
    faixa2: Biquad,
    ef: f32,
    ev: f32,
    g: f32,
    q: f32,
}
impl Sibilos {
    fn novo(q: f32) -> Self {
        Self { faixa: Biquad::passa_alta(5200.0, 0.707, SR), faixa2: Biquad::passa_alta(5200.0, 0.707, SR), ef: 0.0, ev: 0.0, g: 1.0, q }
    }
    #[inline]
    fn passo(&mut self, x: f32) -> f32 {
        let h = self.faixa.passo(x);
        let h2 = self.faixa2.passo(h);
        self.ef += (h2 * h2 - self.ef) * 0.012;
        self.ev += (x * x - self.ev) * 0.0009;
        let r = 10.0 * ((self.ef + 1e-10) / (self.ev + 1e-7)).log10();
        let exc = (r + 7.0 - 3.0 * self.q).max(0.0);
        let alvo = lin(-(exc * 0.8 * self.q).min(12.0 * self.q));
        self.g += (alvo - self.g) * if alvo < self.g { 0.02 } else { 0.0015 };
        x + h * (self.g - 1.0)
    }
}

/// Curva de ganho lenta calculada antes, olhando o arquivo inteiro (não bombeia).
#[derive(Clone, Default)]
pub struct Curva {
    pub passo: usize,
    pub db: Vec<f32>,
}
impl Curva {
    #[inline]
    pub fn em(&self, i: usize) -> f32 {
        if self.db.is_empty() {
            return 0.0;
        }
        let p = i as f32 / self.passo as f32;
        let a = (p as usize).min(self.db.len() - 1);
        let b = (a + 1).min(self.db.len() - 1);
        self.db[a] + (self.db[b] - self.db[a]) * (p - a as f32).clamp(0.0, 1.0)
    }
}

/// Nivelador: mede só onde há fala e puxa cada frase para o nível típico do arquivo.
pub fn curva_nivel(voz: &[f32]) -> Curva {
    let passo = 4800;
    let e = envelope_db(voz, passo);
    if e.is_empty() {
        return Curva::default();
    }
    let alto = percentil(&e, 95.0);
    let fala: Vec<bool> = e.iter().map(|v| *v > alto - 26.0 && *v > -60.0).collect();
    let ativos: Vec<f32> = e.iter().zip(&fala).filter(|x| *x.1).map(|x| *x.0).collect();
    if ativos.len() < 5 {
        return Curva { passo, db: vec![0.0; e.len()] };
    }
    let alvo = percentil(&ativos, 60.0);
    let jan = 15isize; // ±1,5 s
    let n = e.len() as isize;
    let mut db = vec![f32::NAN; e.len()];
    for i in 0..n {
        let (mut s, mut w) = (0f64, 0f64);
        for j in (i - jan).max(0)..(i + jan + 1).min(n) {
            if fala[j as usize] {
                let p = 1.0 - (j - i).abs() as f64 / (jan + 1) as f64;
                s += 10f64.powf(e[j as usize] as f64 / 10.0) * p;
                w += p;
            }
        }
        if w > 1.2 {
            db[i as usize] = (alvo - 10.0 * (s / w).log10() as f32 + 1.5).clamp(-9.0, 9.0);
        }
    }
    // pausas herdam o ganho das frases vizinhas
    let mut ult = db.iter().copied().find(|v| v.is_finite()).unwrap_or(0.0);
    for v in db.iter_mut() {
        if v.is_finite() { ult = *v } else { *v = ult }
    }
    for _ in 0..2 {
        let c = db.clone();
        for i in 0..db.len() {
            let (a, b) = (i.saturating_sub(4), (i + 5).min(db.len()));
            db[i] = c[a..b].iter().sum::<f32>() / (b - a) as f32;
        }
    }
    Curva { passo, db }
}

/// Curva que abaixa o que não é fala (respiração, estalo de boca, resto de ruído) entre as frases.
pub fn curva_respiros(voz: &[f32]) -> Curva {
    let passo = 480;
    let e = envelope_db(voz, passo);
    if e.is_empty() {
        return Curva::default();
    }
    // energia com voz sonora (80–1000 Hz) separa fala de sopro
    let mut g = voz.to_vec();
    Biquad::passa_alta(80.0, 0.707, SR).aplica(&mut g);
    Biquad::passa_baixa(900.0, 0.707, SR).aplica(&mut g);
    Biquad::passa_baixa(900.0, 0.707, SR).aplica(&mut g);
    let s = envelope_db(&g, passo);
    let (te, ts) = (percentil(&e, 95.0), percentil(&s, 95.0));
    let n = e.len();
    let mut fala = vec![false; n];
    for i in 0..n {
        fala[i] = s[i] > ts - 24.0 || e[i] > te - 14.0;
    }
    // consoantes no começo e no fim das palavras ficam protegidas
    let mut perto = vec![false; n];
    for i in 0..n {
        if fala[i] {
            for p in perto.iter_mut().take((i + 19).min(n)).skip(i.saturating_sub(13)) {
                *p = true;
            }
        }
    }
    let mut db: Vec<f32> = perto.iter().map(|p| if *p { 0.0 } else { -1.0 }).collect();
    for _ in 0..2 {
        let c = db.clone();
        for i in 0..n {
            let (a, b) = (i.saturating_sub(3), (i + 4).min(n));
            db[i] = c[a..b].iter().sum::<f32>() / (b - a) as f32;
        }
    }
    Curva { passo, db }
}

/// Camadas separadas de um arquivo. Voz é sempre mono; o fundo acompanha os canais do original.
pub trait Fonte: Sync {
    fn len(&self) -> usize;
    fn canais(&self) -> usize;
    fn original(&self, c: usize) -> &[f32];
    fn voz(&self) -> &[f32];
    fn estudio(&self) -> &[f32];
    fn sons(&self, c: usize) -> &[f32];
    fn ruido(&self, c: usize) -> &[f32];
    fn musica(&self, c: usize) -> &[f32];
    fn nivel(&self) -> &Curva;
    fn respiros(&self) -> &Curva;
}

#[derive(Clone)]
pub struct Mesa {
    aj: Ajustes,
    pa: [Biquad; 2],
    eq: Vec<Biquad>,
    comp: Compressor,
    sib: Sibilos,
    s_voz: Seg,
    s_est: Seg,
    s_sons: Seg,
    s_rui: Seg,
    s_mus: Seg,
    s_orig: Seg,
    s_mudo: Seg,
    s_final: Seg,
    pub ganho_final: f32,
    /// a voz pode vir de outra linha do tempo (dublagem): posição dela = posição do original + `desl`
    pub desl: isize,
}

impl Mesa {
    pub fn nova(aj: &Ajustes, ganho_final: f32) -> Self {
        let mut eq = vec![];
        if aj.graves.abs() > 0.05 {
            eq.push(Biquad::prateleira(170.0, aj.graves, false, SR));
        }
        if aj.medios.abs() > 0.05 {
            eq.push(Biquad::sino(480.0, 0.8, aj.medios, SR));
        }
        if aj.presenca.abs() > 0.05 {
            eq.push(Biquad::sino(3400.0, 0.7, aj.presenca, SR));
        }
        if aj.brilho.abs() > 0.05 {
            eq.push(Biquad::prateleira(9000.0, aj.brilho, true, SR));
        }
        Self {
            pa: [Biquad::passa_alta(62.0, 0.54, SR), Biquad::passa_alta(62.0, 1.31, SR)],
            eq,
            comp: Compressor::novo(aj.compressao.clamp(0.0, 1.0)),
            sib: Sibilos::novo(aj.sibilos.clamp(0.0, 1.0)),
            s_voz: Seg::novo(lin(aj.voz), 15.0),
            s_est: Seg::novo(aj.estudio.clamp(0.0, 1.0), 30.0),
            s_sons: Seg::novo(aj.sons, 25.0),
            s_rui: Seg::novo(aj.ruido, 25.0),
            s_mus: Seg::novo(aj.musica, 25.0),
            s_orig: Seg::novo(0.0, 12.0),
            s_mudo: Seg::novo(1.0, 8.0),
            s_final: Seg::novo(lin(ganho_final), 60.0),
            aj: aj.clone(),
            ganho_final,
            desl: 0,
        }
    }

    /// Troca os ajustes no meio da reprodução sem estalo.
    pub fn ajusta(&mut self, aj: &Ajustes, ganho_final: f32) {
        let mut n = Self::nova(aj, ganho_final);
        n.pa = self.pa;
        n.desl = self.desl;
        if n.eq.len() == self.eq.len() {
            for (a, b) in n.eq.iter_mut().zip(&self.eq) {
                a.herda(b);
            }
        }
        n.comp.env = self.comp.env;
        n.comp.g = self.comp.g;
        n.sib.herda(&self.sib);
        for (a, b) in [(&mut n.s_voz, &self.s_voz), (&mut n.s_est, &self.s_est), (&mut n.s_sons, &self.s_sons), (&mut n.s_rui, &self.s_rui), (&mut n.s_mus, &self.s_mus), (&mut n.s_orig, &self.s_orig), (&mut n.s_mudo, &self.s_mudo), (&mut n.s_final, &self.s_final)] {
            a.v = b.v;
        }
        *self = n;
    }

    /// Processa de `ini` até preencher `out` (intercalado em `fonte.canais()`).
    pub fn processa(&mut self, f: &dyn Fonte, zonas: &[Zona], ini: usize, out: &mut [f32]) {
        let nc = f.canais();
        let n = out.len() / nc;
        let (voz, est, len) = (f.voz(), f.estudio(), f.len());
        let mut feito = 0;
        while feito < n {
            let b = BLOCO.min(n - feito);
            let i0 = ini + feito;
            let t = i0 as f64 / SR as f64;
            let z = zonas.iter().find(|z| t >= z.ini && t < z.fim);
            let (a_sons, a_orig, a_mudo) = match z.map(|z| (z.modo, z.nivel)) {
                Some((ModoZona::Sons, n)) => (n.max(self.aj.sons), 0.0, 1.0),
                Some((ModoZona::Original, n)) => (self.aj.sons, n.min(1.0), 1.0),
                Some((ModoZona::Mudo, _)) => (self.aj.sons, 0.0, 0.0),
                None => (self.aj.sons, 0.0, 1.0),
            };
            let nivel = lin(f.nivel().em(i0) * self.aj.nivelar);
            let resp = lin(f.respiros().em(i0) * 36.0 * self.aj.respiros);
            let nivel1 = lin(f.nivel().em(i0 + b) * self.aj.nivelar);
            let resp1 = lin(f.respiros().em(i0 + b) * 36.0 * self.aj.respiros);
            for k in 0..b {
                let i = i0 + k;
                let o = &mut out[(feito + k) * nc..(feito + k + 1) * nc];
                if i >= len {
                    o.fill(0.0);
                    continue;
                }
                let fr = k as f32 / b as f32;
                let e = self.s_est.passo(self.aj.estudio.clamp(0.0, 1.0));
                let iv = (i as isize + self.desl) as usize;
                let (a, b) = (voz.get(iv).copied().unwrap_or(0.0), est.get(iv).copied().unwrap_or(0.0));
                let mut v = a + (b - a) * e;
                v *= (nivel + (nivel1 - nivel) * fr) * (resp + (resp1 - resp) * fr);
                v = self.pa[0].passo(v);
                v = self.pa[1].passo(v);
                for q in &mut self.eq {
                    v = q.passo(v);
                }
                if self.aj.sibilos > 0.01 {
                    v = self.sib.passo(v);
                }
                if self.aj.compressao > 0.01 {
                    v = self.comp.passo(v);
                }
                v *= self.s_voz.passo(lin(self.aj.voz));
                let (gs, gr, gm) = (self.s_sons.passo(a_sons), self.s_rui.passo(self.aj.ruido), self.s_mus.passo(self.aj.musica));
                let (go, gu) = (self.s_orig.passo(a_orig), self.s_mudo.passo(a_mudo));
                let gf = self.s_final.passo(lin(self.ganho_final));
                for (c, o) in o.iter_mut().enumerate() {
                    let fundo = f.sons(c)[i] * gs + f.ruido(c)[i] * gr + f.musica(c)[i] * gm;
                    let x = (v + fundo) * (1.0 - go) + f.original(c)[i] * go;
                    *o = x * gu * gf;
                }
            }
            feito += b;
        }
    }
}

impl Sibilos {
    fn herda(&mut self, o: &Self) {
        self.faixa = o.faixa;
        self.faixa2 = o.faixa2;
        self.ef = o.ef;
        self.ev = o.ev;
        self.g = o.g;
    }
}

/// Limitador de pico real com antecipação de 2 ms. Mede também entre as amostras (4×).
pub struct Limitador {
    nc: usize,
    teto: f32,
    ant: usize,
    fila: Vec<f32>,
    pos: usize,
    minimos: std::collections::VecDeque<(usize, f32)>,
    media: Vec<f32>,
    soma: f64,
    solta: f32,
    n: usize,
    hist: Vec<[f32; 12]>,
    tp: Vec<[f32; 12]>,
}
impl Limitador {
    pub fn novo(nc: usize, teto_db: f32) -> Self {
        let ant = 96;
        // interpolador de 4 fases com 12 pontos
        let tp = (1..4)
            .map(|f| {
                let mut k = [0f32; 12];
                for (i, c) in k.iter_mut().enumerate() {
                    let t = i as f32 - 5.5 + 0.5 - f as f32 / 4.0;
                    let s = if t.abs() < 1e-6 { 1.0 } else { (std::f32::consts::PI * t).sin() / (std::f32::consts::PI * t) };
                    let w = 0.5 + 0.5 * (std::f32::consts::PI * t / 6.5).cos();
                    *c = s * w;
                }
                let s: f32 = k.iter().sum();
                k.map(|c| c / s)
            })
            .collect();
        Self { nc, teto: lin(teto_db), ant, fila: vec![0.0; ant * nc], pos: 0, minimos: Default::default(), media: vec![1.0; ant], soma: ant as f64, solta: 1.0, n: 0, hist: vec![[0.0; 12]; nc], tp }
    }
    pub fn atraso(&self) -> usize {
        self.ant
    }
    pub fn processa(&mut self, x: &mut [f32]) {
        for q in x.chunks_exact_mut(self.nc) {
            let mut p = 0f32;
            for (c, v) in q.iter().enumerate() {
                let h = &mut self.hist[c];
                h.copy_within(1.., 0);
                h[11] = *v;
                p = p.max(v.abs());
                for k in &self.tp {
                    p = p.max(h.iter().zip(k).map(|(a, b)| a * b).sum::<f32>().abs());
                }
            }
            let g = if p > self.teto { self.teto / p } else { 1.0 };
            while self.minimos.back().map(|m| m.1 >= g).unwrap_or(false) {
                self.minimos.pop_back();
            }
            self.minimos.push_back((self.n, g));
            // janela maior que a antecipação cobre o atraso do interpolador
            while self.minimos.front().map(|m| m.0 + self.ant + 8 < self.n).unwrap_or(false) {
                self.minimos.pop_front();
            }
            let alvo = self.minimos.front().unwrap().1;
            self.solta = if alvo < self.solta { alvo } else { self.solta + (alvo - self.solta) * 0.0004 };
            let i = self.n % self.ant;
            self.soma += (self.solta - self.media[i]) as f64;
            self.media[i] = self.solta;
            let g = (self.soma / self.ant as f64) as f32;
            for (c, v) in q.iter_mut().enumerate() {
                let k = self.pos * self.nc + c;
                let s = self.fila[k];
                self.fila[k] = *v;
                *v = (s * g).clamp(-self.teto, self.teto);
            }
            self.pos = (self.pos + 1) % self.ant;
            self.n += 1;
        }
    }
}

/// Mede o volume integrado da mixagem (sem o ganho final), em paralelo por trechos.
/// Mede o volume e guarda, a cada milissegundo, o pico e a energia. Com isso dá para saber
/// quanto o limitador vai tirar e compensar, sem passar o som inteiro outra vez.
pub struct Medidor {
    e: ebur128::EbuR128,
    nc: usize,
    blocos: Vec<(f32, f32)>,
}
impl Medidor {
    pub fn novo(nc: usize) -> Option<Self> {
        Some(Self { e: ebur128::EbuR128::new(nc as u32, SR as u32, ebur128::Mode::I).ok()?, nc, blocos: vec![] })
    }
    pub fn soma(&mut self, x: &[f32]) {
        let _ = self.e.add_frames_f32(x);
        self.blocos.extend(x.chunks(48 * self.nc).map(|c| (c.iter().fold(0f32, |a, v| a.max(v.abs())), c.iter().map(|v| v * v).sum::<f32>())));
    }
}
pub struct Medida {
    pub lufs: f64,
    blocos: Vec<(f32, f32)>,
}
impl Medida {
    pub fn junta(m: Vec<Medidor>) -> Self {
        let lufs = ebur128::EbuR128::loudness_global_multiple(m.iter().map(|x| &x.e)).unwrap_or(-70.0);
        Self { lufs, blocos: m.into_iter().flat_map(|x| x.blocos).collect() }
    }
    /// Quantos dB o limitador tira da fala com esse ganho.
    fn perda(&self, ganho: f32, teto: f32) -> f32 {
        // o pico verdadeiro passa um pouco do pico das amostras
        let (g, t) = (lin(ganho) * 1.03, lin(teto));
        let (mut a, mut b, mut solta) = (0f64, 1e-12f64, 1f32);
        for &(p, e) in &self.blocos {
            let alvo = if p * g > t { t / (p * g) } else { 1.0 };
            solta = if alvo < solta { alvo } else { solta + (alvo - solta) * 0.019 };
            a += (e * solta * solta) as f64;
            b += e as f64;
        }
        (-10.0 * (a / b).max(1e-6).log10()) as f32
    }
    pub fn ganho(&self, alvo: Option<f32>, teto: f32) -> f32 {
        let g0 = ganho_para(alvo, self.lufs);
        if alvo.is_none() || self.lufs <= -65.0 {
            return g0;
        }
        let mut g = g0;
        for _ in 0..4 {
            // compensar demais só achataria a voz
            g = (g0 + self.perda(g, teto).min(2.5)).min(36.0);
        }
        g
    }
}

pub fn mede(f: &dyn Fonte, aj: &Ajustes, zonas: &[Zona]) -> Medida {
    use rayon::prelude::*;
    let (n, nc) = (f.len(), f.canais());
    let parte = (SR as usize) * 40;
    let aquece = SR as usize;
    let medidores: Vec<Medidor> = (0..n.div_ceil(parte))
        .into_par_iter()
        .filter_map(|p| {
            let (a, b) = (p * parte, ((p + 1) * parte).min(n));
            let mut m = Mesa::nova(aj, 0.0);
            let mut e = Medidor::novo(nc)?;
            let ini = a.saturating_sub(aquece);
            let mut buf = vec![0f32; (a - ini) * nc];
            m.processa(f, zonas, ini, &mut buf);
            buf.resize(SR as usize * nc, 0.0);
            let mut i = a;
            while i < b {
                let k = (b - i).min(SR as usize);
                m.processa(f, zonas, i, &mut buf[..k * nc]);
                e.soma(&buf[..k * nc]);
                i += k;
            }
            Some(e)
        })
        .collect();
    Medida::junta(medidores)
}

pub fn ganho_para(alvo: Option<f32>, lufs: f64) -> f32 {
    match alvo {
        Some(a) if lufs > -65.0 => (a as f64 - lufs).clamp(-24.0, 36.0) as f32,
        _ => 0.0,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    pub struct F {
        pub v: Vec<f32>,
        pub s: Vec<f32>,
        pub c: Curva,
    }
    impl Fonte for F {
        fn len(&self) -> usize { self.v.len() }
        fn canais(&self) -> usize { 2 }
        fn original(&self, _: usize) -> &[f32] { &self.s }
        fn voz(&self) -> &[f32] { &self.v }
        fn estudio(&self) -> &[f32] { &self.v }
        fn sons(&self, _: usize) -> &[f32] { &self.s }
        fn ruido(&self, _: usize) -> &[f32] { &self.s }
        fn musica(&self, _: usize) -> &[f32] { &self.s }
        fn nivel(&self) -> &Curva { &self.c }
        fn respiros(&self) -> &Curva { &self.c }
    }
    fn fala(n: usize) -> Vec<f32> {
        (0..n).map(|i| {
            let t = i as f64 / 48000.0;
            let e = (0.5 + 0.5 * (t * 9.0).sin()).powi(2) * if (t % 4.0) < 3.0 { 1.0 } else { 0.0 };
            (((t * 2.0 * std::f64::consts::PI * 130.0).sin() + 0.5 * (t * 2.0 * std::f64::consts::PI * 1300.0).sin()) * 0.05 * e) as f32
        }).collect()
    }
    #[test]
    fn volume_final_no_alvo_e_sem_estourar() {
        let v = fala(48000 * 30);
        let f = F { s: vec![0.0; v.len()], v, c: Curva::default() };
        for alvo in [-14.0f32, -16.0, -23.0] {
            let aj = Ajustes { alvo: Some(alvo), ..Default::default() };
            let g = mede(&f, &aj, &[]).ganho(aj.alvo, aj.teto);
            let mut m = Mesa::nova(&aj, g);
            let mut out = vec![0f32; f.len() * 2];
            m.processa(&f, &[], 0, &mut out);
            Limitador::novo(2, aj.teto).processa(&mut out);
            let mut e = ebur128::EbuR128::new(2, 48000, ebur128::Mode::I | ebur128::Mode::TRUE_PEAK).unwrap();
            e.add_frames_f32(&out).unwrap();
            let (l, tp) = (e.loudness_global().unwrap(), db(e.true_peak(0).unwrap() as f32));
            assert!((l - alvo as f64).abs() < 0.4, "{alvo}: {l}");
            assert!(tp <= aj.teto + 0.15, "pico {tp}");
        }
    }
    #[test]
    fn zona_devolve_o_som() {
        let n = 48000 * 4;
        let f = F { v: vec![0.0; n], s: (0..n).map(|i| (i as f32 * 0.3).sin() * 0.1).collect(), c: Curva::default() };
        let aj = Ajustes { alvo: None, ..Default::default() };
        let mut m = Mesa::nova(&aj, 0.0);
        let mut out = vec![0f32; n * 2];
        m.processa(&f, &[Zona { ini: 1.0, fim: 2.0, modo: ModoZona::Sons, nivel: 1.0 }], 0, &mut out);
        assert!(rms(&out[..90000]) < 1e-6);
        assert!((db(rms(&out[2 * 60000..2 * 90000])) - db(rms(&f.s))).abs() < 0.5);
        assert!(rms(&out[2 * 110000..]) < 1e-4);
    }
}
