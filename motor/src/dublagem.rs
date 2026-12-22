//! Dublagem: traduz cada frase para caber no tempo dela, fala com o timbre da pessoa e encaixa no vídeo.
use crate::dsp::*;
use crate::fala::{frases, Palavra};
use crate::midia::comando;
use crate::servidor::Servidor;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::*};

pub struct Idioma {
    pub cod: &'static str,
    /// código do modelo de voz
    pub voz: &'static str,
    /// como o tradutor deve escrever
    pub estilo: &'static str,
    /// letras por segundo de uma narração natural
    pub cps: f32,
    /// ISO 639-2, para marcar a faixa no vídeo
    pub faixa: &'static str,
    /// a transcrição daqui consegue conferir a fala gerada
    pub confere: bool,
    pub nome: &'static str,
}
macro_rules! id {
    ($c:literal, $v:literal, $n:literal, $e:literal, $cps:literal, $f:literal, $k:literal) => {
        Idioma { cod: $c, voz: $v, nome: $n, estilo: $e, cps: $cps, faixa: $f, confere: $k }
    };
}
pub static IDIOMAS: &[Idioma] = &[
    id!("en-US", "en_us", "English (US)", "American English", 15.5, "eng", true),
    id!("en-GB", "en_gb", "English (UK)", "British English, with British spelling, vocabulary and idiom", 15.5, "eng", true),
    id!("es-419", "es", "Español (Latinoamérica)", "neutral Latin American Spanish that every Spanish-speaking country understands: address the viewer as 'tú' and the audience as 'ustedes', say 'celular', 'computadora', 'video', and avoid regional slang", 16.5, "spa", true),
    id!("fr-FR", "fr_fr", "Français", "French from France, addressing the viewer as 'vous'", 16.0, "fra", true),
    id!("de-DE", "de", "Deutsch", "German, addressing the viewer as 'du'", 15.5, "deu", true),
    id!("hi-IN", "hi", "हिन्दी", "everyday spoken Hindi in Devanagari script; common English tech words are fine, written in Devanagari", 12.5, "hin", false),
    id!("zh-CN", "cmn", "中文（普通话）", "Mandarin Chinese in simplified characters, natural spoken style", 4.8, "zho", false),
    id!("ja-JP", "ja", "日本語", "Japanese in polite spoken style (です・ます)", 7.5, "jpn", false),
    id!("id-ID", "id", "Bahasa Indonesia", "Indonesian, friendly but correct", 15.5, "ind", false),
    id!("ms-MY", "ms", "Bahasa Melayu", "standard Malaysian Malay, friendly but correct, without mixing English where a common Malay word exists", 15.5, "msa", false),
    id!("ko-KR", "ko", "한국어", "Korean in polite spoken style (해요체)", 7.0, "kor", false),
    id!("ar", "ar", "العربية", "Modern Standard Arabic in a simple spoken register", 13.0, "ara", false),
    id!("bn-BD", "bn", "বাংলা", "standard colloquial Bengali", 12.5, "ben", false),
    id!("ur-PK", "ur", "اردو", "everyday Urdu", 13.0, "urd", false),
    id!("ru-RU", "ru", "Русский", "Russian, addressing the viewer as 'вы'", 14.5, "rus", true),
    id!("it-IT", "it", "Italiano", "Italian, addressing the viewer as 'tu'", 15.5, "ita", true),
    id!("tr-TR", "tr", "Türkçe", "Turkish, addressing the viewer as 'siz'", 14.0, "tur", false),
    id!("vi-VN", "vi", "Tiếng Việt", "Vietnamese, friendly narration", 14.5, "vie", false),
    id!("th-TH", "th", "ไทย", "Thai, polite narration", 12.0, "tha", false),
    id!("tl-PH", "tl", "Filipino", "Filipino (Tagalog), natural spoken style", 14.5, "fil", false),
    id!("pl-PL", "pl", "Polski", "Polish", 14.5, "pol", true),
    id!("nl-NL", "nl", "Nederlands", "Dutch", 15.5, "nld", true),
    id!("ta-IN", "ta", "தமிழ்", "spoken Tamil", 12.0, "tam", false),
    id!("te-IN", "te", "తెలుగు", "spoken Telugu", 12.0, "tel", false),
    id!("pt-BR", "pt_br", "Português (Brasil)", "Brazilian Portuguese, addressing the viewer as 'você'", 15.5, "por", true),
];
impl Idioma {
    /// proteção do modelo contra pular ou inventar palavras; precisa das cabeças de alinhamento do idioma
    fn laci(&self) -> bool {
        LACI.read().contains(self.voz)
    }
}
static LACI: parking_lot::RwLock<std::collections::BTreeSet<&'static str>> = parking_lot::RwLock::new(std::collections::BTreeSet::new());
pub fn idioma(c: &str) -> Option<&'static Idioma> {
    IDIOMAS.iter().find(|i| i.cod == c)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Linha {
    /// tempo no vídeo final (já com os cortes)
    pub ini: f64,
    pub fim: f64,
    /// até quando esta fala pode ir sem atropelar a próxima
    pub ate: f64,
    pub orig: String,
    pub txt: String,
    #[serde(default)]
    pub dur: f64,
    /// quanto a fala foi acelerada no encaixe (1 = nada)
    #[serde(default)]
    pub ritmo: f32,
    #[serde(default)]
    pub audio: String,
    /// "curto", "corrido", "revisar" ou vazio
    #[serde(default)]
    pub aviso: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Dublagem {
    pub idioma: String,
    pub duracao: f64,
    pub linhas: Vec<Linha>,
    pub traduzida: bool,
    pub falada: bool,
}

/// Leva um instante do original para o vídeo final formado por `iv`.
pub fn mapeia(iv: &[(f64, f64)], t: f64) -> Option<f64> {
    let mut c = 0.0;
    for &(a, b) in iv {
        if t < a {
            return None;
        }
        if t <= b {
            return Some(c + t - a);
        }
        c += b - a;
    }
    None
}

/// Divide a fala em linhas de dublagem, no tempo do vídeo final.
pub fn linhas(pal: &[Palavra], iv: &[(f64, f64)]) -> Dublagem {
    let dur: f64 = iv.iter().map(|i| i.1 - i.0).sum();
    let p: Vec<Palavra> = pal
        .iter()
        .filter_map(|p| {
            let m = (p.ini + p.fim) / 2.0;
            let c = mapeia(iv, m)?;
            Some(Palavra { ini: (c - (m - p.ini)).max(0.0), fim: c + (p.fim - m), ..p.clone() })
        })
        .collect();
    let mut f = frases(&p, 11.0, 170, 0.9);
    // frases curtinhas grudadas na vizinha soam melhor juntas
    let mut i = 0;
    while i + 1 < f.len() {
        let (a, b) = (&f[i], &f[i + 1]);
        if (a.fim - a.ini < 1.3 || b.fim - b.ini < 1.0) && b.ini - a.fim < 0.35 && b.fim - a.ini < 9.0 {
            let b = f.remove(i + 1);
            f[i].txt = format!("{} {}", f[i].txt, b.txt);
            f[i].fim = b.fim;
        } else {
            i += 1;
        }
    }
    let n = f.len();
    let linhas = (0..n)
        .map(|i| {
            let prox = if i + 1 < n { f[i + 1].ini } else { dur };
            // pode avançar sobre a pausa seguinte, mas não a perder de vista
            let ate = (prox - 0.10).min(f[i].fim + 1.2).max(f[i].ini + 0.4);
            Linha { ini: f[i].ini, fim: f[i].fim, ate, orig: f[i].txt.clone(), ritmo: 1.0, ..Default::default() }
        })
        .collect();
    Dublagem { duracao: dur, linhas, ..Default::default() }
}

// ------------------------------------------------------------------ tradução

pub fn sobe_tradutor(exe: &Path, modelo: &Path, dir: &Path, placa: bool, cancela: &AtomicBool) -> Result<Servidor> {
    let abre = |gpu: bool| {
        Servidor::sobe(
            |p| {
                let mut c = comando(exe);
                c.arg("-m").arg(modelo).args(["--host", "127.0.0.1", "--port", &p.to_string(), "-c", "8192", "-np", "1", "--jinja", "--no-webui"]);
                c.args(["-t", &crate::rede::nucleos().to_string()]);
                c.args(if gpu { ["-ngl", "99"] } else { ["-ngl", "0"] });
                if !gpu {
                    c.args(["--device", "none"]);
                }
                c
            },
            "/health",
            240,
            &dir.join("tradutor.log"),
            cancela,
        )
    };
    if placa {
        match abre(true) {
            Ok(s) => return Ok(s),
            Err(e) if cancela.load(Relaxed) => return Err(e),
            Err(_) => {}
        }
    }
    abre(false)
}

fn conversa(s: &Servidor, sis: &str, usr: &str, esquema: Value, max: u32, temp: f32, cancela: &AtomicBool) -> Result<Value> {
    let c = json!({
        "messages": [{"role": "system", "content": sis}, {"role": "user", "content": usr}],
        "temperature": temp, "top_p": 0.95, "max_tokens": max, "cache_prompt": true,
        "chat_template_kwargs": {"enable_thinking": false},
        "response_format": {"type": "json_schema", "json_schema": {"name": "r", "schema": esquema}}
    });
    let r: Value = serde_json::from_slice(&s.pede("/v1/chat/completions", &c, 1500, cancela)?)?;
    let t = r["choices"][0]["message"]["content"].as_str().context("tradutor_sem_resposta")?;
    serde_json::from_str(t).context("tradutor_resposta_invalida")
}

/// Traduz as linhas ainda vazias. O tradutor recebe o texto inteiro ao redor e o tamanho que cabe em cada fala.
pub fn traduz(s: &Servidor, d: &mut Dublagem, de: &str, cancela: &AtomicBool, mut prog: impl FnMut(f32)) -> Result<()> {
    let id = idioma(&d.idioma).context("idioma_desconhecido")?;
    let sis = format!(
        "You are a professional dubbing translator for YouTube. Translate the narration from {de} into {}. \
Write what a native narrator would naturally say aloud, not a literal translation. Keep meaning, tone, names, brands and facts exact; never add information. \
Spell numbers, units, percentages and symbols as they are spoken. Keep currencies as they are, only naming them in the target language (R$ = Brazilian reais). \
The source comes from speech recognition: silently fix obvious recognition slips using the context. \
Each line has a fixed time slot: aim for `ideal` characters and never exceed `max`; when it does not fit, say it in fewer words without dropping facts. \
Return JSON with one translation per id, in the same order, and nothing else.",
        id.estilo
    );
    let n = d.linhas.len();
    // quem fala devagar em português também fala devagar na dublagem: cabe menos texto
    let cps = id.cps * andamento(&d.linhas);
    let limites = |l: &Linha| {
        let (fala, tudo) = ((l.fim - l.ini).max(0.6) as f32, (l.ate - l.ini).max(0.7) as f32);
        ((fala * cps).round().max(4.0) as usize, (tudo.min(fala * 1.25) * cps * 1.06).round().max(6.0) as usize)
    };
    let lote = 12;
    let mut i = 0;
    while i < n {
        if cancela.load(Relaxed) {
            bail!("cancelado");
        }
        let j = (i + lote).min(n);
        let falta: Vec<usize> = (i..j).filter(|k| d.linhas[*k].txt.trim().is_empty()).collect();
        if !falta.is_empty() {
            let antes: Vec<Value> = d.linhas[i.saturating_sub(4)..i].iter().map(|l| json!({"source": l.orig, "translation": l.txt})).collect();
            let depois: String = d.linhas[j..(j + 3).min(n)].iter().map(|l| l.orig.as_str()).collect::<Vec<_>>().join(" ");
            let ls: Vec<Value> = falta.iter().map(|k| { let l = &d.linhas[*k]; let (a, b) = limites(l); json!({"id": k + 1, "text": l.orig, "ideal": a, "max": b}) }).collect();
            let q = json!({"already_translated": antes, "lines": ls, "what_comes_next": depois});
            let esq = json!({"type": "object", "properties": {"lines": {"type": "array", "minItems": falta.len(), "maxItems": falta.len(), "items": {"type": "object", "properties": {"id": {"type": "integer"}, "text": {"type": "string"}}, "required": ["id", "text"], "additionalProperties": false}}}, "required": ["lines"], "additionalProperties": false});
            let mut ok = false;
            for t in [0.2f32, 0.5, 0.8] {
                let r = match conversa(s, &sis, &q.to_string(), esq.clone(), 3500, t, cancela) {
                    Ok(r) => r,
                    Err(e) if e.to_string().starts_with("tradutor") => continue,
                    Err(e) => return Err(e),
                };
                let v = r["lines"].as_array().cloned().unwrap_or_default();
                if v.len() != falta.len() {
                    continue;
                }
                for (k, x) in falta.iter().zip(&v) {
                    d.linhas[*k].txt = arruma(x["text"].as_str().unwrap_or(""));
                }
                ok = falta.iter().all(|k| !d.linhas[*k].txt.is_empty());
                if ok {
                    break;
                }
            }
            if !ok {
                bail!("tradutor_sem_resposta");
            }
            // o que passou do tamanho volta para encurtar, uma vez
            for k in falta {
                let (_, max) = limites(&d.linhas[k]);
                let l = d.linhas[k].txt.chars().count();
                if l as f32 > max as f32 * 1.08 {
                    let q = json!({"source": d.linhas[k].orig, "translation": d.linhas[k].txt, "max": max});
                    let esq = json!({"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"], "additionalProperties": false});
                    let sis = format!("Rewrite this dubbing line in {} so that a narrator can say it within `max` characters. Keep every fact and sound natural when spoken. Return JSON.", id.estilo);
                    if let Ok(r) = conversa(s, &sis, &q.to_string(), esq, 500, 0.3, cancela) {
                        let t = arruma(r["text"].as_str().unwrap_or(""));
                        let m = t.chars().count();
                        if m < l && m * 5 > max * 2 {
                            d.linhas[k].txt = t;
                        }
                    }
                }
            }
        }
        i = j;
        prog(i as f32 / n as f32);
    }
    d.traduzida = true;
    Ok(())
}

/// Quão rápido a pessoa fala em relação ao comum no idioma dela (1 = normal).
fn andamento(l: &[Linha]) -> f32 {
    let (mut c, mut t) = (0f32, 0f32);
    for x in l.iter().filter(|x| x.fim - x.ini > 1.2) {
        // ideogramas e sílabas valem mais tempo do que letras
        c += x.orig.chars().map(|c| match c as u32 { 0x4e00..=0x9fff => 1.0 / 4.8, 0x3040..=0x30ff => 1.0 / 7.5, 0xac00..=0xd7af => 1.0 / 7.0, 0x0900..=0x0dff => 1.0 / 12.5, _ => 1.0 / 15.3 }).sum::<f32>();
        t += (x.fim - x.ini) as f32;
    }
    if t < 3.0 { 0.97 } else { (c / t).clamp(0.72, 1.15) }
}

fn arruma(s: &str) -> String {
    let t = s.trim().trim_matches(['"', '“', '”']).replace(['\n', '\r', '\t'], " ").replace(['*', '_', '#'], "");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Pede ao modelo de linguagem os recomeços e erros de gravação que as regras não pegam. Devolve índices de frases a tirar.
pub fn revisa_erros(s: &Servidor, fr: &[String], cancela: &AtomicBool) -> Result<Vec<usize>> {
    let mut fora = vec![];
    let mut i = 0;
    while i < fr.len() {
        if cancela.load(Relaxed) {
            bail!("cancelado");
        }
        let j = (i + 40).min(fr.len());
        let ls: Vec<Value> = (i..j).map(|k| json!({"id": k + 1, "text": fr[k]})).collect();
        let sis = "You are the editor of a raw talking-head recording. The speaker sometimes flubs a line and says it again. List the ids of lines that must be cut: abandoned takes that are repeated right after in a better form, sentences left unfinished, and asides to himself about the recording (for example 'let me start over'). When two takes say the same thing, cut the earlier one and keep the last. Never cut content that appears only once. When in doubt, keep it. Return JSON.";
        let esq = json!({"type": "object", "properties": {"cut": {"type": "array", "items": {"type": "integer"}}}, "required": ["cut"], "additionalProperties": false});
        let r = conversa(s, sis, &json!({"lines": ls}).to_string(), esq, 800, 0.1, cancela)?;
        fora.extend(r["cut"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()).map(|x| x as usize).filter(|x| *x > i && *x <= j).map(|x| x - 1));
        i = if j == fr.len() { j } else { j - 6 };
    }
    fora.sort();
    fora.dedup();
    // se quiser tirar quase tudo, entendeu errado
    if fora.len() * 2 > fr.len() { Ok(vec![]) } else { Ok(fora) }
}

// ------------------------------------------------------------------ voz

pub struct Voz {
    pub exe: PathBuf,
    pub modelo: PathBuf,
    pub cabecas: PathBuf,
}
pub fn sobe_voz(v: &Voz, dir: &Path, cancela: &AtomicBool) -> Result<Servidor> {
    Servidor::sobe(
        |p| {
            let mut c = comando(&v.exe);
            c.arg(&v.modelo).args(["--host", "127.0.0.1", "--port", &p.to_string(), "--cpu", "--batch", "1", "--zac-threads", "1", "--stream-decode-default", "whole"]);
            // uma fala por vez, sem aquecimento: abre em um segundo e não disputa núcleos consigo mesmo
            c.env("ZONOS3_NO_WARMUP", "1").env("ZAC_THREADS", crate::rede::nucleos().min(8).to_string());
            c.env("ZONOS3_FFMPEG", crate::midia::ferramenta("ffmpeg"));
            for i in IDIOMAS {
                let f = v.cabecas.join(format!("{}.json", i.voz));
                if f.exists() {
                    LACI.write().insert(i.voz);
                    c.arg("--laci-heads").arg(format!("{}={}", i.voz, f.display()));
                }
            }
            c
        },
        "/v2/capabilities",
        180,
        &dir.join("voz.log"),
        cancela,
    )
}

/// Separa até 24 s da melhor fala da pessoa para servir de amostra do timbre (WAV mono 44,1 kHz).
pub fn amostra(voz48: &[f32], pal: &[Palavra]) -> Vec<u8> {
    let mut f: Vec<(f64, f64, f32)> = frases(pal, 9.0, 400, 0.45).iter().map(|x| (x.ini, x.fim)).filter(|x| x.1 - x.0 > 2.0).map(|x| { let (a, b) = ((x.0 * 48000.0) as usize, ((x.1 * 48000.0) as usize).min(voz48.len())); (x.0, x.1, if b > a { db(rms(&voz48[a..b])) } else { -90.0 }) }).collect();
    let med = percentil(&f.iter().map(|x| x.2).collect::<Vec<_>>(), 50.0);
    // frases de volume típico: nem sussurro nem grito
    f.sort_by(|a, b| (a.2 - med).abs().total_cmp(&(b.2 - med).abs()).then(b.1.total_cmp(&a.1)));
    let mut y: Vec<f32> = vec![];
    for (a, b, _) in f {
        if y.len() > 24 * 48000 {
            break;
        }
        let (i, j) = (((a - 0.03).max(0.0) * 48000.0) as usize, (((b + 0.08) * 48000.0) as usize).min(voz48.len()));
        if j > i {
            y.extend_from_slice(&voz48[i..j]);
            y.extend(std::iter::repeat_n(0.0, 48000 / 5));
        }
    }
    if y.len() < 48000 * 3 {
        y = voz48[..voz48.len().min(48000 * 20)].to_vec();
    }
    let p = y.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
    let y: Vec<f32> = reamostra(&y, 48000, 44100).iter().map(|v| v * 0.7 / p).collect();
    wav16(&y, 44100)
}
pub fn wav16(x: &[f32], sr: u32) -> Vec<u8> {
    let n = x.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + n as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + n).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    v.extend_from_slice(&sr.to_le_bytes());
    v.extend_from_slice(&(sr * 2).to_le_bytes());
    v.extend_from_slice(b"\x02\0\x10\0data");
    v.extend_from_slice(&n.to_le_bytes());
    for s in x {
        v.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    v
}
fn b64(b: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[(v >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

/// Registra o timbre no servidor uma vez e devolve o código dele.
pub fn registra_voz(s: &Servidor, amostra: &[u8], cancela: &AtomicBool) -> Result<Value> {
    let r = s.pede("/v2/speakers", &json!({"speaker_audio_base64": b64(amostra), "speaker_audio_name": "voz.wav", "label": "voz"}), 300, cancela)?;
    let j: Value = serde_json::from_slice(&r)?;
    Ok(json!({ "speaker_embedding_id": j["id"].as_str().context("voz_nao_registrada")? }))
}

/// Escolhe de onde tirar a amostra do timbre. A voz regenerada pode soar bem e ainda assim confundir o
/// modelo, que passa a embolar as palavras; aqui cada versão fala duas frases de teste e a transcrição diz
/// qual saiu mais clara. A escolha fica guardada na pasta do projeto.
pub fn escolhe_voz(s: &Servidor, fontes: &[&[f32]], pal: &[Palavra], confere: Option<&dyn Fn(&[f32]) -> String>, dir: &Path, cancela: &AtomicBool) -> Result<Value> {
    let guarda = dir.join("amostra-da-voz.txt");
    let ja = std::fs::read_to_string(&guarda).ok().and_then(|t| t.trim().parse::<usize>().ok()).filter(|i| *i < fontes.len());
    let Some(c) = confere.filter(|_| ja.is_none()) else {
        return registra_voz(s, &amostra(fontes[ja.unwrap_or(0)], pal), cancela);
    };
    let en = idioma("en-US").context("idioma_desconhecido")?;
    let mut melhor: Option<(f32, usize, Value)> = None;
    for (i, f) in fontes.iter().enumerate() {
        let v = registra_voz(s, &amostra(f, pal), cancela)?;
        let mut k = 0.0;
        for (n, t) in ["In this video, I will show you how to connect your printer to the wireless network in less than ten minutes.", "It takes a while the first time, but after that everything works by itself, even when you turn it off."].iter().enumerate() {
            k += parecido(&c(apara(&sintetiza(s, &v, en, t, None, 21 + n as u32, cancela)?)), t) / 2.0;
        }
        if melhor.as_ref().map(|m| k > m.0 + 0.02).unwrap_or(true) {
            melhor = Some((k, i, v));
        }
        if melhor.as_ref().unwrap().0 > 0.93 {
            break;
        }
    }
    let (_, i, v) = melhor.context("voz_sem_resposta")?;
    let _ = std::fs::write(guarda, i.to_string());
    Ok(v)
}

fn sintetiza(s: &Servidor, voz: &Value, id: &Idioma, txt: &str, ritmo: Option<f32>, semente: u32, cancela: &AtomicBool) -> Result<Vec<f32>> {
    let mut c = json!({"text": txt, "language": id.voz, "stream": false, "seed": semente, "speaker_mode": "embedding", "laci": id.laci()});
    for (k, v) in voz.as_object().unwrap() {
        c[k] = v.clone();
    }
    if let Some(r) = ritmo {
        c["condition_values"] = json!({ "speaking_rate": r });
    }
    // sem "format", vem f32 puro em 44,1 kHz
    let b = s.pede("/v2/generate", &c, 600, cancela)?;
    let x: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).map(|v| if v.is_finite() { v } else { 0.0 }).collect();
    Ok(reamostra(&x, 44100, 48000))
}

/// A fala devia sumir aos poucos; se o arquivo acaba com som forte, o fim da frase ficou de fora.
fn termina_de_repente(x: &[f32]) -> bool {
    let e = envelope_db(x, 480);
    if e.len() < 12 {
        return true;
    }
    e[e.len() - 4..].iter().sum::<f32>() / 4.0 > percentil(&e, 97.0) - 22.0
}

/// Tira o silêncio das pontas.
fn apara(x: &[f32]) -> &[f32] {
    let e = envelope_db(x, 240);
    let lim = (percentil(&e, 95.0) - 38.0).max(-62.0);
    let a = e.iter().position(|v| *v > lim).unwrap_or(0).saturating_sub(3) * 240;
    let b = ((e.iter().rposition(|v| *v > lim).unwrap_or(e.len().saturating_sub(1)) + 9) * 240).min(x.len());
    if b > a { &x[a..b] } else { x }
}

/// Muda a duração sem mudar o tom (WSOLA).
pub fn estica(x: &[f32], fator: f32) -> Vec<f32> {
    // fator > 1 encurta
    if (fator - 1.0).abs() < 0.01 || x.len() < 4800 {
        return x.to_vec();
    }
    let (n, h) = (1440usize, 720usize); // 30 ms, metade de passo
    let busca = 480isize;
    let jan = hann(n);
    let m = (x.len() as f32 / fator) as usize;
    let (mut y, mut w) = (vec![0f32; m + n], vec![1e-6f32; m + n]);
    let mut ant = 0isize;
    let mut o = 0;
    while o < m {
        let alvo = (o as f32 * fator) as isize;
        let p = if o == 0 { 0 } else {
            // continua a forma de onda do pedaço anterior
            let r = ant + h as isize;
            let mut best = (f32::MIN, alvo);
            for d in (-busca..=busca).step_by(4) {
                let q = alvo + d;
                if q < 0 || q as usize + n >= x.len() || r as usize + h >= x.len() {
                    continue;
                }
                let (mut c, mut e) = (0f32, 1e-6f32);
                for k in (0..h).step_by(3) {
                    c += x[r as usize + k] * x[q as usize + k];
                    e += x[q as usize + k] * x[q as usize + k];
                }
                let v = c / e.sqrt();
                if v > best.0 {
                    best = (v, q);
                }
            }
            best.1
        };
        for k in 0..n {
            let i = p + k as isize;
            if i >= 0 && (i as usize) < x.len() {
                y[o + k] += x[i as usize] * jan[k];
                w[o + k] += jan[k];
            }
        }
        ant = p;
        o += h;
    }
    y.truncate(m);
    y.iter_mut().zip(&w).for_each(|(a, b)| *a /= b.max(0.05));
    y
}

/// Semelhança entre dois textos, de 0 a 1, ignorando pontuação e maiúsculas.
pub fn parecido(a: &str, b: &str) -> f32 {
    let n = |s: &str| -> Vec<char> { s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect() };
    let (a, b) = (n(a), n(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut d: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut p = d[0];
        d[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let t = d[j + 1];
            d[j + 1] = (t + 1).min(d[j] + 1).min(p + usize::from(x != y));
            p = t;
        }
    }
    1.0 - d[b.len()] as f32 / a.len().max(b.len()) as f32
}

/// Gera a fala de cada linha que ainda não tem áudio e encaixa no tempo dela.
pub fn fala(s: &Servidor, voz: &Value, d: &mut Dublagem, dir: &Path, confere: Option<&dyn Fn(&[f32]) -> String>, cancela: &AtomicBool, mut prog: impl FnMut(f32)) -> Result<()> {
    let id = idioma(&d.idioma).context("idioma_desconhecido")?;
    std::fs::create_dir_all(dir)?;
    let n = d.linhas.len();
    let calma = andamento(&d.linhas);
    // ritmo natural desta voz neste idioma, em bytes por letra-segundo; aprende com as falas livres
    let mut natural: Option<f32> = None;
    for i in 0..n {
        if cancela.load(Relaxed) {
            bail!("cancelado");
        }
        let l = d.linhas[i].clone();
        if (!l.audio.is_empty() && dir.join(&l.audio).exists()) || l.txt.trim().is_empty() {
            prog((i + 1) as f32 / n as f32);
            continue;
        }
        let (fala, max) = ((l.fim - l.ini).max(0.5) as f32, (l.ate - l.ini).max(0.5) as f32);
        let bytes = l.txt.len() as f32;
        let por_letra = bytes / l.txt.chars().count().max(1) as f32;
        let comum = id.cps * por_letra;
        let curta = l.txt.split_whitespace().count() <= 2 && bytes < 40.0;
        // O modelo fala melhor sem ritmo imposto. Pedir pressa faz ele comer o fim da frase, porque conta
        // também o silêncio das pontas; por isso o pedido inclui essa sobra e nunca foge muito do natural.
        let pede = |dur: f32, nat: f32| (bytes / (dur + 0.35)).clamp(nat * 0.78, nat * 1.22).clamp(6.6, 27.0);
        let mut melhor: Option<(f32, Vec<f32>)> = None;
        let mut ouvido: Option<f32> = None;
        let nat0 = natural.unwrap_or(comum * calma * 0.93);
        let previsto = bytes / nat0;
        let mut r = if curta || natural.is_none() || (previsto <= max * 1.08 && previsto >= fala * 0.72) { None } else if previsto > max { Some(pede(max * 1.06, nat0)) } else { Some(pede(fala * 0.92, nat0)) };
        for t in 0..4u32 {
            let x = sintetiza(s, voz, id, &l.txt, r, 11 + i as u32 * 7 + t * 101, cancela)?;
            let cortada = termina_de_repente(&x);
            let y = apara(&x).to_vec();
            let dur = y.len() as f32 / 48000.0;
            if r.is_none() && !curta && dur > bytes / comum * 0.45 && dur < bytes / comum * 2.2 {
                let v = bytes / dur;
                natural = Some(natural.map(|n| n * 0.7 + v * 0.3).unwrap_or(v));
            }
            let nat = natural.unwrap_or(nat0);
            // nota: passar do tempo custa caro, sobrar custa pouco, fala trocada ou sem fim custa muito
            let aperto = dur / max;
            let mut nota = if aperto > 1.0 { (aperto - 1.0) * 2.0 + (aperto - 1.2).max(0.0) * 8.0 } else { (fala * 0.75 - dur).max(0.0) / fala };
            if cortada {
                nota += 1.5;
            }
            if dur < bytes / (nat * 2.0) || dur > bytes / nat * 2.2 + 1.0 {
                nota += 5.0;
            }
            let mut igual = false;
            if let (Some(c), true) = (confere, id.confere) {
                let k = parecido(&c(&y), &l.txt);
                nota += ((0.86 - k) * 8.0).max(0.0);
                // duas tentativas ouvidas do mesmo jeito: é um nome que a transcrição não conhece, e repetir não muda nada
                igual = !cortada && aperto <= 1.1 && ouvido.map(|o| (o - k).abs() < 0.06 && k > 0.6).unwrap_or(false);
                ouvido = Some(k);
            }
            let bom = nota < 0.35 || igual;
            if melhor.as_ref().map(|m| nota < m.0).unwrap_or(true) {
                melhor = Some((nota, y));
            }
            if bom {
                break;
            }
            // próxima tentativa: mais rápida se passou do tempo; se saiu errada ou sem fim, livre ou mais calma
            r = if cortada && r.is_some() { if aperto > 1.15 { Some(pede(dur * 1.05, nat)) } else { None } } else if aperto > 1.12 && !curta { Some(pede(max * if t == 0 { 1.06 } else { 0.95 }, nat)) } else { None };
        }
        let (nota, mut y) = melhor.context("voz_sem_resposta")?;
        let dur = y.len() as f32 / 48000.0;
        // sobrou tempo: fala até 10% mais devagar, para acompanhar a boca por mais tempo
        let ritmo = if dur > max { (dur / max).min(1.28) } else if dur < fala * 0.97 { (dur / fala).max(0.9) } else { 1.0 };
        if (ritmo - 1.0).abs() > 0.01 {
            y = estica(&y, ritmo);
        }
        let nome = format!("{:04}.raw", i + 1);
        std::fs::write(dir.join(&nome), unsafe { std::slice::from_raw_parts(y.as_ptr() as *const u8, y.len() * 4) })?;
        let u = &mut d.linhas[i];
        u.dur = y.len() as f64 / 48000.0;
        u.ritmo = ritmo;
        u.audio = nome;
        u.aviso = if nota > 3.0 { "revisar" } else if ritmo > 1.18 || dur > max * 1.29 { "corrido" } else if dur < fala * 0.6 && fala > 2.0 { "curto" } else { "" }.into();
        prog((i + 1) as f32 / n as f32);
    }
    d.falada = true;
    Ok(())
}

/// Monta a faixa de voz inteira, do tamanho exato do vídeo, no volume da voz original.
pub fn faixa(d: &Dublagem, dir: &Path, nivel_db: f32) -> Result<Vec<f32>> {
    let n = (d.duracao * 48000.0).round() as usize;
    let mut y = vec![0f32; n];
    let mut livre = 0usize;
    for (i, l) in d.linhas.iter().enumerate() {
        if l.audio.is_empty() {
            continue;
        }
        let b = std::fs::read(dir.join(&l.audio))?;
        let mut x: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let e = envelope_db(&x, 4800);
        let topo = percentil(&e, 85.0);
        let g = lin((nivel_db - topo).clamp(-20.0, 24.0));
        let m = x.len();
        for (k, v) in x.iter_mut().enumerate() {
            *v *= g * (k as f32 / 240.0).min(1.0) * ((m - k) as f32 / 480.0).min(1.0);
        }
        // nunca duas frases ao mesmo tempo: se a anterior passou, esta espera um pouco
        let mut a = ((l.ini * 48000.0) as usize).max(livre);
        if a + m > n && i + 1 == d.linhas.len() {
            a = n.saturating_sub(m).max(livre);
        }
        for (k, v) in x.iter().enumerate() {
            if let Some(o) = y.get_mut(a + k) {
                *o += v;
            }
        }
        livre = a + m + 1200;
    }
    Ok(y)
}

#[cfg(test)]
mod testes {
    use super::*;
    fn p(i: f64, f: f64, t: &str) -> Palavra {
        Palavra { ini: i, fim: f, txt: t.into(), conf: 1.0 }
    }
    #[test]
    fn tempo_depois_dos_cortes() {
        let iv = [(0.0, 2.0), (5.0, 8.0)];
        assert_eq!(mapeia(&iv, 1.0), Some(1.0));
        assert_eq!(mapeia(&iv, 3.0), None);
        assert_eq!(mapeia(&iv, 6.0), Some(3.0));
        let d = linhas(&[p(0.2, 0.8, "Olá,"), p(0.9, 1.9, "pessoal."), p(3.0, 3.5, "né?"), p(5.2, 6.0, "Vamos"), p(6.1, 7.9, "começar.")], &iv);
        assert_eq!(d.linhas.iter().map(|l| l.orig.as_str()).collect::<Vec<_>>(), ["Olá, pessoal.", "Vamos começar."]);
        assert!((d.linhas[1].ini - 2.2).abs() < 1e-6 && (d.duracao - 5.0).abs() < 1e-9);
        assert!(d.linhas[0].ate <= d.linhas[1].ini);
    }
    #[test]
    fn esticar_preserva_tom() {
        let x: Vec<f32> = (0..96000).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 200.0 / 48000.0).sin() * 0.3).collect();
        for f in [0.9f32, 1.1, 1.25] {
            let y = estica(&x, f);
            assert!((y.len() as f32 - 96000.0 / f).abs() < 3.0);
            let z = y[9600..y.len() - 9600].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 / ((y.len() - 19200) as f32 / 48000.0);
            assert!((z - 200.0).abs() < 3.0, "{f}: {z} Hz");
            assert!((rms(&y[9600..y.len() - 9600]) - rms(&x)).abs() < 0.03);
        }
    }
    #[test]
    fn utilidades() {
        assert_eq!(b64(b"Man"), "TWFu");
        assert_eq!(b64(b"Ma"), "TWE=");
        assert_eq!(b64(b"M"), "TQ==");
        assert!(parecido("Hello, world!", "hello world") > 0.99 && parecido("abc", "xyz") < 0.1);
        assert_eq!(arruma(" \"Hello  *you*\"\n"), "Hello you");
        let mut v: Vec<&str> = IDIOMAS.iter().map(|i| i.cod).collect();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), IDIOMAS.len());
    }
}
