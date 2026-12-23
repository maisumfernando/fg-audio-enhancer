//! Fila de trabalho: uma coisa pesada por vez, para o computador continuar usável.
use crate::{sistema, App, Estado};
use anyhow::{anyhow, bail, Context, Result};
use fg_motor::cortes;
use fg_motor::dublagem::{self, Voz};
use fg_motor::fala::{self, Transcritor};
use fg_motor::midia::{self, FaixaExtra, Formato};
use fg_motor::modelos::{Funcao, Modelo};
use fg_motor::projeto::*;
use fg_motor::rede::Disp;
use fg_motor::whisper;
use parking_lot::{Condvar, Mutex};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "tarefa")]
pub enum Tarefa {
    Trata { arq: u32 },
    Transcreve { arq: u32, #[serde(default)] idioma: String },
    RevisaErros { arq: u32 },
    Exporta { arq: u32, itens: Vec<Exportacao> },
    Dubla { arq: u32, idiomas: Vec<String>, #[serde(default)] refaz: bool, #[serde(default)] so_traduz: bool, com_cortes: bool, #[serde(default)] exato: bool, #[serde(default)] saida: Option<SaidaDub> },
    Baixa { modelo: String },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaidaDub {
    pub pasta: PathBuf,
    pub audio: Option<Formato>,
    #[serde(default)]
    pub kbps: u32,
    pub video: bool,
    /// um vídeo só, com todas as faixas
    #[serde(default)]
    pub junto: bool,
}
impl Tarefa {
    fn arq(&self) -> Option<u32> {
        match self {
            Self::Trata { arq } | Self::Transcreve { arq, .. } | Self::RevisaErros { arq } | Self::Exporta { arq, .. } | Self::Dubla { arq, .. } => Some(*arq),
            Self::Baixa { .. } => None,
        }
    }
}

struct Item {
    id: u32,
    t: Tarefa,
    cancela: Arc<AtomicBool>,
    estado: &'static str,
    etapa: String,
    prog: f32,
    erro: String,
    saidas: Vec<PathBuf>,
}
#[derive(Default)]
struct Dentro {
    itens: Vec<Item>,
    espera: VecDeque<u32>,
    prox: u32,
}
#[derive(Clone)]
pub struct Fila(Arc<(Mutex<Dentro>, Condvar)>);

/// O que cada tarefa usa para contar como está indo.
struct Aviso<'a> {
    h: &'a AppHandle,
    f: &'a Fila,
    id: u32,
    ult: std::time::Instant,
}
impl Aviso<'_> {
    fn diz(&mut self, etapa: &str, p: f32) {
        if self.ult.elapsed().as_millis() < 70 && p < 1.0 && p > 0.0 {
            return;
        }
        self.ult = std::time::Instant::now();
        self.f.muda(self.h, self.id, |i| {
            i.etapa = etapa.into();
            i.prog = p;
        });
    }
}

impl Fila {
    pub fn nova() -> Self {
        Self(Arc::new((Mutex::new(Dentro::default()), Condvar::new())))
    }
    fn json(i: &Item) -> Value {
        json!({ "id": i.id, "t": i.t, "estado": i.estado, "etapa": i.etapa, "prog": i.prog, "erro": i.erro, "saidas": i.saidas })
    }
    pub fn visao(&self) -> Value {
        json!(self.0 .0.lock().itens.iter().map(Self::json).collect::<Vec<_>>())
    }
    fn muda(&self, h: &AppHandle, id: u32, f: impl FnOnce(&mut Item)) {
        let mut d = self.0 .0.lock();
        if let Some(i) = d.itens.iter_mut().find(|i| i.id == id) {
            f(i);
            let j = Self::json(i);
            drop(d);
            let _ = h.emit("tarefa", j);
        }
    }
    pub fn poe(&self, h: &AppHandle, _ap: &Arc<App>, t: Tarefa) -> u32 {
        let mut d = self.0 .0.lock();
        // pedir de novo o mesmo download não repete o trabalho
        if let Tarefa::Baixa { modelo } = &t {
            if let Some(i) = d.itens.iter().find(|i| matches!(&i.t, Tarefa::Baixa { modelo: m } if m == modelo) && matches!(i.estado, "fila" | "rodando")) {
                return i.id;
            }
        }
        d.prox += 1;
        let id = d.prox;
        d.itens.push(Item { id, t, cancela: Default::default(), estado: "fila", etapa: String::new(), prog: 0.0, erro: String::new(), saidas: vec![] });
        d.espera.push_back(id);
        // histórico curto
        while d.itens.len() > 60 {
            let Some(p) = d.itens.iter().position(|i| !matches!(i.estado, "fila" | "rodando")) else { break };
            d.itens.remove(p);
        }
        let j = Self::json(d.itens.last().unwrap());
        drop(d);
        self.0 .1.notify_all();
        let _ = h.emit("tarefa", j);
        id
    }
    pub fn cancela(&self, h: &AppHandle, id: u32) {
        let mut d = self.0 .0.lock();
        d.espera.retain(|x| *x != id);
        if let Some(i) = d.itens.iter_mut().find(|i| i.id == id) {
            i.cancela.store(true, Relaxed);
            if i.estado == "fila" {
                i.estado = "cancelado";
                let j = Self::json(i);
                drop(d);
                let _ = h.emit("tarefa", j);
            }
        }
    }
    pub fn cancela_arquivo(&self, h: &AppHandle, arq: u32) {
        let v: Vec<u32> = self.0 .0.lock().itens.iter().filter(|i| i.t.arq() == Some(arq) && matches!(i.estado, "fila" | "rodando")).map(|i| i.id).collect();
        v.into_iter().for_each(|i| self.cancela(h, i));
    }

    pub fn inicia(&self, h: AppHandle, ap: Arc<App>) {
        // downloads andam em paralelo com o tratamento: usam a internet, não o processador
        for baixador in [false, true] {
            let (f, h, ap) = (self.clone(), h.clone(), ap.clone());
            std::thread::spawn(move || {
                let mut redes: Option<Arc<Redes>> = None;
                loop {
                    let pega = {
                        let (m, c) = &*f.0;
                        let mut d = m.lock();
                        loop {
                            let p = d.espera.iter().position(|id| d.itens.iter().find(|i| i.id == *id).map(|i| matches!(i.t, Tarefa::Baixa { .. }) == baixador).unwrap_or(false));
                            if let Some(p) = p {
                                let id = d.espera.remove(p).unwrap();
                                let i = d.itens.iter_mut().find(|i| i.id == id).unwrap();
                                i.estado = "rodando";
                                break Some((id, i.t.clone(), i.cancela.clone()));
                            }
                            if c.wait_for(&mut d, std::time::Duration::from_secs(20)).timed_out() {
                                break None;
                            }
                        }
                    };
                    let Some((id, t, cancela)) = pega else {
                        // parado há 20 s: devolve a memória dos modelos ao Windows
                        redes = None;
                        continue;
                    };
                    sistema::acordado(true);
                    f.muda(&h, id, |_| {});
                    let mut av = Aviso { h: &h, f: &f, id, ult: std::time::Instant::now() };
                    let mut saidas = vec![];
                    // um defeito num arquivo não pode derrubar a fila
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| faz(&ap, &h, &t, &cancela, &mut av, &mut redes, &mut saidas))).unwrap_or_else(|_| Err(anyhow!("defeito_interno")));
                    let can = cancela.load(Relaxed);
                    if let (Err(e), Some(a)) = (&r, t.arq()) {
                        if matches!(t, Tarefa::Trata { .. }) {
                            if let Some(x) = ap.arqs.lock().iter_mut().find(|x| x.id == a) {
                                x.estado = Estado::Erro;
                                x.erro = if can { "cancelado".into() } else { format!("{e:#}") };
                            }
                            ap.avisa_lista(&h);
                        }
                    }
                    f.muda(&h, id, |i| {
                        i.saidas = saidas;
                        i.prog = 1.0;
                        match r {
                            Ok(()) => i.estado = "pronto",
                            Err(_) if can => i.estado = "cancelado",
                            Err(e) => {
                                i.estado = "erro";
                                i.erro = format!("{e:#}");
                            }
                        }
                    });
                    sistema::acordado(false);
                }
            });
        }
    }
}

/// Garante que um modelo e o que ele precisa estejam no computador.
fn garante(ap: &App, id: &str, cancela: &AtomicBool, av: &mut Aviso) -> Result<Modelo> {
    let m = ap.central.acha(id).with_context(|| format!("modelo_desconhecido: {id}"))?;
    let mut falta: Vec<Modelo> = m.precisa.iter().filter_map(|p| ap.central.acha(p)).collect();
    falta.push(m.clone());
    falta.retain(|m| !ap.central.pronto(m));
    let tot: u64 = falta.iter().map(|m| m.bytes()).sum::<u64>().max(1);
    let mut feito = 0;
    for x in &falta {
        ap.central.baixa(x, cancela, |a, _| av.diz("baixando", ((feito + a) as f64 / tot as f64) as f32))?;
        feito += x.bytes();
    }
    Ok(m)
}

/// O modelo escolhido pela pessoa, ou o padrão se o escolhido não existir mais.
fn escolhido(ap: &App, f: Funcao, id: &str) -> Result<String> {
    let c = ap.central.catalogo();
    c.itens.iter().find(|m| m.id == id && m.funcao == f).or(c.itens.iter().find(|m| m.funcao == f && m.padrao)).or(c.itens.iter().find(|m| m.funcao == f)).map(|m| m.id.clone()).context("sem_modelo")
}

/// Procura o executável de um motor baixado.
fn executavel(ap: &App, id: &str, nome: &str) -> Result<PathBuf> {
    let m = ap.central.acha(id).with_context(|| format!("motor_ausente: {id}"))?;
    let alvo = if cfg!(windows) { format!("{nome}.exe") } else { nome.into() };
    let mut p = vec![ap.central.pasta(&m)];
    while let Some(d) = p.pop() {
        for e in std::fs::read_dir(d)?.filter_map(|e| e.ok()) {
            let c = e.path();
            if c.is_dir() {
                p.push(c);
            } else if c.file_name().map(|n| n.to_string_lossy() == alvo).unwrap_or(false) {
                return Ok(c);
            }
        }
    }
    bail!("motor_ausente: {nome}")
}
fn arquivo(ap: &App, m: &Modelo, ext: &str) -> Result<PathBuf> {
    m.arquivos.iter().find(|a| a.nome.ends_with(ext)).map(|a| ap.central.pasta(m).join(&a.nome)).with_context(|| format!("modelo_ausente: {}", m.nome))
}

fn transcreve(ap: &App, p: &Projeto, idioma: &str, cancela: &AtomicBool, av: &mut Aviso) -> Result<()> {
    let id = escolhido(ap, Funcao::Transcricao, &ap.cfg.lock().transcricao.clone())?;
    // idioma que o modelo escolhido não entende: usa um que entenda, sem mudar a preferência da pessoa
    let l2 = idioma.get(..2).unwrap_or("");
    let sabe = |m: &Modelo| m.idiomas.is_empty() || l2.is_empty() || l2 == "au" || m.idiomas.iter().any(|i| i == l2);
    let id = if ap.central.acha(&id).map(|m| sabe(&m)).unwrap_or(true) { id } else { ap.central.catalogo().itens.iter().find(|m| m.funcao == Funcao::Transcricao && sabe(m)).map(|m| m.id.clone()).unwrap_or(id) };
    let m = garante(ap, &id, cancela, av)?;
    av.diz("transcrevendo", 0.0);
    // a voz só limpa mantém todas as consoantes; é melhor para reconhecer do que a regenerada
    let v = p.camada("voz");
    let fontes = [v, p.camada("original")];
    let pal = if m.adaptador == "whisper" {
        let exe = executavel(ap, "motor-whisper", "whisper-cli")?;
        whisper::transcreve(&exe, &arquivo(ap, &m, ".bin")?, v, idioma, &p.dir, ap.cfg.lock().usar_placa, cancela, |x| av.diz("transcrevendo", x))?
    } else {
        Transcritor::abre(&ap.central.pasta(&m), Disp::Cpu, 0)?.tudo(&fontes, idioma, cancela, |x| av.diz("transcrevendo", x))?
    };
    if pal.is_empty() {
        bail!("sem_fala");
    }
    let lingua = if idioma.is_empty() || idioma == "auto" { fala::adivinha_idioma(&pal) } else { idioma.to_string() };
    let mut r = p.edicao().regras;
    r.idioma = lingua.clone();
    let it = cortes::sugere(p.camada("estudio"), &pal, &r);
    p.edita(|e| {
        e.palavras = pal;
        e.itens = it;
        e.regras = r;
        e.idioma_fala = lingua;
    });
    p.recalcula_cortes();
    p.salva();
    Ok(())
}

fn faz(ap: &Arc<App>, h: &AppHandle, t: &Tarefa, cancela: &AtomicBool, av: &mut Aviso, redes: &mut Option<Arc<Redes>>, saidas: &mut Vec<PathBuf>) -> Result<()> {
    match t {
        Tarefa::Trata { arq } => {
            let cam = ap.arqs.lock().iter_mut().find(|a| a.id == *arq).map(|a| { a.estado = Estado::Tratando; a.caminho.clone() }).context("projeto_fechado")?;
            ap.avisa_lista(h);
            // modelos primeiro: se a internet falhar, o aviso vem antes de gastar tempo com o arquivo
            let id = escolhido(ap, Funcao::Tratamento, "tratamento-fg-1")?;
            let m = garante(ap, &id, cancela, av)?;
            let dir = ap.central.pasta(&m);
            let r2 = redes.clone();
            let mut novo = None;
            let p = Projeto::prepara(&cam, &ap.trabalho, &ap.padrao(), || {
                let r = match r2 { Some(r) => r, None => Arc::new(Redes::abre(&dir)?) };
                novo = Some(r.clone());
                Ok(r)
            }, cancela, &|v| { let _ = h.emit("bruta", json!({ "arq": arq, "picos": v })); }, |e, x| {
                // cada etapa ocupa um pedaço da barra proporcional ao tempo que leva
                let (a, b, n) = match e { Etapa::Lendo => (0.0, 0.04, "lendo"), Etapa::Limpando => (0.04, 0.36, "limpando"), Etapa::Regenerando => (0.36, 0.90, "regenerando"), Etapa::Separando => (0.90, 0.98, "separando"), Etapa::Medindo => (0.98, 1.0, "medindo") };
                av.diz(n, a + (b - a) * x);
            })?;
            if novo.is_some() {
                *redes = novo;
            }
            if let Some(a) = ap.arqs.lock().iter_mut().find(|a| a.id == *arq) {
                a.proj = Some(Arc::new(p));
                a.estado = Estado::Pronto;
            }
            ap.avisa_lista(h);
            Ok(())
        }
        Tarefa::Transcreve { arq, idioma } => {
            let p = ap.proj(*arq)?;
            transcreve(ap, &p, idioma, cancela, av)
        }
        Tarefa::RevisaErros { arq } => {
            let p = ap.proj(*arq)?;
            if p.edicao().palavras.is_empty() {
                transcreve(ap, &p, "", cancela, av)?;
            }
            let id = escolhido(ap, Funcao::Traducao, &ap.cfg.lock().traducao.clone())?;
            let m = garante(ap, &id, cancela, av)?;
            av.diz("abrindo_modelo", 0.0);
            let s = dublagem::sobe_tradutor(&executavel(ap, "motor-traducao", "llama-server")?, &arquivo(ap, &m, ".gguf")?, &p.dir, ap.cfg.lock().usar_placa, cancela)?;
            av.diz("revisando", 0.2);
            let ed = p.edicao();
            let fr = fala::frases(&ed.palavras, 14.0, 260, 0.45);
            let fora = dublagem::revisa_erros(&s, &fr.iter().map(|f| f.txt.clone()).collect::<Vec<_>>(), cancela)?;
            p.edita(|e| {
                let mut n = e.itens.iter().map(|i| i.id).max().unwrap_or(0);
                for k in fora {
                    let f = &fr[k];
                    let a = e.palavras.iter().position(|w| w.ini >= f.ini - 1e-3).unwrap_or(0);
                    let b = e.palavras.iter().rposition(|w| w.fim <= f.fim + 1e-3).map(|x| x + 1).unwrap_or(a);
                    // já marcado pelas regras não repete
                    if b <= a || e.itens.iter().any(|i| i.ativo && i.pal.map(|q| q.0 <= a && q.1 >= b).unwrap_or(false)) {
                        continue;
                    }
                    n += 1;
                    let depois = fr[k + 1..].iter().take(3).map(|f| f.txt.as_str()).collect::<Vec<_>>().join(" ");
                    e.itens.push(cortes::Item { id: n, ini: f.ini, fim: f.fim, motivo: cortes::Motivo::Recomeco, txt: f.txt.clone(), ativo: cortes::repetida(&f.txt, &depois), pal: Some((a, b)) });
                }
                e.itens.sort_by(|a, b| a.ini.total_cmp(&b.ini));
            });
            p.recalcula_cortes();
            p.salva();
            Ok(())
        }
        Tarefa::Exporta { arq, itens } => {
            let p = ap.proj(*arq)?;
            let n = itens.len().max(1) as f32;
            for (k, x) in itens.iter().enumerate() {
                let mut x = x.clone();
                if x.destino == p.info.caminho {
                    bail!("destino_igual_original");
                }
                x.destino = livre(&x.destino, saidas);
                let s = p.exporta(&x, cancela, |q| av.diz("exportando", (k as f32 + q) / n))?;
                saidas.push(s);
            }
            Ok(())
        }
        Tarefa::Dubla { arq, idiomas, refaz, so_traduz, com_cortes, exato, saida } => dubla(ap, h, *arq, idiomas, *refaz, *so_traduz, *com_cortes, *exato, saida.as_ref(), cancela, av, saidas),
        Tarefa::Baixa { modelo } => garante(ap, modelo, cancela, av).map(|_| ()),
    }
}

/// Não passa por cima de um arquivo gerado nesta mesma tarefa.
fn livre(p: &Path, usados: &[PathBuf]) -> PathBuf {
    let mut q = p.to_path_buf();
    let mut k = 2;
    while usados.contains(&q) {
        q = p.with_file_name(format!("{} {k}.{}", p.file_stem().unwrap_or_default().to_string_lossy(), p.extension().unwrap_or_default().to_string_lossy()));
        k += 1;
    }
    q
}

#[allow(clippy::too_many_arguments)]
fn dubla(ap: &Arc<App>, h: &AppHandle, arq: u32, idiomas: &[String], refaz: bool, so_traduz: bool, com_cortes: bool, exato: bool, saida: Option<&SaidaDub>, cancela: &AtomicBool, av: &mut Aviso, saidas: &mut Vec<PathBuf>) -> Result<()> {
    let p = ap.proj(arq)?;
    if p.edicao().palavras.is_empty() {
        transcreve(ap, &p, "", cancela, av)?;
        let _ = h.emit("projeto", arq);
    }
    let ed = p.edicao();
    let base = p.base_dublagem(com_cortes, exato)?;
    if base.dub.linhas.is_empty() {
        bail!("sem_fala");
    }
    let mut lista: Vec<(String, DubProjeto)> = vec![];
    for c in idiomas {
        // uma dublagem guardada só serve se o corte do vídeo for o mesmo
        let d = p.dublagem(c).filter(|d| !refaz && d.iv == base.iv && d.dub.linhas.len() == base.dub.linhas.len());
        let d = d.unwrap_or_else(|| {
            let _ = std::fs::remove_dir_all(p.pasta_dub(c));
            let mut b = base.clone();
            b.dub.idioma = c.clone();
            b
        });
        lista.push((c.clone(), d));
    }
    let origem = nome_ingles(&ed.idioma_fala);
    let n = lista.len() as f32;
    let mut erros = vec![];
    // ---- todas as traduções primeiro: o tradutor abre uma vez só e depois sai da memória
    if lista.iter().any(|d| !d.1.dub.traduzida) {
        let id = escolhido(ap, Funcao::Traducao, &ap.cfg.lock().traducao.clone())?;
        let m = garante(ap, &id, cancela, av)?;
        av.diz("abrindo_modelo", 0.0);
        let s = dublagem::sobe_tradutor(&executavel(ap, "motor-traducao", "llama-server")?, &arquivo(ap, &m, ".gguf")?, &p.dir, ap.cfg.lock().usar_placa, cancela)?;
        for (k, (c, d)) in lista.iter_mut().enumerate() {
            if d.dub.traduzida {
                continue;
            }
            let r = if c.get(..2) == ed.idioma_fala.get(..2) {
                // mesmo idioma: só fala de novo com a voz tratada
                d.dub.linhas.iter_mut().for_each(|l| l.txt = l.orig.clone());
                d.dub.traduzida = true;
                Ok(())
            } else {
                dublagem::traduz(&s, &mut d.dub, origem, cancela, |x| av.diz(&format!("traduzindo:{c}"), (k as f32 + x) / n))
            };
            p.salva_dublagem(d)?;
            let _ = h.emit("projeto", arq);
            if let Err(e) = r {
                if cancela.load(Relaxed) {
                    return Err(e);
                }
                erros.push(format!("{c}: {e:#}"));
            }
        }
    }
    if so_traduz {
        return if erros.is_empty() { Ok(()) } else { Err(anyhow!("dub_parcial: {}", erros.join("; "))) };
    }
    // ---- vozes
    if lista.iter().any(|d| d.1.dub.traduzida && !d.1.dub.falada) {
        let id = escolhido(ap, Funcao::Voz, &ap.cfg.lock().voz.clone())?;
        let m = garante(ap, &id, cancela, av)?;
        av.diz("abrindo_modelo", 0.0);
        let exe = executavel(ap, "motor-voz", "zonos3-server")?;
        let v = Voz { modelo: m.arquivos.iter().find(|a| a.nome.contains("backbone")).or(m.arquivos.first()).map(|a| ap.central.pasta(&m).join(&a.nome)).context("modelo_ausente")?, cabecas: exe.parent().unwrap_or(Path::new("")).join("alinhamento"), exe };
        let s = dublagem::sobe_voz(&v, &p.dir, cancela)?;
        // confere o que foi dito usando a transcrição, nos idiomas que ela entende
        let tr = ap.central.acha("transcricao-parakeet").filter(|m| ap.central.pronto(m)).and_then(|m| Transcritor::abre(&ap.central.pasta(&m), Disp::Cpu, 0).ok());
        let conf = |x: &[f32]| tr.as_ref().and_then(|t| t.trecho(&fg_motor::dsp::reamostra(x, 48000, 16000), 0.0).ok()).map(|v| fala::texto(&v)).unwrap_or_default();
        av.diz("ouvindo_voz", 0.0);
        let voz = dublagem::escolhe_voz(&s, &[p.camada("voz"), p.camada("original"), p.camada("estudio")], &ed.palavras, tr.as_ref().map(|_| &conf as &dyn Fn(&[f32]) -> String), &p.dir, cancela)?;
        for (k, (c, d)) in lista.iter_mut().enumerate() {
            if !d.dub.traduzida || d.dub.falada {
                continue;
            }
            let dir = p.pasta_dub(c);
            let r = dublagem::fala(&s, &voz, &mut d.dub, &dir, tr.as_ref().map(|_| &conf as &dyn Fn(&[f32]) -> String), cancela, |x| av.diz(&format!("falando:{c}"), (k as f32 + x) / n));
            p.salva_dublagem(d)?;
            let _ = h.emit("projeto", arq);
            if let Err(e) = r {
                if cancela.load(Relaxed) {
                    return Err(e);
                }
                erros.push(format!("{c}: {e:#}"));
            }
        }
    }
    // ---- arquivos
    if let Some(s) = saida {
        let nome = p.info.caminho.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let tem_video = p.info.video.is_some();
        let imagem = if tem_video && (s.video || s.junto) { p.imagem_da_dublagem(&base, cancela)? } else { None };
        let ext = p.info.video.as_ref().map(|v| midia::ext_video(&p.info.caminho, &v.codec)).unwrap_or("mp4");
        let prontas: Vec<&(String, DubProjeto)> = lista.iter().filter(|d| d.1.dub.falada).collect();
        let passos = (prontas.len() * (usize::from(s.audio.is_some()) + usize::from(s.video && tem_video) + usize::from(s.junto && tem_video))).max(1) as f32;
        let mut k = 0f32;
        let r = (|| -> Result<()> {
            let mut faixas = vec![];
            for (c, d) in &prontas {
                let et = format!("gravando:{c}");
                if let Some(f) = s.audio {
                    let o = s.pasta.join(format!("{nome} - {c}.{}", f.ext()));
                    p.exporta_dublado(d, &Tipo::Audio { formato: f, kbps: if s.kbps == 0 { 320 } else { s.kbps }, taxa: 0 }, &o, None, cancela, |x| av.diz(&et, (k + x) / passos))?;
                    saidas.push(o);
                    k += 1.0;
                }
                if s.video && tem_video {
                    let o = s.pasta.join(format!("{nome} - {c}.{ext}"));
                    p.exporta_dublado(d, &Tipo::Video { kbps: 320, exato, manter_original: false }, &o, imagem.as_deref(), cancela, |x| av.diz(&et, (k + x) / passos))?;
                    saidas.push(o);
                    k += 1.0;
                }
                if s.junto && tem_video {
                    let o = p.pasta_dub(c).join("faixa.flac");
                    p.exporta_dublado(d, &Tipo::Audio { formato: Formato::Flac, kbps: 0, taxa: 0 }, &o, None, cancela, |x| av.diz(&et, (k + x) / passos))?;
                    let i = dublagem::idioma(c).context("idioma_desconhecido")?;
                    faixas.push(FaixaExtra { arquivo: o, idioma: i.faixa.into(), titulo: i.nome.into() });
                    k += 1.0;
                }
            }
            if !faixas.is_empty() {
                // a primeira faixa é a voz original tratada, com o mesmo corte
                let o0 = p.dir.join("faixa-original.flac");
                let ei: Vec<(f64, f64)> = base.iv.clone();
                let mudos = fora_de(&ei, &base.fica);
                let mut g = midia::Gravador::audio(&o0, p.canais() as u32, Formato::Flac, 0, 0, None)?;
                p.rende(&ei, &mudos, cancela, |_| {}, |x| g.escreve(x))?;
                g.termina()?;
                let orig = dublagem::IDIOMAS.iter().find(|i| i.cod.get(..2) == ed.idioma_fala.get(..2));
                faixas.insert(0, FaixaExtra { arquivo: o0.clone(), idioma: orig.map(|i| i.faixa).unwrap_or("und").into(), titulo: orig.map(|i| i.nome).unwrap_or("Original").into() });
                let o = s.pasta.join(format!("{nome} - multi.{ext}"));
                midia::junta_faixas(imagem.as_deref().unwrap_or(&p.info.caminho), &faixas, &o, 320)?;
                faixas.iter().for_each(|f| { let _ = std::fs::remove_file(&f.arquivo); });
                saidas.push(o);
            }
            Ok(())
        })();
        if let Some(i) = imagem {
            let _ = std::fs::remove_file(i);
        }
        r?;
    }
    if erros.is_empty() { Ok(()) } else { Err(anyhow!("dub_parcial: {}", erros.join("; "))) }
}

fn nome_ingles(c: &str) -> &'static str {
    match c.get(..2).unwrap_or("pt") {
        "en" => "English", "es" => "Spanish", "fr" => "French", "de" => "German", "it" => "Italian", "hi" => "Hindi", "zh" => "Chinese", "ja" => "Japanese", "ko" => "Korean", "ru" => "Russian", "id" => "Indonesian", "ms" => "Malay", "tr" => "Turkish", "ar" => "Arabic", "pl" => "Polish", "nl" => "Dutch", "uk" => "Ukrainian", "vi" => "Vietnamese",
        _ => "Brazilian Portuguese",
    }
}
