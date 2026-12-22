//! Um arquivo aberto: as camadas já separadas, as edições da pessoa e a exportação.
use crate::cadeia;
use crate::cadeia::*;
use crate::camadas::{self, Evento};
use crate::cortes::{self, Item, Regras};
use crate::dsp::*;
use crate::dublagem::{self, Dublagem};
use crate::fala::Palavra;
use crate::fusao;
use crate::midia::{self, Formato, Gravador, Info, SR};
use crate::mp4::{Plano, Trilha};
use crate::rede::{Disp, Rede};
use crate::separa::{por_trechos, Moss, Regenera};
use anyhow::{bail, Context, Result};
use memmap2::Mmap;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};

const VERSAO_CAMADAS: u32 = 1;

struct Camada(Mmap);
impl Camada {
    fn grava(dir: &Path, nome: &str, x: &[f32]) -> Result<Self> {
        let p = dir.join(nome);
        let b = unsafe { std::slice::from_raw_parts(x.as_ptr() as *const u8, std::mem::size_of_val(x)) };
        std::fs::write(&p, b).with_context(|| format!("sem_espaco: {}", p.display()))?;
        Self::abre(&p)
    }
    fn abre(p: &Path) -> Result<Self> {
        let f = std::fs::File::open(p)?;
        if f.metadata()?.len() == 0 {
            bail!("camada_vazia");
        }
        Ok(Self(unsafe { Mmap::map(&f)? }))
    }
    fn ver(&self) -> &[f32] {
        unsafe { std::slice::from_raw_parts(self.0.as_ptr() as *const f32, self.0.len() / 4) }
    }
}

/// O que o programa descobriu sobre a gravação, em números que a tela explica em palavras.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Diagnostico {
    /// distância entre a voz e o ruído de fundo, dB
    pub ruido_db: f32,
    /// quanto o tratamento baixou o fundo, dB
    pub reducao_db: f32,
    /// quanto da sala aparecia depois de cada sílaba, dB (mais alto = mais eco)
    pub eco_db: f32,
    pub lufs_antes: f32,
    pub pico_antes: f32,
    /// voz ocupando até que frequência, Hz
    pub alcance: f32,
    pub estourado: bool,
    /// 0 = só limpeza, 1 = voz regenerada
    pub regenerado: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Edicao {
    pub ajustes: Ajustes,
    pub zonas: Vec<Zona>,
    pub palavras: Vec<Palavra>,
    pub regras: Regras,
    pub itens: Vec<Item>,
    /// partes marcadas para exportar em separado
    pub partes: Vec<Parte>,
    pub idioma_fala: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parte {
    pub ini: f64,
    pub fim: f64,
    pub nome: String,
}

pub struct Projeto {
    pub info: Info,
    pub dir: PathBuf,
    nc: usize,
    n: usize,
    orig: Vec<Camada>,
    voz: Camada,
    est: Camada,
    sons: Vec<Camada>,
    rui: Vec<Camada>,
    mus: Vec<Camada>,
    nivel: Curva,
    resp: Curva,
    pub eventos: Vec<Evento>,
    pub diag: Diagnostico,
    ed: RwLock<Edicao>,
    cortes: RwLock<Vec<(f64, f64)>>,
    versao: AtomicU64,
    ganho: AtomicU32,
    lufs: Mutex<f64>,
    pub mudou: AtomicBool,
}

impl Fonte for Projeto {
    fn len(&self) -> usize { self.n }
    fn canais(&self) -> usize { self.nc }
    fn original(&self, c: usize) -> &[f32] { self.orig[c].ver() }
    fn voz(&self) -> &[f32] { self.voz.ver() }
    fn estudio(&self) -> &[f32] { self.est.ver() }
    fn sons(&self, c: usize) -> &[f32] { self.sons[c].ver() }
    fn ruido(&self, c: usize) -> &[f32] { self.rui[c].ver() }
    fn musica(&self, c: usize) -> &[f32] { self.mus[c].ver() }
    fn nivel(&self) -> &Curva { &self.nivel }
    fn respiros(&self) -> &Curva { &self.resp }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Etapa {
    Lendo,
    Limpando,
    Regenerando,
    Separando,
    Medindo,
}

/// Redes carregadas. Ficam na memória só enquanto há fila de tratamento.
pub struct Redes {
    pub moss: Moss,
    pub reg: Regenera,
}
impl Redes {
    pub fn abre(dir: &Path) -> Result<Self> {
        let r = |n: &str| Rede::abre(&dir.join(n), Disp::Cpu, 0);
        Ok(Self { moss: Moss::nova(r("limpeza.onnx")?), reg: Regenera::nova(r("regenera-ouvido.onnx")?, r("regenera-voz.onnx")?) })
    }
}

fn chave(p: &Path) -> String {
    let m = std::fs::metadata(p).ok();
    let mut h = Sha256::new();
    h.update(p.to_string_lossy().as_bytes());
    h.update(m.as_ref().map(|m| m.len()).unwrap_or(0).to_le_bytes());
    let t = m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
    h.update(t.to_le_bytes());
    h.update(VERSAO_CAMADAS.to_le_bytes());
    h.finalize()[..10].iter().map(|b| format!("{b:02x}")).collect()
}

impl Projeto {
    pub fn amostras(&self) -> usize { self.n }
    pub fn duracao(&self) -> f64 { self.n as f64 / SR as f64 }
    pub fn canais(&self) -> usize { self.nc }

    /// Abre o arquivo e trata. `redes` só é chamada se ainda não houver resultado guardado.
    pub fn prepara(p: &Path, trabalho: &Path, padrao: &Edicao, redes: impl FnOnce() -> Result<std::sync::Arc<Redes>>, cancela: &AtomicBool, bruta: &dyn Fn(Vec<f32>), mut prog: impl FnMut(Etapa, f32)) -> Result<Self> {
        let info = midia::examina(p)?;
        let dir = trabalho.join(chave(p));
        if dir.join("pronto.json").exists() {
            match Self::reabre(info.clone(), &dir, padrao) {
                Ok(p) => return Ok(p),
                Err(_) => { let _ = std::fs::remove_dir_all(&dir); }
            }
        }
        std::fs::create_dir_all(&dir).with_context(|| format!("sem_espaco: {}", dir.display()))?;
        let r = Self::trata(info, &dir, padrao, redes, cancela, bruta, &mut prog);
        if r.is_err() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        r
    }

    fn trata(info: Info, dir: &Path, padrao: &Edicao, redes: impl FnOnce() -> Result<std::sync::Arc<Redes>>, cancela: &AtomicBool, bruta: &dyn Fn(Vec<f32>), prog: &mut impl FnMut(Etapa, f32)) -> Result<Self> {
        let confere = || if cancela.load(Relaxed) { bail!("cancelado") } else { Ok(()) };
        // a faixa com mais canais úteis costuma ser a principal; por padrão, a primeira
        let ch = info.faixas[0].canais.clamp(1, 2);
        prog(Etapa::Lendo, 0.0);
        let bruto = dir.join("bruto.raw");
        midia::decodifica(&info.caminho, 0, ch, info.duracao, &bruto, cancela, |x| prog(Etapa::Lendo, x))?;
        let mut canais: Vec<Vec<f32>> = {
            let m = Camada::abre(&bruto)?;
            let x = m.ver();
            (0..ch as usize).map(|c| x.iter().skip(c).step_by(ch as usize).map(|v| if v.is_finite() { *v } else { 0.0 }).collect()).collect()
        };
        let _ = std::fs::remove_file(&bruto);
        // estéreo "de mentira" (dois canais iguais) ou microfone ligado num lado só viram mono
        if canais.len() == 2 {
            let (a, b) = (rms(&canais[0]), rms(&canais[1]));
            let dif = (canais[0].iter().zip(&canais[1]).map(|(x, y)| ((x - y) as f64).powi(2)).sum::<f64>() / canais[0].len() as f64).sqrt() as f32;
            if dif < 0.02 * a.max(b) || a < b * 0.02 || b < a * 0.02 {
                if b > a {
                    canais.swap(0, 1);
                }
                canais.truncate(1);
            }
        }
        // tira o desnível de corrente contínua
        for c in &mut canais {
            let m = (c.iter().map(|v| *v as f64).sum::<f64>() / c.len() as f64) as f32;
            if m.abs() > 1e-5 {
                c.iter_mut().for_each(|v| *v -= m);
            }
        }
        // som que acaba antes da imagem ganha silêncio no fim, para os cortes não perderem os últimos quadros
        let imagem = (info.duracao * SR as f64).round() as usize;
        if info.video.is_some() && imagem > canais[0].len() {
            canais.iter_mut().for_each(|c| c.resize(imagem, 0.0));
        }
        let n = canais[0].len();
        let nc = canais.len();
        let mono: Vec<f32> = if nc == 1 { canais[0].clone() } else { canais[0].iter().zip(&canais[1]).map(|(a, b)| (a + b) * 0.5).collect() };
        confere()?;
        // a tela mostra a onda crua sendo limpa enquanto o trabalho anda
        bruta((0..1200).map(|i| mono[i * n / 1200..((i + 1) * n / 1200).max(i * n / 1200 + 1).min(n)].iter().step_by((n / 1200 / 512).max(1)).fold(0f32, |a, v| a.max(v.abs()))).collect());

        prog(Etapa::Limpando, 0.0);
        let redes = redes()?;
        // as redes foram treinadas com fala em nível normal: gravação muito baixa entra amplificada
        let nivel = percentil(&envelope_db(&mono, 4800), 92.0);
        let g = lin((-22.0 - nivel).clamp(-12.0, 40.0)).min(0.97 / mono.iter().fold(1e-6f32, |a, v| a.max(v.abs())));
        let x: Vec<f32> = mono.iter().map(|v| v * g).collect();
        let nat = por_trechos(&x, SR as usize * 10, SR as usize, |t| redes.moss.trecho(t), |p| { prog(Etapa::Limpando, p); confere() })?;

        prog(Etapa::Regenerando, 0.0);
        let x16 = reamostra(&x, 48000, 16000);
        let ger16 = redes.reg.tudo(&x16, |p| { prog(Etapa::Regenerando, p); confere() })?;
        let mut ger = reamostra(&ger16, 16000, 48000);
        ger.resize(n, 0.0);
        drop((x16, ger16));

        prog(Etapa::Separando, 0.1);
        let mut f = fusao::funde(&nat, &ger, &x);
        // onde a voz regenerada diria outra coisa, fica a real; com eco a troca se ouve mais, então é mais rara
        f.estudio = fusao::confere(&f.voz, &f.estudio, &f.dif, if f.diag.eco_db > -34.0 { 7.0 } else { 6.0 }).0;
        confere()?;
        let ig = 1.0 / g;
        let voz: Vec<f32> = f.voz.iter().map(|v| v * ig).collect();
        let est: Vec<f32> = f.estudio.iter().map(|v| v * ig).collect();
        let nat: Vec<f32> = nat.iter().map(|v| v * ig).collect();
        drop((ger, x));
        prog(Etapa::Separando, 0.4);
        let mut sons = vec![];
        let mut rui = vec![];
        for (i, c) in canais.iter().enumerate() {
            // quanto da voz está em cada canal
            let k = if nc == 1 { 1.0 } else {
                let (mut a, mut b) = (0f64, 1e-9f64);
                for (v, o) in nat.iter().zip(c) {
                    a += (*v as f64) * (*o as f64);
                    b += (*v as f64) * (*v as f64);
                }
                (a / b) as f32
            };
            let fundo: Vec<f32> = c.iter().zip(&nat).map(|(o, v)| o - v * k).collect();
            let (s, r) = camadas::divide_fundo(&fundo);
            sons.push(s);
            rui.push(r);
            prog(Etapa::Separando, 0.4 + 0.5 * (i + 1) as f32 / nc as f32);
            confere()?;
        }
        let fundo0: Vec<f32> = sons[0].iter().zip(&rui[0]).map(|(a, b)| a + b).collect();
        let eventos = camadas::eventos(&sons[0], &fundo0, &voz);

        prog(Etapa::Medindo, 0.0);
        let mut diag = f.diag;
        let mut e = ebur128::EbuR128::new(1, SR, ebur128::Mode::I).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let _ = e.add_frames_f32(&mono);
        diag.lufs_antes = e.loudness_global().unwrap_or(-70.0).max(-70.0) as f32;
        let pico = canais.iter().flat_map(|c| c.iter()).fold(0f32, |a, v| a.max(v.abs()));
        diag.pico_antes = db(pico);
        // achatado no topo: muitas amostras grudadas no pico
        let colado = canais[0].windows(3).filter(|w| w[1].abs() > pico * 0.985 && (w[0] - w[1]).abs() < pico * 0.004 && (w[2] - w[1]).abs() < pico * 0.004).count();
        diag.estourado = pico > 0.5 && colado > SR as usize / 200;
        let nivel = curva_nivel(&est);
        let resp = curva_respiros(&est);
        let zero = vec![0f32; n];
        let gv = |nome: &str, x: &[f32]| Camada::grava(dir, nome, x);
        let p = Self {
            nc,
            n,
            orig: canais.iter().enumerate().map(|(i, c)| gv(&format!("orig{i}.raw"), c)).collect::<Result<_>>()?,
            voz: gv("voz.raw", &voz)?,
            est: gv("estudio.raw", &est)?,
            sons: sons.iter().enumerate().map(|(i, c)| gv(&format!("sons{i}.raw"), c)).collect::<Result<_>>()?,
            rui: rui.iter().enumerate().map(|(i, c)| gv(&format!("ruido{i}.raw"), c)).collect::<Result<_>>()?,
            mus: {
                // grava uma vez só: o Windows não deixa reescrever um arquivo que já está aberto na memória
                gv("musica.raw", &zero)?;
                (0..nc).map(|_| Camada::abre(&dir.join("musica.raw"))).collect::<Result<_>>()?
            },
            nivel,
            resp,
            eventos,
            diag,
            info,
            dir: dir.to_path_buf(),
            ed: RwLock::new(padrao.clone()),
            cortes: Default::default(),
            versao: AtomicU64::new(1),
            ganho: AtomicU32::new(0),
            lufs: Mutex::new(-70.0),
            mudou: AtomicBool::new(false),
        };
        p.mede();
        std::fs::write(dir.join("pronto.json"), serde_json::to_vec(&serde_json::json!({ "nc": nc, "n": n, "eventos": p.eventos, "diag": p.diag }))?)?;
        p.salva();
        prog(Etapa::Medindo, 1.0);
        Ok(p)
    }

    fn reabre(info: Info, dir: &Path, padrao: &Edicao) -> Result<Self> {
        let j: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("pronto.json"))?)?;
        let (nc, n) = (j["nc"].as_u64().context("nc")? as usize, j["n"].as_u64().context("n")? as usize);
        let ab = |nome: String| -> Result<Camada> {
            let c = Camada::abre(&dir.join(nome))?;
            if c.ver().len() != n {
                bail!("camada_incompleta");
            }
            Ok(c)
        };
        let ed: Edicao = std::fs::read(dir.join("edicao.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| padrao.clone());
        let est = ab("estudio.raw".into())?;
        let p = Self {
            nc,
            n,
            orig: (0..nc).map(|i| ab(format!("orig{i}.raw"))).collect::<Result<_>>()?,
            voz: ab("voz.raw".into())?,
            nivel: curva_nivel(est.ver()),
            resp: curva_respiros(est.ver()),
            est,
            sons: (0..nc).map(|i| ab(format!("sons{i}.raw"))).collect::<Result<_>>()?,
            rui: (0..nc).map(|i| ab(format!("ruido{i}.raw"))).collect::<Result<_>>()?,
            mus: (0..nc).map(|_| ab("musica.raw".into())).collect::<Result<_>>()?,
            eventos: serde_json::from_value(j["eventos"].clone())?,
            diag: serde_json::from_value(j["diag"].clone())?,
            info,
            dir: dir.to_path_buf(),
            ed: RwLock::new(ed),
            cortes: Default::default(),
            versao: AtomicU64::new(1),
            ganho: AtomicU32::new(0),
            lufs: Mutex::new(-70.0),
            mudou: AtomicBool::new(false),
        };
        p.recalcula_cortes();
        p.mede();
        // marca o uso, para a limpeza do espaço apagar primeiro o que está parado
        let _ = std::fs::write(dir.join("usado"), b"1");
        Ok(p)
    }

    pub fn edicao(&self) -> Edicao { self.ed.read().clone() }
    pub fn salva(&self) {
        if let Ok(b) = serde_json::to_vec(&*self.ed.read()) {
            let t = self.dir.join("edicao.tmp");
            if std::fs::write(&t, b).is_ok() {
                let _ = std::fs::rename(t, self.dir.join("edicao.json"));
            }
        }
    }
    /// Muda a edição. O volume final é recalculado à parte (`mede`), sem travar a tela.
    pub fn edita(&self, f: impl FnOnce(&mut Edicao)) {
        f(&mut self.ed.write());
        self.versao.fetch_add(1, AcqRel);
        self.mudou.store(true, Release);
    }
    /// "Automático" vira a escolha feita para esta gravação. As duas vozes não se misturam: a soma delas soaria metálica.
    fn resolve(&self, a: &Ajustes) -> Ajustes {
        Ajustes { estudio: if a.estudio < 0.0 { self.diag.regenerado.round() } else { a.estudio.round() }, ..a.clone() }
    }
    pub fn receita(&self) -> (u64, Ajustes, f32, Vec<Zona>) {
        let e = self.ed.read();
        (self.versao.load(Acquire), self.resolve(&e.ajustes), f32::from_bits(self.ganho.load(Relaxed)), e.zonas.clone())
    }
    pub fn cortes(&self) -> Vec<(f64, f64)> { self.cortes.read().clone() }
    pub fn recalcula_cortes(&self) {
        let e = self.ed.read();
        let prot: Vec<(f64, f64)> = e.zonas.iter().filter(|z| z.modo != ModoZona::Mudo).map(|z| (z.ini, z.fim)).collect();
        *self.cortes.write() = cortes::calcula(&e.itens, &e.palavras, &e.regras, self.duracao(), &prot);
    }
    pub fn mede(&self) -> f64 {
        let (aj, z) = { let e = self.ed.read(); (self.resolve(&e.ajustes), e.zonas.clone()) };
        let m = cadeia::mede(self, &aj, &z);
        let l = m.lufs;
        *self.lufs.lock() = l;
        self.ganho.store(m.ganho(aj.alvo, aj.teto).to_bits(), Relaxed);
        self.versao.fetch_add(1, AcqRel);
        l
    }
    /// Ganho que deixa o original no mesmo volume do tratado: comparação justa, sem "mais alto parece melhor".
    pub fn ganho_original(&self) -> f32 {
        let g = f32::from_bits(self.ganho.load(Relaxed));
        let alvo = *self.lufs.lock() as f32 + g;
        lin((alvo - self.diag.lufs_antes).clamp(-12.0, 24.0).min(-self.diag.pico_antes - 0.5).max(-12.0))
    }

    /// Picos para desenhar a onda: (mínimo, máximo) por coluna.
    pub fn onda(&self, qual: &str, de: f64, ate: f64, colunas: usize) -> Vec<f32> {
        let x: &[f32] = match qual { "original" => self.orig[0].ver(), "voz" => self.voz.ver(), "sons" => self.sons[0].ver(), "ruido" => self.rui[0].ver(), _ => self.est.ver() };
        use rayon::prelude::*;
        let (a, b) = (de * SR as f64, ate * SR as f64);
        let p = (b - a) / colunas.max(1) as f64;
        (0..colunas)
            .into_par_iter()
            .flat_map_iter(|c| {
                let i = ((a + p * c as f64).max(0.0) as usize).min(self.n);
                let j = ((a + p * (c + 1) as f64).max(0.0) as usize).clamp(i, self.n).max((i + 1).min(self.n));
                // trechos enormes por coluna: amostra em passos, sem perder os picos audíveis
                let salto = ((j - i) / 2048).max(1);
                let (mut mi, mut ma) = (0f32, 0f32);
                for v in x[i..j].iter().step_by(salto) {
                    mi = mi.min(*v);
                    ma = ma.max(*v);
                }
                [mi, ma]
            })
            .collect()
    }

    pub fn camada(&self, qual: &str) -> &[f32] {
        match qual { "original" => self.orig[0].ver(), "voz" => self.voz.ver(), "sons" => self.sons[0].ver(), "ruido" => self.rui[0].ver(), _ => self.est.ver() }
    }

    /// Mistura final dos `trechos` (em segundos), com silêncio em `mudos` e emendas sem estalo.
    pub fn rende(&self, trechos: &[(f64, f64)], mudos: &[(f64, f64)], cancela: &AtomicBool, prog: impl FnMut(f32), saida: impl FnMut(&[f32]) -> Result<()>) -> Result<()> {
        let (_, aj, ganho, zonas) = self.receita();
        self.mistura(self, false, &aj, ganho, &zonas, trechos, mudos, cancela, prog, saida)
    }

    #[allow(clippy::too_many_arguments)]
    fn mistura(&self, f: &dyn Fonte, voz_na_saida: bool, aj: &Ajustes, ganho: f32, zonas: &[Zona], trechos: &[(f64, f64)], mudos: &[(f64, f64)], cancela: &AtomicBool, mut prog: impl FnMut(f32), mut saida: impl FnMut(&[f32]) -> Result<()>) -> Result<()> {
        let nc = self.nc;
        let mut lim = Limitador::novo(nc, aj.teto);
        let mut pular = lim.atraso() * nc;
        let tot: f64 = trechos.iter().map(|t| t.1 - t.0).sum::<f64>().max(1e-6);
        let mut feito = 0f64;
        let rampa = 384usize; // 8 ms
        let bloco = SR as usize / 2;
        let mut buf = vec![0f32; bloco * nc];
        let mut fora = 0isize; // posição no arquivo final
        for &(a, b) in trechos {
            let i0 = (a * SR as f64).round() as usize;
            let i1 = ((b * SR as f64).round() as usize).max(i0);
            let mut m = Mesa::nova(aj, ganho);
            if voz_na_saida {
                m.desl = fora - i0 as isize;
            }
            let aq = i0.saturating_sub(SR as usize / 2);
            let mut lixo = vec![0f32; (i0 - aq) * nc];
            m.processa(f, zonas, aq, &mut lixo);
            let mut i = i0;
            while i < i1 {
                if cancela.load(Relaxed) {
                    bail!("cancelado");
                }
                let k = bloco.min(i1 - i);
                let o = &mut buf[..k * nc];
                m.processa(f, zonas, i, o);
                // na dublagem a voz atravessa o corte, então a emenda não pode abaixar o volume
                if !voz_na_saida {
                    for q in 0..k {
                        let p = i + q;
                        let mut g = 1f32;
                        if trechos.len() > 1 || a > 0.0 {
                            g = g.min((p - i0) as f32 / rampa as f32);
                        }
                        if trechos.len() > 1 || i1 < self.n {
                            g = g.min((i1 - p) as f32 / rampa as f32);
                        }
                        if g < 1.0 {
                            o[q * nc..(q + 1) * nc].iter_mut().for_each(|v| *v *= g);
                        }
                    }
                    silencia(o, nc, i, mudos, rampa);
                }
                lim.processa(o);
                let s = pular.min(o.len());
                pular -= s;
                saida(&o[s..])?;
                i += k;
                feito += k as f64 / SR as f64;
                prog((feito / tot) as f32);
            }
            fora += (i1 - i0) as isize;
        }
        let mut cauda = vec![0f32; lim.atraso() * nc];
        lim.processa(&mut cauda);
        saida(&cauda)
    }

    fn trilha(&self, tmp: &mut Vec<PathBuf>) -> Result<Trilha> {
        match Trilha::abre(&self.info.caminho) {
            Ok(t) => Ok(t),
            Err(_) => {
                // outros contêineres: só troca a embalagem, a imagem continua a mesma
                let p = self.dir.join("embalagem.mp4");
                midia::roda(midia::comando(midia::ferramenta("ffmpeg")).args(["-v", "error", "-nostdin", "-y", "-i"]).arg(&self.info.caminho).args(["-map", "0:v:0", "-c", "copy", "-strict", "-2"]).arg(&p)).context("video_sem_corte")?;
                tmp.push(p.clone());
                Trilha::abre(&p).context("video_sem_corte")
            }
        }
    }

    /// Quanto sobra e quanto seria regravado em cada modo de corte, para a pessoa escolher sabendo.
    pub fn previa_corte(&self, de: f64, ate: f64, com_cortes: bool) -> Result<PreviaCorte> {
        let mut tmp = vec![];
        let t = self.trilha(&mut tmp)?;
        let c = if com_cortes { self.cortes() } else { vec![] };
        let m = cortes::restante(&c, de, ate);
        let (a, b) = (Plano::novo(&t, &m, false), Plano::novo(&t, &m, true));
        let s = |v: &[(f64, f64)]| v.iter().map(|x| x.1 - x.0).sum::<f64>();
        for p in tmp {
            let _ = std::fs::remove_file(p);
        }
        Ok(PreviaCorte { ideal: s(&m), copia: s(&a.intervalos(&t)), exato: s(&b.intervalos(&t)), regravado: b.regravado(&t), gop: t.maior_gop(), pode_exato: matches!(self.info.video.as_ref().map(|v| v.codec.as_str()), Some("h264" | "hevc")) })
    }

    pub fn exporta(&self, op: &Exportacao, cancela: &AtomicBool, mut prog: impl FnMut(f32)) -> Result<PathBuf> {
        let (de, ate) = op.trecho.unwrap_or((0.0, self.duracao()));
        let (de, ate) = (de.max(0.0), ate.min(self.duracao()));
        if ate - de < 0.05 {
            bail!("trecho_vazio");
        }
        let c = if op.cortes { self.cortes() } else { vec![] };
        let fica = cortes::restante(&c, de, ate);
        if fica.is_empty() {
            bail!("nada_para_exportar");
        }
        if let Some(d) = op.destino.parent() {
            std::fs::create_dir_all(d).with_context(|| format!("pasta: {}", d.display()))?;
        }
        let inteiro = fica.len() == 1 && fica[0].0 < 1e-3 && (fica[0].1 - self.duracao()).abs() < 1e-3;
        match &op.tipo {
            Tipo::Audio { formato, kbps, taxa } => {
                let mut g = Gravador::audio(&op.destino, self.nc as u32, *formato, *kbps, *taxa, self.info.video.is_none().then_some(self.info.caminho.as_path()))?;
                self.rende(&fica, &[], cancela, &mut prog, |x| g.escreve(x))?;
                g.termina()?;
            }
            Tipo::Video { kbps, exato, manter_original } => {
                if self.info.video.is_none() {
                    bail!("sem_video");
                }
                if inteiro {
                    let mut g = Gravador::video(&self.info.caminho, &op.destino, self.nc as u32, *kbps, *manter_original, None)?;
                    self.rende(&fica, &[], cancela, &mut prog, |x| g.escreve(x))?;
                    g.termina()?;
                } else {
                    let (v, iv) = self.video_cortado(&fica, *exato, cancela, |x| prog(x * 0.5))?;
                    let mudos = fora_de(&iv, &fica);
                    let r = (|| {
                        let mut g = Gravador::video(&v, &op.destino, self.nc as u32, *kbps, false, None)?;
                        self.rende(&iv, &mudos, cancela, |x| prog(0.5 + x * 0.5), |x| g.escreve(x))?;
                        g.termina()
                    })();
                    let _ = std::fs::remove_file(&v);
                    r?;
                }
            }
        }
        Ok(op.destino.clone())
    }

    /// Só a imagem, já cortada. Devolve o arquivo e os intervalos do original que ele mostra.
    pub fn video_cortado(&self, fica: &[(f64, f64)], exato: bool, cancela: &AtomicBool, prog: impl FnMut(f32)) -> Result<(PathBuf, Vec<(f64, f64)>)> {
        let mut tmp = vec![];
        let t = self.trilha(&mut tmp)?;
        let v = self.info.video.clone().context("sem_video")?;
        let exato = exato && matches!(v.codec.as_str(), "h264" | "hevc");
        let p = Plano::novo(&t, fica, exato);
        let s = self.dir.join(format!("imagem-{}.mp4", std::process::id()));
        let mut k = 0;
        let mut regs = vec![];
        let r = p.monta(&t, &s, cancela, |a, b, q| {
            k += 1;
            let o = self.dir.join(format!("regrava-{k}.mp4"));
            regs.push(o.clone());
            midia::regrava(&t.arq, &v, a, b, q, &o)
        }, prog);
        for f in tmp.into_iter().chain(regs) {
            let _ = std::fs::remove_file(f);
        }
        if r.is_err() {
            let _ = std::fs::remove_file(&s);
        }
        r?;
        Ok((s, p.intervalos(&t)))
    }
}

/// Uma dublagem ligada ao corte com que foi feita: o tempo das falas só vale para essa versão do vídeo.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DubProjeto {
    pub dub: Dublagem,
    pub iv: Vec<(f64, f64)>,
    pub fica: Vec<(f64, f64)>,
    pub exato: bool,
}

struct Dublado<'a> {
    p: &'a Projeto,
    voz: &'a [f32],
    reta: Curva,
}
impl Fonte for Dublado<'_> {
    fn len(&self) -> usize { self.p.n }
    fn canais(&self) -> usize { self.p.nc }
    fn original(&self, c: usize) -> &[f32] { self.p.orig[c].ver() }
    fn voz(&self) -> &[f32] { self.voz }
    fn estudio(&self) -> &[f32] { self.voz }
    fn sons(&self, c: usize) -> &[f32] { self.p.sons[c].ver() }
    fn ruido(&self, c: usize) -> &[f32] { self.p.rui[c].ver() }
    fn musica(&self, c: usize) -> &[f32] { self.p.mus[c].ver() }
    fn nivel(&self) -> &Curva { &self.reta }
    fn respiros(&self) -> &Curva { &self.reta }
}

impl Projeto {
    pub fn pasta_dub(&self, cod: &str) -> PathBuf {
        self.dir.join(format!("dub-{cod}"))
    }
    pub fn dublagem(&self, cod: &str) -> Option<DubProjeto> {
        serde_json::from_slice(&std::fs::read(self.pasta_dub(cod).join("dub.json")).ok()?).ok()
    }
    pub fn salva_dublagem(&self, d: &DubProjeto) -> Result<()> {
        let p = self.pasta_dub(&d.dub.idioma);
        std::fs::create_dir_all(&p)?;
        let t = p.join("dub.tmp");
        std::fs::write(&t, serde_json::to_vec(d)?)?;
        std::fs::rename(t, p.join("dub.json"))?;
        Ok(())
    }
    pub fn dublagens(&self) -> Vec<DubProjeto> {
        dublagem::IDIOMAS.iter().filter_map(|i| self.dublagem(i.cod)).collect()
    }
    /// Prepara as linhas na linha do tempo do vídeo final. O resultado vale para todos os idiomas da fila.
    pub fn base_dublagem(&self, com_cortes: bool, exato: bool) -> Result<DubProjeto> {
        let c = if com_cortes { self.cortes() } else { vec![] };
        let fica = cortes::restante(&c, 0.0, self.duracao());
        let inteiro = fica.len() == 1 && fica[0].0 < 1e-3 && (fica[0].1 - self.duracao()).abs() < 1e-3;
        let iv = if self.info.video.is_some() && !inteiro {
            let mut tmp = vec![];
            let t = self.trilha(&mut tmp)?;
            let iv = Plano::novo(&t, &fica, exato && matches!(self.info.video.as_ref().map(|v| v.codec.as_str()), Some("h264" | "hevc"))).intervalos(&t);
            tmp.iter().for_each(|p| { let _ = std::fs::remove_file(p); });
            iv
        } else {
            fica.clone()
        };
        let pal: Vec<Palavra> = {
            let e = self.ed.read();
            // só as palavras que ficaram no vídeo
            e.palavras.iter().filter(|p| { let m = (p.ini + p.fim) / 2.0; fica.iter().any(|f| m >= f.0 && m <= f.1) }).cloned().collect()
        };
        Ok(DubProjeto { dub: dublagem::linhas(&pal, &iv), iv, fica, exato })
    }

    /// Exporta uma dublagem: só o áudio, ou o vídeo com ela.
    pub fn exporta_dublado(&self, d: &DubProjeto, tipo: &Tipo, destino: &Path, imagem: Option<&Path>, cancela: &AtomicBool, mut prog: impl FnMut(f32)) -> Result<()> {
        if let Some(p) = destino.parent() {
            std::fs::create_dir_all(p).with_context(|| format!("pasta: {}", p.display()))?;
        }
        let nivel = percentil(&envelope_db(self.camada("estudio"), 4800), 90.0);
        let voz = dublagem::faixa(&d.dub, &self.pasta_dub(&d.dub.idioma), nivel)?;
        let f = Dublado { p: self, voz: &voz, reta: Curva::default() };
        let (_, aj, _, zonas) = self.receita();
        // zonas de "original" trariam a voz em português de volta; na dublagem viram "sons"
        let zonas: Vec<Zona> = zonas.into_iter().map(|z| if z.modo == ModoZona::Original { Zona { modo: ModoZona::Sons, ..z } } else { z }).collect();
        let mut e = cadeia::Medidor::novo(self.nc).context("canais")?;
        self.mistura(&f, true, &aj, 0.0, &zonas, &d.iv, &[], cancela, |x| prog(x * 0.4), |x| { e.soma(x); Ok(()) })?;
        let ganho = cadeia::Medida::junta(vec![e]).ganho(aj.alvo, aj.teto);
        let trilha = dublagem::idioma(&d.dub.idioma).map(|i| (i.faixa, i.nome));
        let mut p2 = |x: f32| prog(0.4 + x * 0.6);
        match tipo {
            Tipo::Audio { formato, kbps, taxa } => {
                let mut g = Gravador::audio(destino, self.nc as u32, *formato, *kbps, *taxa, None)?;
                self.mistura(&f, true, &aj, ganho, &zonas, &d.iv, &[], cancela, &mut p2, |x| g.escreve(x))?;
                g.termina()
            }
            Tipo::Video { kbps, .. } => {
                let mut g = Gravador::video(imagem.unwrap_or(&self.info.caminho), destino, self.nc as u32, *kbps, false, trilha)?;
                self.mistura(&f, true, &aj, ganho, &zonas, &d.iv, &[], cancela, &mut p2, |x| g.escreve(x))?;
                g.termina()
            }
        }
    }
    /// A imagem que combina com a dublagem (cortada, se for o caso). `None` = usa o arquivo original.
    pub fn imagem_da_dublagem(&self, d: &DubProjeto, cancela: &AtomicBool) -> Result<Option<PathBuf>> {
        if self.info.video.is_none() {
            bail!("sem_video");
        }
        let inteiro = d.fica.len() == 1 && d.fica[0].0 < 1e-3 && (d.fica[0].1 - self.duracao()).abs() < 1e-3;
        if inteiro { Ok(None) } else { Ok(Some(self.video_cortado(&d.fica, d.exato, cancela, |_| {})?.0)) }
    }
}

/// Partes de `iv` que não estão em `fica` (sobras de imagem até o quadro-chave): o som delas é silenciado.
pub fn fora_de(iv: &[(f64, f64)], fica: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut v = vec![];
    for &(a, b) in iv {
        let mut t = a;
        for &(x, y) in fica.iter().filter(|f| f.1 > a && f.0 < b) {
            if x > t + 1e-4 {
                v.push((t, x));
            }
            t = t.max(y);
        }
        if t < b - 1e-4 {
            v.push((t, b));
        }
    }
    v
}

fn silencia(o: &mut [f32], nc: usize, ini: usize, mudos: &[(f64, f64)], rampa: usize) {
    let n = o.len() / nc;
    for &(a, b) in mudos {
        let (a, b) = ((a * SR as f64) as isize, (b * SR as f64) as isize);
        let r = rampa as isize;
        let (x, y) = ((a - ini as isize).max(0), (b - ini as isize).min(n as isize));
        for q in x..y {
            let p = q + ini as isize;
            // a voz some em 8 ms depois do fim da fala e volta inteira no começo da próxima
            let g = (1.0 - (p - a) as f32 / r as f32).max(1.0 - (b - p) as f32 / r as f32).clamp(0.0, 1.0);
            for v in &mut o[q as usize * nc..(q as usize + 1) * nc] {
                *v *= g;
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreviaCorte {
    pub ideal: f64,
    pub copia: f64,
    pub exato: f64,
    pub regravado: f64,
    pub gop: f64,
    pub pode_exato: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "tipo")]
pub enum Tipo {
    Audio { formato: Formato, kbps: u32, #[serde(default)] taxa: u32 },
    Video { kbps: u32, #[serde(default)] exato: bool, #[serde(default)] manter_original: bool },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exportacao {
    pub destino: PathBuf,
    #[serde(flatten)]
    pub tipo: Tipo,
    #[serde(default)]
    pub trecho: Option<(f64, f64)>,
    #[serde(default)]
    pub cortes: bool,
}

/// Apaga resultados guardados além do limite, começando pelos parados há mais tempo.
pub fn limpa_trabalho(dir: &Path, limite: u64, manter: &[PathBuf]) {
    let tam = |p: &Path| std::fs::read_dir(p).map(|d| d.filter_map(|e| e.ok()?.metadata().ok()).map(|m| m.len()).sum::<u64>()).unwrap_or(0);
    let mut v: Vec<(std::time::SystemTime, u64, PathBuf)> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).map(|p| (std::fs::metadata(p.join("usado")).or(std::fs::metadata(&p)).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), tam(&p), p)).collect())
        .unwrap_or_default();
    v.sort_by_key(|x| x.0);
    let mut tot: u64 = v.iter().map(|x| x.1).sum();
    for (_, t, p) in v {
        if tot <= limite {
            break;
        }
        if manter.contains(&p) {
            continue;
        }
        if std::fs::remove_dir_all(&p).is_ok() {
            tot -= t;
        }
    }
}
