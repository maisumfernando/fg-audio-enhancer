//! Reprodução: uma linha prepara o som alguns décimos à frente e a placa só consome o que já está pronto.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use fg_motor::cadeia::{Limitador, Mesa};
use fg_motor::dsp::reamostra;
use fg_motor::projeto::Projeto;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::Arc;

#[derive(Default)]
struct Fila {
    q: VecDeque<[f32; 2]>,
    /// posição (amostras em 48 kHz) do próximo quadro a sair da fila
    marcas: VecDeque<(usize, u64)>,
}

pub struct Tocador {
    fila: Arc<Mutex<Fila>>,
    pub tocando: Arc<AtomicBool>,
    /// posição ouvida, em amostras de 48 kHz do arquivo original
    pub pos: Arc<AtomicU64>,
    busca: Arc<AtomicU64>,
    pub original: Arc<AtomicBool>,
    pub pular: Arc<AtomicBool>,
    pub volume: Arc<AtomicU32>,
    /// pico recente da saída, para o medidor
    pub pico: Arc<AtomicU32>,
    pub projeto: Arc<Mutex<Option<Arc<Projeto>>>>,
    /// trecho em repetição (ini, fim) em amostras
    pub laco: Arc<Mutex<Option<(u64, u64)>>>,
    pub fim: Arc<AtomicBool>,
}
const NADA: u64 = u64::MAX;

impl Tocador {
    pub fn novo() -> Self {
        let t = Self {
            fila: Default::default(),
            tocando: Default::default(),
            pos: Default::default(),
            busca: Arc::new(AtomicU64::new(NADA)),
            original: Default::default(),
            pular: Arc::new(AtomicBool::new(true)),
            volume: Arc::new(AtomicU32::new(1f32.to_bits())),
            pico: Default::default(),
            projeto: Default::default(),
            laco: Default::default(),
            fim: Default::default(),
        };
        t.inicia();
        t
    }
    pub fn vai(&self, s: f64) {
        let p = (s.max(0.0) * 48000.0) as u64;
        self.pos.store(p, Relaxed);
        self.busca.store(p, Release);
        self.fim.store(false, Relaxed);
    }
    pub fn abre(&self, p: Option<Arc<Projeto>>) {
        self.tocando.store(false, Relaxed);
        *self.projeto.lock() = p;
        *self.laco.lock() = None;
        self.vai(0.0);
    }

    fn inicia(&self) {
        // ---- quem prepara
        let (fila, tocando, busca, orig, pular, proj, laco, fim, pos) = (self.fila.clone(), self.tocando.clone(), self.busca.clone(), self.original.clone(), self.pular.clone(), self.projeto.clone(), self.laco.clone(), self.fim.clone(), self.pos.clone());
        std::thread::Builder::new()
            .name("prepara-som".into())
            .spawn(move || {
                let mut cur = 0u64;
                let mut mesa: Option<(u64, Mesa, Limitador, usize)> = None;
                let mut buf = vec![0f32; 2048 * 2];
                let mut mist = 0f32; // 0 = tratado, 1 = original
                loop {
                    let b = busca.swap(NADA, AcqRel);
                    if b != NADA {
                        cur = b;
                        let mut f = fila.lock();
                        f.q.clear();
                        f.marcas.clear();
                        mesa = None;
                    }
                    let p = proj.lock().clone();
                    let cheia = fila.lock().q.len() > 48000 / 5;
                    let (Some(p), true, false) = (p, tocando.load(Relaxed), cheia) else {
                        std::thread::sleep(std::time::Duration::from_millis(8));
                        continue;
                    };
                    let total = p.amostras() as u64;
                    if let Some((a, z)) = *laco.lock() {
                        if cur >= z || cur < a.saturating_sub(48000 / 10) {
                            cur = a;
                        }
                    }
                    let mut n = 1024usize;
                    if pular.load(Relaxed) {
                        let t = cur as f64 / 48000.0;
                        if let Some(c) = p.cortes().iter().find(|c| c.1 > t + 1e-4) {
                            if t >= c.0 - 1e-4 {
                                cur = (c.1 * 48000.0).ceil() as u64;
                            } else {
                                n = n.min(((c.0 - t) * 48000.0).ceil().max(1.0) as usize);
                            }
                        }
                    }
                    if cur >= total {
                        if fila.lock().q.is_empty() {
                            tocando.store(false, Relaxed);
                            fim.store(true, Relaxed);
                            pos.store(total, Relaxed);
                        }
                        std::thread::sleep(std::time::Duration::from_millis(8));
                        continue;
                    }
                    n = n.min((total - cur) as usize);
                    let nc = p.canais();
                    let (ver, aj, ganho, zonas) = p.receita();
                    let m = match &mut mesa {
                        Some(m) if m.3 == nc => {
                            if m.0 != ver {
                                m.1.ajusta(&aj, ganho);
                                m.0 = ver;
                            }
                            m
                        }
                        _ => {
                            let mut m = (ver, Mesa::nova(&aj, ganho), Limitador::novo(nc, aj.teto), nc);
                            // aquece os filtros com o trecho anterior
                            let a = (cur as usize).saturating_sub(4800);
                            let mut x = vec![0f32; (cur as usize - a) * nc];
                            m.1.processa(&*p, &zonas, a, &mut x);
                            mesa.insert(m)
                        }
                    };
                    let x = &mut buf[..n * nc];
                    m.1.processa(&*p, &zonas, cur as usize, x);
                    m.2.processa(x);
                    let go = p.ganho_original();
                    let alvo = if orig.load(Relaxed) { 1.0 } else { 0.0 };
                    let mut f = fila.lock();
                    if busca.load(Acquire) == NADA {
                        for i in 0..n {
                            mist += (alvo - mist) * 0.004;
                            let k = cur as usize + i;
                            let o = |c: usize| fg_motor::cadeia::Fonte::original(&*p, c.min(nc - 1))[k] * go;
                            let t = |c: usize| x[i * nc + c.min(nc - 1)];
                            f.q.push_back([t(0) * (1.0 - mist) + o(0) * mist, t(1) * (1.0 - mist) + o(1) * mist]);
                        }
                        f.marcas.push_back((n, cur));
                        cur += n as u64;
                    }
                }
            })
            .ok();

        // ---- quem entrega para a placa de som
        let (fila, tocando, vol, pico, pos) = (self.fila.clone(), self.tocando.clone(), self.volume.clone(), self.pico.clone(), self.pos.clone());
        std::thread::Builder::new()
            .name("saida-de-som".into())
            .spawn(move || loop {
                let morreu = Arc::new(AtomicBool::new(false));
                let s = abre_saida(fila.clone(), tocando.clone(), vol.clone(), pico.clone(), pos.clone(), morreu.clone());
                if let Some(s) = s {
                    if s.play().is_ok() {
                        // troca sozinho quando a pessoa liga um fone ou muda a saída no Windows
                        while !morreu.load(Relaxed) {
                            std::thread::sleep(std::time::Duration::from_millis(300));
                        }
                    }
                    drop(s);
                } else {
                    // sem placa de som: o tempo continua andando para a tela não travar
                    for _ in 0..150 {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        if tocando.load(Relaxed) {
                            tira(&mut fila.lock(), 960, &pos);
                        }
                    }
                }
            })
            .ok();
    }
}

fn tira(f: &mut Fila, n: usize, pos: &AtomicU64) -> usize {
    let n = n.min(f.q.len());
    f.q.drain(..n);
    anda(f, n, pos);
    n
}
fn anda(f: &mut Fila, mut n: usize, pos: &AtomicU64) {
    while n > 0 {
        let Some(m) = f.marcas.front_mut() else { break };
        let k = n.min(m.0);
        m.0 -= k;
        m.1 += k as u64;
        n -= k;
        pos.store(m.1, Relaxed);
        if m.0 == 0 {
            f.marcas.pop_front();
        }
    }
}

fn abre_saida(fila: Arc<Mutex<Fila>>, tocando: Arc<AtomicBool>, vol: Arc<AtomicU32>, pico: Arc<AtomicU32>, pos: Arc<AtomicU64>, morreu: Arc<AtomicBool>) -> Option<cpal::Stream> {
    let d = cpal::default_host().default_output_device()?;
    let c = d.default_output_config().ok()?;
    let (nc, sr) = (c.channels() as usize, c.sample_rate());
    let cfg: cpal::StreamConfig = c.config();
    let mut res: Vec<[f32; 2]> = vec![];
    let mut fase = 0f64;
    let mut ult = [0f32; 2];
    let mut suave = 0f32;
    let razao = 48000.0 / sr as f64;
    let _ = reamostra; // a prévia usa interpolação simples; a exportação usa o reamostrador completo
    d.build_output_stream(
        cfg,
        move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let q = out.len() / nc;
            let liga = tocando.load(Relaxed);
            let precisa = ((q as f64 * razao) + fase).floor() as usize + 1;
            res.clear();
            if liga {
                if let Some(mut f) = fila.try_lock() {
                    let n = precisa.min(f.q.len());
                    res.extend(f.q.drain(..n));
                    anda(&mut f, n, &pos);
                }
            }
            let v = f32::from_bits(vol.load(Relaxed));
            let mut p = 0f32;
            let mut i = 0usize;
            for o in out.chunks_mut(nc) {
                let prox = res.get(i).copied().unwrap_or([0.0; 2]);
                let a = fase as f32;
                let s = [ult[0] + (prox[0] - ult[0]) * a, ult[1] + (prox[1] - ult[1]) * a];
                suave += (if liga { v } else { 0.0 } - suave) * 0.002;
                for (c, x) in o.iter_mut().enumerate() {
                    *x = if c < 2 { s[c] * suave } else { 0.0 };
                    if nc == 1 {
                        *x = (s[0] + s[1]) * 0.5 * suave;
                    }
                }
                p = p.max(s[0].abs()).max(s[1].abs());
                fase += razao;
                while fase >= 1.0 {
                    fase -= 1.0;
                    ult = res.get(i).copied().unwrap_or([0.0; 2]);
                    i += 1;
                }
            }
            let ant = f32::from_bits(pico.load(Relaxed)) * 0.9;
            pico.store(p.max(ant).to_bits(), Relaxed);
        },
        move |_| morreu.store(true, Relaxed),
        None,
    )
    .ok()
}
