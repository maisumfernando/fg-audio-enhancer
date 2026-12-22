#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! FG Estúdio de Áudio: a janela conversa com o motor por estes comandos.
mod sistema;
mod tarefas;
mod toca;

use anyhow::{anyhow, Result};
use fg_motor::cadeia::{Ajustes, Zona};
use fg_motor::cortes::{self, Item, Regras};
use fg_motor::dublagem::IDIOMAS;
use fg_motor::fala;
use fg_motor::midia;
use fg_motor::modelos::{Central, Funcao};
use fg_motor::projeto::*;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::sync::Arc;
use tarefas::*;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub idioma: String,
    pub tema: String,
    pub pasta_saida: String,
    pub limite_gb: u32,
    pub usar_placa: bool,
    pub volume: f32,
    pub ajustes: Ajustes,
    pub regras: Regras,
    pub transcricao: String,
    pub traducao: String,
    pub voz: String,
    pub exportacao: Value,
    pub dub_idiomas: Vec<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self { idioma: String::new(), tema: "escuro".into(), pasta_saida: String::new(), limite_gb: 20, usar_placa: true, volume: 1.0, ajustes: Default::default(), regras: Default::default(), transcricao: "transcricao-parakeet".into(), traducao: "traducao-gemma4-e4b".into(), voz: "voz-zonos3-mini".into(), exportacao: Value::Null, dub_idiomas: vec![] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Fila,
    Tratando,
    Pronto,
    Erro,
}
pub struct Arq {
    pub id: u32,
    pub caminho: PathBuf,
    pub estado: Estado,
    pub erro: String,
    pub proj: Option<Arc<Projeto>>,
}

pub struct App {
    pub trabalho: PathBuf,
    pub cfg_arq: PathBuf,
    pub cfg: Mutex<Config>,
    pub central: Central,
    pub arqs: Mutex<Vec<Arq>>,
    pub atual: Mutex<Option<u32>>,
    pub toca: toca::Tocador,
    pub fila: Fila,
    prox: AtomicU32,
}
type Ap<'a> = State<'a, Arc<App>>;
type R<T> = std::result::Result<T, String>;
fn e(x: anyhow::Error) -> String {
    format!("{x:#}")
}

impl App {
    pub fn proj(&self, id: u32) -> Result<Arc<Projeto>> {
        self.arqs.lock().iter().find(|a| a.id == id).and_then(|a| a.proj.clone()).ok_or_else(|| anyhow!("projeto_fechado"))
    }
    fn lista(&self) -> Value {
        json!(self.arqs.lock().iter().map(|a| json!({"id": a.id, "nome": a.caminho.file_name().map(|n| n.to_string_lossy().into_owned()), "caminho": a.caminho, "estado": a.estado, "erro": a.erro, "video": a.proj.as_ref().map(|p| p.info.video.is_some()), "duracao": a.proj.as_ref().map(|p| p.duracao())})).collect::<Vec<_>>())
    }
    pub fn avisa_lista(&self, h: &AppHandle) {
        let _ = h.emit("lista", self.lista());
    }
    fn salva_cfg(&self) {
        if let Ok(b) = serde_json::to_vec_pretty(&*self.cfg.lock()) {
            let _ = std::fs::write(&self.cfg_arq, b);
        }
    }
    fn padrao(&self) -> Edicao {
        let c = self.cfg.lock();
        Edicao { ajustes: c.ajustes.clone(), regras: c.regras.clone(), ..Default::default() }
    }
}

const EXT: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v", "mts", "m2ts", "ts", "mpg", "mpeg", "wmv", "flv", "3gp", "mxf", "ogv", "vob", "mp3", "wav", "flac", "m4a", "aac", "ogg", "opus", "wma", "aif", "aiff", "amr", "caf", "ac3", "mka", "mp2", "oga", "wv", "ape"];

#[tauri::command]
fn inicio(ap: Ap) -> Value {
    json!({ "config": *ap.cfg.lock(), "lista": ap.lista(), "versao": env!("CARGO_PKG_VERSION"), "extensoes": EXT, "idioma_sistema": sistema::idioma(),
        "dub_idiomas": IDIOMAS.iter().map(|i| json!({"cod": i.cod, "nome": i.nome})).collect::<Vec<_>>() })
}

#[tauri::command]
fn config(ap: Ap, nova: Config) {
    ap.toca.volume.store(nova.volume.clamp(0.0, 1.5).to_bits(), Relaxed);
    *ap.cfg.lock() = nova;
    ap.salva_cfg();
}

pub fn adiciona_arqs(ap: &Arc<App>, h: &AppHandle, caminhos: Vec<PathBuf>) -> Vec<u32> {
    let mut novos = vec![];
    let mut fila: Vec<PathBuf> = caminhos;
    let mut v = vec![];
    while let Some(p) = fila.pop() {
        if p.is_dir() {
            if let Ok(d) = std::fs::read_dir(&p) {
                fila.extend(d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()));
            }
        } else if p.extension().map(|x| EXT.contains(&x.to_string_lossy().to_lowercase().as_str())).unwrap_or(false) {
            v.push(p);
        }
    }
    v.sort();
    for p in v {
        if let Some(a) = ap.arqs.lock().iter().find(|a| a.caminho == p && a.estado != Estado::Erro) {
            novos.push(a.id);
            continue;
        }
        ap.arqs.lock().retain(|a| a.caminho != p);
        let id = ap.prox.fetch_add(1, Relaxed) + 1;
        ap.arqs.lock().push(Arq { id, caminho: p, estado: Estado::Fila, erro: String::new(), proj: None });
        novos.push(id);
        ap.fila.poe(h, ap, Tarefa::Trata { arq: id });
    }
    ap.avisa_lista(h);
    novos
}

#[tauri::command]
fn adiciona(ap: Ap, h: AppHandle, caminhos: Vec<PathBuf>) -> Vec<u32> {
    adiciona_arqs(&ap, &h, caminhos)
}
#[tauri::command]
fn remove(ap: Ap, h: AppHandle, id: u32) {
    ap.fila.cancela_arquivo(&h, id);
    if *ap.atual.lock() == Some(id) {
        ap.toca.abre(None);
        *ap.atual.lock() = None;
    }
    ap.arqs.lock().retain(|a| a.id != id);
    ap.avisa_lista(&h);
}

fn visao(p: &Projeto) -> Value {
    json!({ "info": p.info, "diag": p.diag, "eventos": p.eventos, "edicao": p.edicao(), "cortes": p.cortes(), "duracao": p.duracao(), "canais": p.canais(),
        "dublagens": p.dublagens().iter().map(resumo_dub).collect::<Vec<_>>() })
}
fn resumo_dub(d: &DubProjeto) -> Value {
    json!({ "idioma": d.dub.idioma, "traduzida": d.dub.traduzida, "falada": d.dub.falada, "linhas": d.dub.linhas, "duracao": d.dub.duracao })
}

#[tauri::command]
fn abre(ap: Ap, h: AppHandle, id: u32) -> R<Value> {
    let p = ap.proj(id).map_err(e)?;
    if *ap.atual.lock() != Some(id) {
        *ap.atual.lock() = Some(id);
        ap.toca.abre(Some(p.clone()));
    }
    // a janela só enxerga os arquivos que a pessoa abriu
    let _ = h.asset_protocol_scope().allow_file(&p.info.caminho);
    Ok(visao(&p))
}

#[tauri::command(async)]
fn onda(ap: Ap, id: u32, qual: String, de: f64, ate: f64, colunas: usize) -> R<tauri::ipc::Response> {
    let v = ap.proj(id).map_err(e)?.onda(&qual, de, ate, colunas.min(8000));
    Ok(tauri::ipc::Response::new(v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()))
}

#[tauri::command]
fn ajusta(ap: Ap, id: u32, ajustes: Ajustes, zonas: Vec<Zona>) -> R<Value> {
    let p = ap.proj(id).map_err(e)?;
    p.edita(|x| {
        x.ajustes = ajustes;
        x.zonas = zonas;
    });
    p.recalcula_cortes();
    Ok(json!(p.cortes()))
}
#[tauri::command]
fn partes(ap: Ap, id: u32, partes: Vec<Parte>) -> R<()> {
    ap.proj(id).map_err(e)?.edita(|x| x.partes = partes);
    Ok(())
}
#[tauri::command(async)]
fn sugere(ap: Ap, id: u32, regras: Regras) -> R<Value> {
    let p = ap.proj(id).map_err(e)?;
    let ed = p.edicao();
    let mut v = cortes::sugere(p.camada("estudio"), &ed.palavras, &regras);
    // o que a pessoa já decidiu à mão continua valendo
    let manual: Vec<Item> = ed.itens.iter().filter(|i| i.motivo == cortes::Motivo::Manual).cloned().collect();
    for x in v.iter_mut() {
        if let Some(a) = ed.itens.iter().find(|a| a.motivo == x.motivo && (a.ini - x.ini).abs() < 0.05 && (a.fim - x.fim).abs() < 0.05) {
            x.ativo = a.ativo;
        }
    }
    let n = v.iter().map(|i| i.id).max().unwrap_or(0);
    v.extend(manual.into_iter().enumerate().map(|(k, mut i)| { i.id = n + 1 + k as u32; i }));
    p.edita(|x| {
        x.itens = v;
        x.regras = regras;
    });
    p.recalcula_cortes();
    Ok(json!({ "itens": p.edicao().itens, "cortes": p.cortes() }))
}
#[tauri::command]
fn itens(ap: Ap, id: u32, itens: Vec<Item>) -> R<Value> {
    let p = ap.proj(id).map_err(e)?;
    p.edita(|x| x.itens = itens);
    p.recalcula_cortes();
    Ok(json!(p.cortes()))
}
#[tauri::command]
fn palavras(ap: Ap, id: u32, palavras: Vec<fala::Palavra>) -> R<()> {
    ap.proj(id).map_err(e)?.edita(|x| x.palavras = palavras);
    Ok(())
}
#[tauri::command(async)]
fn previa_corte(ap: Ap, id: u32, de: f64, ate: f64, cortes: bool) -> R<PreviaCorte> {
    ap.proj(id).map_err(e)?.previa_corte(de, ate, cortes).map_err(e)
}

// ---------------------------------------------------------------- reprodução
#[tauri::command]
fn toca(ap: Ap, liga: bool) {
    if liga && ap.toca.fim.load(Relaxed) {
        ap.toca.vai(0.0);
    }
    ap.toca.tocando.store(liga, Relaxed);
}
#[tauri::command]
fn vai(ap: Ap, s: f64) {
    ap.toca.vai(s);
}
#[tauri::command]
fn ouve_original(ap: Ap, sim: bool) {
    ap.toca.original.store(sim, Relaxed);
}
#[tauri::command]
fn pula_cortes(ap: Ap, sim: bool) {
    ap.toca.pular.store(sim, Relaxed);
}
#[tauri::command]
fn volume(ap: Ap, v: f32) {
    ap.toca.volume.store(v.clamp(0.0, 1.5).to_bits(), Relaxed);
}
#[tauri::command]
fn laco(ap: Ap, trecho: Option<(f64, f64)>) {
    *ap.toca.laco.lock() = trecho.map(|t| ((t.0 * 48000.0) as u64, (t.1 * 48000.0) as u64));
}

// ---------------------------------------------------------------- tarefas
#[tauri::command]
fn tarefa(ap: Ap, h: AppHandle, t: Tarefa) -> u32 {
    ap.fila.poe(&h, &ap, t)
}
#[tauri::command]
fn cancela(ap: Ap, h: AppHandle, id: u32) {
    ap.fila.cancela(&h, id);
}
#[tauri::command]
fn lista_tarefas(ap: Ap) -> Value {
    ap.fila.visao()
}
#[tauri::command]
fn dub_texto(ap: Ap, id: u32, idioma: String, linha: usize, txt: String) -> R<Value> {
    let p = ap.proj(id).map_err(e)?;
    let mut d = p.dublagem(&idioma).ok_or("dublagem_ausente")?;
    if let Some(l) = d.dub.linhas.get_mut(linha) {
        if l.txt != txt {
            l.txt = txt;
            l.audio.clear();
            l.aviso.clear();
            d.dub.falada = false;
        }
    }
    p.salva_dublagem(&d).map_err(e)?;
    Ok(resumo_dub(&d))
}
/// WAV de uma linha dublada, para ouvir na hora.
#[tauri::command(async)]
fn dub_ouve(ap: Ap, id: u32, idioma: String, linha: usize) -> R<tauri::ipc::Response> {
    let p = ap.proj(id).map_err(e)?;
    let d = p.dublagem(&idioma).ok_or("dublagem_ausente")?;
    let l = d.dub.linhas.get(linha).ok_or("linha")?;
    let b = std::fs::read(p.pasta_dub(&idioma).join(&l.audio)).map_err(|x| x.to_string())?;
    let x: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    Ok(tauri::ipc::Response::new(fg_motor::dublagem::wav16(&x, 48000)))
}
#[tauri::command]
fn dub_apaga(ap: Ap, id: u32, idioma: String) -> R<()> {
    let p = ap.proj(id).map_err(e)?;
    let _ = std::fs::remove_dir_all(p.pasta_dub(&idioma));
    Ok(())
}

// ---------------------------------------------------------------- textos
#[tauri::command]
fn texto_exporta(ap: Ap, id: u32, destino: PathBuf, tipo: String, cortes: bool) -> R<()> {
    let p = ap.proj(id).map_err(e)?;
    let ed = p.edicao();
    let mut v = ed.palavras.clone();
    if cortes {
        // legenda no tempo do vídeo já cortado
        let c = p.cortes();
        let iv = cortes::restante(&c, 0.0, p.duracao());
        v = v.into_iter().filter_map(|w| { let m = (w.ini + w.fim) / 2.0; let q = fg_motor::dublagem::mapeia(&iv, m)?; Some(fala::Palavra { ini: (q - (m - w.ini)).max(0.0), fim: q + w.fim - m, ..w }) }).collect();
    }
    let f = fala::frases(&v, 6.0, 84, 0.7);
    let s = match tipo.as_str() { "srt" => format!("\u{feff}{}", fala::srt(&f)), "vtt" => fala::vtt(&f), _ => fala::texto(&v) };
    std::fs::write(destino, s).map_err(|x| x.to_string())
}

// ---------------------------------------------------------------- modelos
#[tauri::command(async)]
fn modelos(ap: Ap, atualiza: bool) -> Value {
    let erro = if atualiza { ap.central.atualiza_catalogo().err().map(|x| format!("{x:#}")) } else { None };
    let c = ap.central.catalogo();
    json!({ "versao": c.versao, "erro": erro, "itens": c.itens.iter().map(|m| { let mut j = json!(m); j["pronto"] = json!(ap.central.pronto(m)); j["bytes"] = json!(m.bytes()); j }).collect::<Vec<_>>() })
}
#[tauri::command(async)]
fn modelo_busca(ap: Ap, q: String, funcao: Funcao) -> R<Value> {
    ap.central.busca(&q, funcao).map(|v| json!(v)).map_err(e)
}
#[tauri::command(async)]
fn modelo_arquivos(ap: Ap, repo: String, funcao: Funcao) -> R<Value> {
    ap.central.arquivos_de(&repo, funcao).map(|v| json!(v)).map_err(e)
}
#[tauri::command]
fn modelo_registra(ap: Ap, h: AppHandle, repo: String, licenca: String, funcao: Funcao, arquivo: fg_motor::modelos::Arquivo) -> R<String> {
    let m = ap.central.registra(&repo, &licenca, funcao, arquivo).map_err(e)?;
    ap.fila.poe(&h, &ap, Tarefa::Baixa { modelo: m.id.clone() });
    Ok(m.id)
}
#[tauri::command(async)]
fn modelo_apaga(ap: Ap, id: String) -> R<()> {
    ap.central.apaga(&id).map_err(e)
}

#[tauri::command(async)]
fn miniatura(ap: Ap, id: u32, t: f64) -> R<tauri::ipc::Response> {
    let p = ap.proj(id).map_err(e)?;
    midia::miniatura(&p.info.caminho, t, 960).map(tauri::ipc::Response::new).map_err(e)
}
#[tauri::command]
fn pasta_padrao(ap: Ap, id: u32) -> R<String> {
    let s = ap.cfg.lock().pasta_saida.clone();
    if !s.is_empty() && Path::new(&s).is_dir() {
        return Ok(s);
    }
    let p = ap.arqs.lock().iter().find(|a| a.id == id).and_then(|a| a.caminho.parent().map(|p| p.to_string_lossy().into_owned())).unwrap_or_default();
    Ok(p)
}
#[tauri::command(async)]
fn espaco(ap: Ap) -> Value {
    let t = |p: &Path| -> u64 {
        fn s(p: &Path) -> u64 {
            std::fs::read_dir(p).map(|d| d.filter_map(|e| e.ok()).map(|e| if e.path().is_dir() { s(&e.path()) } else { e.metadata().map(|m| m.len()).unwrap_or(0) }).sum()).unwrap_or(0)
        }
        s(p)
    };
    json!({ "trabalho": t(&ap.trabalho), "modelos": t(&ap.central.dir), "pasta_modelos": ap.central.dir })
}
#[tauri::command(async)]
fn limpa_trabalho_agora(ap: Ap) {
    let abertos: Vec<PathBuf> = ap.arqs.lock().iter().filter_map(|a| a.proj.as_ref().map(|p| p.dir.clone())).collect();
    limpa_trabalho(&ap.trabalho, 0, &abertos);
}
#[tauri::command]
fn mostra_janela(h: AppHandle) {
    if let Some(w) = h.get_webview_window("main") {
        // em tela menor que a janela, abre maximizada em vez de sair pelas bordas
        if let (Ok(Some(m)), Ok(t)) = (w.current_monitor(), w.outer_size()) {
            let barra = (56.0 * m.scale_factor()) as u32;
            if t.width > m.size().width || t.height + barra > m.size().height {
                let _ = w.maximize();
            }
        }
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn main() {
    let b = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|h, args, _| {
            // abrir outro arquivo pelo Windows usa a janela que já está aberta
            let v: Vec<PathBuf> = args.iter().skip(1).map(PathBuf::from).filter(|p| p.is_file()).collect();
            let ap = h.state::<Arc<App>>().inner().clone();
            if !v.is_empty() {
                adiciona_arqs(&ap, h, v);
            }
            if let Some(w) = h.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|a| {
            let d = std::env::var("FG_DADOS").map(PathBuf::from).or_else(|_| a.path().app_local_data_dir())?;
            std::fs::create_dir_all(&d)?;
            let cfg_arq = d.join("config.json");
            let cfg: Config = std::fs::read(&cfg_arq).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            let trabalho = d.join("trabalho");
            std::fs::create_dir_all(&trabalho)?;
            let lim = cfg.limite_gb.max(2) as u64 * 1_000_000_000;
            let t2 = trabalho.clone();
            std::thread::spawn(move || limpa_trabalho(&t2, lim, &[]));
            let ap = Arc::new(App { central: Central::nova(std::env::var("FG_MODELOS").map(PathBuf::from).unwrap_or_else(|_| d.join("modelos"))), trabalho, cfg_arq, arqs: Default::default(), atual: Default::default(), toca: toca::Tocador::novo(), fila: Fila::nova(), prox: AtomicU32::new(0), cfg: Mutex::new(cfg) });
            ap.toca.volume.store(ap.cfg.lock().volume.to_bits(), Relaxed);
            a.manage(ap.clone());
            ap.fila.inicia(a.handle().clone(), ap.clone());
            relogio(a.handle().clone(), ap.clone());
            let v: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).filter(|p| p.is_file()).collect();
            if !v.is_empty() {
                adiciona_arqs(&ap, a.handle(), v);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inicio, config, adiciona, remove, abre, onda, ajusta, partes, sugere, itens, palavras, previa_corte, toca, vai, ouve_original, pula_cortes, volume, laco, tarefa, cancela, lista_tarefas, dub_texto, dub_ouve, dub_apaga, texto_exporta,
            modelos, modelo_busca, modelo_arquivos, modelo_registra, modelo_apaga, miniatura, pasta_padrao, espaco, limpa_trabalho_agora, mostra_janela
        ]);
    if let Err(x) = b.run(tauri::generate_context!()) {
        sistema::mensagem("FG Estúdio de Áudio", &format!("Não foi possível abrir o programa.\n\n{x}"));
    }
}

/// Avisa a posição da reprodução e refaz a medição de volume quando os controles mudam.
fn relogio(h: AppHandle, ap: Arc<App>) {
    let (h2, ap2) = (h.clone(), ap.clone());
    std::thread::spawn(move || {
        let mut ult = (0u64, false);
        loop {
            std::thread::sleep(std::time::Duration::from_millis(33));
            let t = (ap2.toca.pos.load(Relaxed), ap2.toca.tocando.load(Relaxed));
            if t != ult || t.1 {
                ult = t;
                let _ = h2.emit("pos", json!([t.0 as f64 / 48000.0, t.1, f32::from_bits(ap2.toca.pico.load(Relaxed))]));
            }
        }
    });
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(120));
        let v: Vec<Arc<Projeto>> = ap.arqs.lock().iter().filter_map(|a| a.proj.clone()).collect();
        for p in v {
            if p.mudou.swap(false, AcqRel) {
                // espera a mão parar de mexer no controle
                std::thread::sleep(std::time::Duration::from_millis(130));
                if p.mudou.load(Acquire) {
                    continue;
                }
                let l = p.mede();
                p.salva();
                let _ = h.emit("volume", json!({ "lufs": l, "ganho": p.receita().2 }));
            }
        }
    });
}
