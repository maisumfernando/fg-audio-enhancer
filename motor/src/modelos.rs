//! Central de modelos: catálogo que se atualiza pela internet, download com conferência e busca de modelos novos.
//! Só entram formatos que guardam números (ONNX, GGUF, GGML); nada que possa executar código.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::time::Duration;

pub const CATALOGO_URL: &str = "https://raw.githubusercontent.com/maisumfernando/fg-audio-enhancer/main/modelos/catalogo.json";
const EMBUTIDO: &str = include_str!("../../modelos/catalogo.json");
/// Versão dos adaptadores deste programa: o catálogo só oferece o que ele sabe usar.
pub const ADAPTADOR: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Funcao {
    Tratamento,
    Transcricao,
    Traducao,
    Voz,
    /// programas auxiliares que fazem os modelos funcionar
    Motor,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Arquivo {
    pub nome: String,
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    /// "zip" quando precisa abrir depois de baixar
    #[serde(default)]
    pub abre: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Modelo {
    pub id: String,
    pub funcao: Funcao,
    pub nome: String,
    #[serde(default)]
    pub resumo: String,
    pub autor: String,
    pub licenca: String,
    pub comercial: bool,
    pub pagina: String,
    pub arquivos: Vec<Arquivo>,
    /// quem sabe usar: "fg-1", "parakeet", "whisper", "gguf", "zonos", "llama-server"...
    pub adaptador: String,
    #[serde(default = "um")]
    pub exige: u32,
    /// baixado sozinho no primeiro uso
    #[serde(default)]
    pub essencial: bool,
    #[serde(default)]
    pub padrao: bool,
    #[serde(default)]
    pub precisa: Vec<String>,
    /// versão anterior que este modelo substitui
    #[serde(default)]
    pub substitui: Vec<String>,
    #[serde(default)]
    pub idiomas: Vec<String>,
    /// veio da busca da pessoa, não do catálogo
    #[serde(default)]
    pub proprio: bool,
}
fn um() -> u32 {
    1
}
impl Modelo {
    pub fn bytes(&self) -> u64 {
        self.arquivos.iter().map(|a| a.bytes).sum()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Catalogo {
    pub versao: u32,
    pub itens: Vec<Modelo>,
}

pub struct Central {
    pub dir: PathBuf,
}

fn cliente(t: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(20))).timeout_recv_response(Some(Duration::from_secs(t))).timeout_recv_body(None).user_agent("FG-Estudio-de-Audio/1.0").http_status_as_error(true).build().new_agent()
}

/// Nome de pasta seguro a partir de um texto qualquer.
fn limpo(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' }).collect::<String>().trim_matches(['.', '-']).chars().take(90).collect()
}

/// Só estes endereços: as fontes oficiais dos modelos e o repositório do programa.
fn permitido(url: &str) -> bool {
    ["https://huggingface.co/", "https://github.com/", "https://raw.githubusercontent.com/"].iter().any(|p| url.starts_with(p))
}

impl Central {
    pub fn nova(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }
    pub fn catalogo(&self) -> Catalogo {
        let ler = |s: &str| serde_json::from_str::<Catalogo>(s).ok();
        let emb = ler(EMBUTIDO).unwrap_or_default();
        let mut c = match std::fs::read_to_string(self.dir.join("catalogo.json")).ok().and_then(|s| ler(&s)) {
            Some(b) if b.versao >= emb.versao => b,
            _ => emb,
        };
        c.itens.retain(|m| m.exige <= ADAPTADOR && m.arquivos.iter().all(|a| permitido(&a.url)));
        c.itens.extend(self.proprios());
        c
    }
    fn proprios(&self) -> Vec<Modelo> {
        std::fs::read_to_string(self.dir.join("proprios.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    fn grava_proprios(&self, v: &[Modelo]) -> Result<()> {
        Ok(std::fs::write(self.dir.join("proprios.json"), serde_json::to_vec_pretty(v)?)?)
    }
    /// Busca a versão nova do catálogo. Sem internet, continua com a que já tem.
    pub fn atualiza_catalogo(&self) -> Result<u32> {
        let s = cliente(20).get(CATALOGO_URL).call()?.body_mut().with_config().limit(4 << 20).read_to_string()?;
        let c: Catalogo = serde_json::from_str(&s).context("catalogo_invalido")?;
        std::fs::write(self.dir.join("catalogo.json"), s)?;
        Ok(c.versao)
    }
    pub fn pasta(&self, m: &Modelo) -> PathBuf {
        self.dir.join(limpo(&m.id))
    }
    pub fn pronto(&self, m: &Modelo) -> bool {
        let d = self.pasta(m);
        d.join("ok").exists() && m.arquivos.iter().all(|a| !a.abre.is_empty() || std::fs::metadata(d.join(&a.nome)).map(|x| a.bytes == 0 || x.len() == a.bytes).unwrap_or(false))
    }
    pub fn acha(&self, id: &str) -> Option<Modelo> {
        self.catalogo().itens.into_iter().find(|m| m.id == id)
    }
    pub fn apaga(&self, id: &str) -> Result<()> {
        if let Some(m) = self.acha(id) {
            let d = self.pasta(&m);
            if d.exists() {
                std::fs::remove_dir_all(d)?;
            }
            if m.proprio {
                let mut v = self.proprios();
                v.retain(|x| x.id != id);
                self.grava_proprios(&v)?;
            }
        }
        Ok(())
    }

    /// Baixa o que falta. Continua de onde parou se a internet cair e só aceita o arquivo se a conferência bater.
    pub fn baixa(&self, m: &Modelo, cancela: &AtomicBool, mut prog: impl FnMut(u64, u64)) -> Result<()> {
        let d = self.pasta(m);
        std::fs::create_dir_all(&d)?;
        let tot = m.bytes();
        let mut feito = 0u64;
        for a in &m.arquivos {
            if !permitido(&a.url) {
                bail!("endereco_nao_permitido");
            }
            let nome = limpo(&a.nome);
            let fim = d.join(&nome);
            let marca = d.join(format!("{nome}.ok"));
            if marca.exists() && (fim.exists() || !a.abre.is_empty()) {
                feito += a.bytes;
                prog(feito, tot);
                continue;
            }
            let par = d.join(format!("{nome}.parcial"));
            let mut tent = 0;
            loop {
                match self.puxa(a, &par, cancela, |x| prog(feito + x, tot)) {
                    Ok(()) => break,
                    Err(e) if cancela.load(Relaxed) || tent >= 6 || e.to_string().starts_with("conferencia") => return Err(e),
                    Err(_) => {
                        tent += 1;
                        for _ in 0..(tent * 20) {
                            if cancela.load(Relaxed) {
                                bail!("cancelado");
                            }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                    }
                }
            }
            if a.abre == "zip" {
                abre_zip(&par, &d)?;
                let _ = std::fs::remove_file(&par);
            } else {
                let _ = std::fs::remove_file(&fim);
                std::fs::rename(&par, &fim)?;
            }
            std::fs::write(marca, a.sha256.as_bytes())?;
            feito += a.bytes;
            prog(feito, tot);
        }
        std::fs::write(d.join("ficha.json"), serde_json::to_vec_pretty(m)?)?;
        std::fs::write(d.join("ok"), b"1")?;
        // a versão antiga sai só depois que a nova está inteira
        for v in &m.substitui {
            let _ = std::fs::remove_dir_all(self.dir.join(limpo(v)));
        }
        Ok(())
    }

    fn puxa(&self, a: &Arquivo, par: &Path, cancela: &AtomicBool, mut prog: impl FnMut(u64)) -> Result<()> {
        let mut tem = std::fs::metadata(par).map(|m| m.len()).unwrap_or(0);
        if a.bytes > 0 && tem > a.bytes {
            let _ = std::fs::remove_file(par);
            tem = 0;
        }
        if a.bytes == 0 || tem < a.bytes {
            let mut r = cliente(60).get(&a.url);
            if tem > 0 {
                r = r.header("Range", format!("bytes={tem}-"));
            }
            let mut r = r.call().context("sem_internet")?;
            let parcial = r.status().as_u16() == 206;
            let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(par)?;
            if !parcial {
                tem = 0;
                f.set_len(0)?;
            }
            f.seek(SeekFrom::Start(tem))?;
            let mut s = r.body_mut().as_reader();
            let mut b = vec![0u8; 1 << 18];
            loop {
                if cancela.load(Relaxed) {
                    bail!("cancelado");
                }
                let n = s.read(&mut b).context("sem_internet")?;
                if n == 0 {
                    break;
                }
                f.write_all(&b[..n]).context("sem_espaco")?;
                tem += n as u64;
                if a.bytes > 0 && tem > a.bytes {
                    break;
                }
                prog(tem);
            }
            f.flush()?;
            if a.bytes > 0 && tem < a.bytes {
                bail!("sem_internet");
            }
        }
        if !a.sha256.is_empty() && sha256(par)? != a.sha256 {
            let _ = std::fs::remove_file(par);
            bail!("conferencia: {}", a.nome);
        }
        Ok(())
    }

    /// Procura modelos no Hugging Face. Só devolve o que este programa consegue usar na função pedida.
    pub fn busca(&self, q: &str, f: Funcao) -> Result<Vec<Achado>> {
        let mut u = format!("https://huggingface.co/api/models?limit={}&full=true&sort=downloads&direction=-1&search={}", if f == Funcao::Transcricao { 100 } else { 60 }, codifica(q));
        match f {
            Funcao::Traducao => u += "&filter=gguf",
            Funcao::Transcricao => u += "&pipeline_tag=automatic-speech-recognition",
            Funcao::Tratamento => u += "&filter=onnx&pipeline_tag=audio-to-audio",
            Funcao::Voz => u += "&filter=gguf&pipeline_tag=text-to-speech",
            Funcao::Motor => return Ok(vec![]),
        }
        let s = cliente(25).get(&u).call().context("sem_internet")?.body_mut().with_config().limit(48 << 20).read_to_string()?;
        let v: Vec<serde_json::Value> = serde_json::from_str(&s)?;
        Ok(v.into_iter()
            .filter(|m| m["gated"].as_bool() != Some(true) && !m["gated"].is_string())
            // só o que tem um arquivo que o programa sabe abrir
            .filter(|m| m["siblings"].as_array().map(|a| a.iter().any(|x| x["rfilename"].as_str().map(|n| serve(n, f)).unwrap_or(false))).unwrap_or(false))
            .map(|m| {
                let tags: Vec<&str> = m["tags"].as_array().map(|t| t.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                let lic = tags.iter().find_map(|t| t.strip_prefix("license:")).unwrap_or("").to_string();
                Achado { repo: m["id"].as_str().unwrap_or("").into(), comercial: licenca_comercial(&lic), licenca: lic, baixados: m["downloads"].as_u64().unwrap_or(0), atualizado: m["lastModified"].as_str().or(m["createdAt"].as_str()).unwrap_or("").chars().take(10).collect() }
            })
            .filter(|a| !a.repo.is_empty())
            .collect())
    }

    /// Arquivos de um repositório que servem para a função.
    pub fn arquivos_de(&self, repo: &str, f: Funcao) -> Result<Vec<Arquivo>> {
        if !repo.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.')) || repo.matches('/').count() != 1 {
            bail!("repositorio_invalido");
        }
        let s = cliente(25).get(format!("https://huggingface.co/api/models/{repo}?blobs=true")).call().context("sem_internet")?.body_mut().with_config().limit(32 << 20).read_to_string()?;
        let j: serde_json::Value = serde_json::from_str(&s)?;
        let rev = j["sha"].as_str().unwrap_or("main");
        let mut v: Vec<Arquivo> = j["siblings"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| {
                        let n = x["rfilename"].as_str()?;
                        serve(n, f).then(|| Arquivo { nome: n.rsplit('/').next().unwrap_or(n).into(), url: format!("https://huggingface.co/{repo}/resolve/{rev}/{}", n.split('/').map(codifica).collect::<Vec<_>>().join("/")), sha256: x["lfs"]["sha256"].as_str().unwrap_or("").into(), bytes: x["size"].as_u64().unwrap_or(0), abre: String::new() })
                    })
                    // sem conferência publicada, não baixa
                    .filter(|a| a.sha256.len() == 64)
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by_key(|a| a.bytes);
        Ok(v)
    }
    pub fn registra(&self, repo: &str, licenca: &str, f: Funcao, a: Arquivo) -> Result<Modelo> {
        let m = Modelo {
            id: limpo(&format!("{}-{}", repo.replace('/', "-"), a.nome)),
            funcao: f,
            nome: a.nome.trim_end_matches(".gguf").trim_end_matches(".bin").trim_end_matches(".onnx").into(),
            resumo: String::new(),
            autor: repo.split('/').next().unwrap_or("").into(),
            licenca: licenca.into(),
            comercial: licenca_comercial(licenca) == Some(true),
            pagina: format!("https://huggingface.co/{repo}"),
            arquivos: vec![a],
            adaptador: match f { Funcao::Traducao => "gguf", Funcao::Transcricao => "whisper", Funcao::Tratamento => "onda", Funcao::Voz => "zonos", Funcao::Motor => "" }.into(),
            exige: 1,
            essencial: false,
            padrao: false,
            precisa: match f { Funcao::Traducao => vec!["motor-traducao".into()], Funcao::Transcricao => vec!["motor-whisper".into()], Funcao::Voz => vec!["motor-voz".into()], _ => vec![] },
            substitui: vec![],
            idiomas: vec![],
            proprio: true,
        };
        let mut v = self.proprios();
        v.retain(|x| x.id != m.id);
        v.push(m.clone());
        self.grava_proprios(&v)?;
        Ok(m)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Achado {
    pub repo: String,
    pub licenca: String,
    /// Some(false) = proíbe; None = não dá para saber
    pub comercial: Option<bool>,
    pub baixados: u64,
    pub atualizado: String,
}
/// O que a licença diz sobre uso comercial.
/// O nome do arquivo diz se o programa consegue usá-lo nessa função.
fn serve(nome: &str, f: Funcao) -> bool {
    let l = nome.to_lowercase();
    match f {
        Funcao::Traducao => l.ends_with(".gguf") && !l.contains("mmproj") && !l.contains("-of-0"),
        Funcao::Transcricao => l.ends_with(".bin") && l.contains("ggml") && !l.contains("vad"),
        Funcao::Tratamento => l.ends_with(".onnx"),
        Funcao::Voz => l.ends_with(".gguf"),
        Funcao::Motor => false,
    }
}

pub fn licenca_comercial(l: &str) -> Option<bool> {
    let l = l.to_lowercase().replace(' ', "-");
    if l.contains("-nc") || l.contains("noncommercial") || l.contains("non-commercial") || l.contains("research") || l == "cc-by-nc-4.0" {
        return Some(false);
    }
    let livres = ["mit", "apache-2.0", "bsd", "bsd-2-clause", "bsd-3-clause", "cc-by-4.0", "cc-by-3.0", "cc0-1.0", "cc-by-sa-4.0", "cc-by-sa-3.0", "unlicense", "isc", "openrail", "openrail++", "creativeml-openrail-m", "bigscience-openrail-m", "gpl-3.0", "lgpl-3.0", "mpl-2.0", "zlib", "openmdw-1.0", "openmdw-1.1"];
    if livres.contains(&l.as_str()) { Some(true) } else { None }
}

fn codifica(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn sha256(p: &Path) -> Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut b = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn abre_zip(z: &Path, d: &Path) -> Result<()> {
    let mut a = zip::ZipArchive::new(std::fs::File::open(z)?)?;
    for i in 0..a.len() {
        let mut e = a.by_index(i)?;
        // caminhos que tentam sair da pasta são ignorados
        let Some(n) = e.enclosed_name() else { continue };
        let p = d.join(n);
        if e.is_dir() {
            std::fs::create_dir_all(&p)?;
            continue;
        }
        if let Some(x) = p.parent() {
            std::fs::create_dir_all(x)?;
        }
        std::io::copy(&mut e, &mut std::fs::File::create(&p)?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn catalogo_embutido_valido() {
        let c: Catalogo = serde_json::from_str(EMBUTIDO).unwrap();
        for m in &c.itens {
            assert!(m.comercial, "{} não permite uso comercial", m.id);
            assert_eq!(licenca_comercial(&m.licenca), Some(true), "{}: {}", m.id, m.licenca);
            assert!(m.arquivos.iter().all(|a| permitido(&a.url) && (a.sha256.len() == 64) && a.bytes > 0), "{}", m.id);
            assert!(m.precisa.iter().all(|p| c.itens.iter().any(|x| &x.id == p)), "{}", m.id);
        }
    }
    #[test]
    fn licencas() {
        assert_eq!(licenca_comercial("cc-by-nc-4.0"), Some(false));
        assert_eq!(licenca_comercial("apache-2.0"), Some(true));
        assert_eq!(licenca_comercial("other"), None);
        assert!(!permitido("http://huggingface.co/x") && !permitido("https://exemplo.com/a.onnx"));
        assert_eq!(limpo("../../x y"), "x-y");
    }
}
