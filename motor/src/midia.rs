//! Leitura e gravação de áudio e vídeo pelo FFmpeg (processo separado, sem janela).
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

pub const SR: u32 = 48000;

pub fn ferramenta(nome: &str) -> PathBuf {
    let exe = if cfg!(windows) { format!("{nome}.exe") } else { nome.to_string() };
    if let Ok(d) = std::env::var("FG_FERRAMENTAS") {
        let p = Path::new(&d).join(&exe);
        if p.exists() {
            return p;
        }
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())) {
        for s in ["ferramentas", "resources/ferramentas", ""] {
            let p = d.join(s).join(&exe);
            if p.exists() {
                return p;
            }
        }
    }
    exe.into()
}

pub fn comando<S: AsRef<OsStr>>(prog: S) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(prog);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // sem janela de console e com prioridade abaixo do normal, para não travar o computador
        c.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    c.stdin(Stdio::null());
    c
}

/// Prende um auxiliar à vida deste programa: se ele fechar de repente, o auxiliar fecha junto e devolve a memória.
pub fn prende(_p: &Child) {
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::*;
        // o identificador fica aberto de propósito até o fim do programa
        static J: once_cell::sync::Lazy<usize> = once_cell::sync::Lazy::new(|| unsafe {
            let j = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(j, JobObjectExtendedLimitInformation, &i as *const _ as *const _, std::mem::size_of_val(&i) as u32);
            j as usize
        });
        AssignProcessToJobObject(*J as _, _p.as_raw_handle() as _);
    }
}

/// Roda e devolve a saída padrão; em erro, a primeira linha útil do stderr.
pub fn roda(c: &mut Command) -> Result<Vec<u8>> {
    let o = c.output().with_context(|| format!("ferramenta não encontrada: {:?}", c.get_program()))?;
    if !o.status.success() {
        bail!("ffmpeg: {}", String::from_utf8_lossy(&o.stderr).lines().rev().take(3).collect::<Vec<_>>().join(" | "));
    }
    Ok(o.stdout)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Info {
    pub caminho: PathBuf,
    pub nome: String,
    pub duracao: f64,
    pub tamanho: u64,
    pub formato: String,
    pub video: Option<InfoVideo>,
    pub faixas: Vec<InfoAudio>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InfoVideo {
    pub codec: String,
    pub perfil: String,
    pub pix: String,
    pub largura: u32,
    pub altura: u32,
    pub fps: f64,
    pub kbps: u32,
    /// segundos entre o começo do arquivo e o primeiro quadro
    pub inicio: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InfoAudio {
    pub codec: String,
    pub taxa: u32,
    pub canais: u32,
    pub kbps: u32,
    pub idioma: String,
}

pub fn examina(p: &Path) -> Result<Info> {
    let o = comando(ferramenta("ffprobe"))
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(p)
        .output()
        .context("ffprobe não encontrado")?;
    let j: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
    let vazio = vec![];
    let st = j["streams"].as_array().unwrap_or(&vazio);
    if st.is_empty() {
        bail!("arquivo_invalido: {}", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or(""));
    }
    let num = |v: &serde_json::Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).or(v.as_f64()).unwrap_or(0.0);
    let txt = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    let mut i = Info {
        caminho: p.to_path_buf(),
        nome: p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        duracao: num(&j["format"]["duration"]),
        tamanho: num(&j["format"]["size"]) as u64,
        formato: txt(&j["format"]["format_name"]),
        ..Default::default()
    };
    for s in st {
        let codec = txt(&s["codec_name"]);
        match s["codec_type"].as_str() {
            // capa de música aparece como "vídeo" de um quadro só
            Some("video") if i.video.is_none() && num(&s["disposition"]["attached_pic"]) == 0.0 && !matches!(codec.as_str(), "png" | "bmp" | "gif") => {
                let fps = s["avg_frame_rate"]
                    .as_str()
                    .and_then(|f| f.split_once('/'))
                    .map(|(a, b)| a.parse().unwrap_or(0.0) / b.parse::<f64>().unwrap_or(1.0).max(1e-9))
                    .unwrap_or(0.0);
                let (mut l, mut a) = (num(&s["width"]) as u32, num(&s["height"]) as u32);
                let giro = s["side_data_list"].as_array().map(|v| v.iter().map(|d| num(&d["rotation"])).sum::<f64>()).unwrap_or(0.0);
                if (giro.abs() as i32) % 180 == 90 {
                    std::mem::swap(&mut l, &mut a);
                }
                i.video = Some(InfoVideo {
                    codec,
                    perfil: txt(&s["profile"]),
                    pix: txt(&s["pix_fmt"]),
                    largura: l,
                    altura: a,
                    fps,
                    kbps: (num(&s["bit_rate"]) / 1000.0) as u32,
                    inicio: num(&s["start_time"]),
                });
            }
            Some("audio") => {
                i.duracao = i.duracao.max(num(&s["duration"]));
                i.faixas.push(InfoAudio {
                    codec,
                    taxa: num(&s["sample_rate"]) as u32,
                    canais: num(&s["channels"]) as u32,
                    kbps: (num(&s["bit_rate"]) / 1000.0) as u32,
                    idioma: txt(&s["tags"]["language"]),
                })
            }
            _ => {}
        }
    }
    if i.faixas.is_empty() {
        bail!("sem_audio");
    }
    Ok(i)
}

/// Decodifica uma faixa para f32 intercalado em 48 kHz, direto em disco. Devolve as amostras por canal.
pub fn decodifica(p: &Path, faixa: usize, canais: u32, dur: f64, destino: &Path, cancela: &AtomicBool, mut prog: impl FnMut(f32)) -> Result<u64> {
    let mut f = comando(ferramenta("ffmpeg"))
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(p)
        // async + first_pts=0: se o som começa depois da imagem, o atraso vira silêncio e nada sai de sincronia
        .args(["-map", &format!("0:a:{faixa}"), "-vn", "-sn", "-dn", "-af", "aresample=async=1:first_pts=0"])
        .args(["-ac", &canais.to_string(), "-ar", &SR.to_string(), "-f", "f32le", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("ffmpeg não encontrado")?;
    let err = ouve(f.stderr.take());
    let mut s = f.stdout.take().unwrap();
    let mut w = BufWriter::with_capacity(1 << 20, File::create(destino)?);
    let (mut buf, mut tot) = (vec![0u8; 1 << 20], 0u64);
    let esp = (dur * SR as f64 * canais as f64 * 4.0).max(1.0);
    loop {
        if cancela.load(Ordering::Relaxed) {
            let _ = f.kill();
            let _ = f.wait();
            bail!("cancelado");
        }
        let n = s.read(&mut buf)?;
        if n == 0 {
            break;
        }
        w.write_all(&buf[..n])?;
        tot += n as u64;
        prog((tot as f64 / esp).min(1.0) as f32);
    }
    w.flush()?;
    f.wait()?;
    let am = tot / 4 / canais as u64;
    if am == 0 {
        bail!("decodificacao: {}", err.join().unwrap_or_default().lines().next().unwrap_or("sem áudio"));
    }
    Ok(am)
}

fn ouve(e: Option<std::process::ChildStderr>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = e {
            let _ = BufReader::new(e).read_to_string(&mut s);
        }
        s
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Formato {
    Mp3,
    Wav24,
    Wav16,
    Wav32f,
    Flac,
    M4a,
    Ogg,
    Opus,
}
impl Formato {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Wav16 | Self::Wav24 | Self::Wav32f => "wav",
            Self::Flac => "flac",
            Self::M4a => "m4a",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
        }
    }
    fn args(self, kbps: u32) -> Vec<String> {
        // o Opus não aceita mais que 256 kbps por canal, e nada se ganha acima disso
        let k = format!("{}k", if self == Self::Opus { kbps.min(256) } else { kbps });
        let v: Vec<&str> = match self {
            Self::Mp3 => vec!["-c:a", "libmp3lame", "-b:a", &k, "-compression_level", "0", "-id3v2_version", "3"],
            Self::Wav16 => vec!["-c:a", "pcm_s16le"],
            Self::Wav24 => vec!["-c:a", "pcm_s24le"],
            Self::Wav32f => vec!["-c:a", "pcm_f32le"],
            Self::Flac => vec!["-c:a", "flac", "-sample_fmt", "s32", "-bits_per_raw_sample", "24", "-compression_level", "8"],
            Self::M4a => vec!["-c:a", "aac", "-b:a", &k, "-movflags", "+faststart"],
            Self::Ogg => vec!["-c:a", "libvorbis", "-q:a", "9"],
            Self::Opus => vec!["-c:a", "libopus", "-b:a", &k],
        };
        v.into_iter().map(String::from).collect()
    }
}

/// Recebe f32 intercalado em 48 kHz e grava no formato pedido.
pub struct Gravador {
    p: Child,
    w: Option<BufWriter<std::process::ChildStdin>>,
    err: Option<std::thread::JoinHandle<String>>,
    tmp: PathBuf,
    fim: PathBuf,
}

/// Uma faixa extra para pôr no mesmo vídeo (dublagens).
#[derive(Clone, Debug)]
pub struct FaixaExtra {
    pub arquivo: PathBuf,
    pub idioma: String,
    pub titulo: String,
}

pub fn ext_video(origem: &Path, codec: &str) -> &'static str {
    let e = origem.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match (e.as_str(), codec) {
        ("mov", _) => "mov",
        ("mkv", _) => "mkv",
        ("webm", _) => "webm",
        (_, "h264" | "hevc" | "av1" | "mpeg4" | "vp9") => "mp4",
        _ => "mkv",
    }
}

pub fn temporario(fim: &Path) -> PathBuf {
    let e = fim.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    fim.with_extension(format!("parcial.{e}"))
}

pub fn troca(tmp: &Path, fim: &Path) -> Result<()> {
    if fim.exists() {
        std::fs::remove_file(fim).with_context(|| format!("arquivo_em_uso: {}", fim.display()))?;
    }
    std::fs::rename(tmp, fim)?;
    Ok(())
}

impl Gravador {
    fn inicia(mut c: Command, fim: &Path) -> Result<Self> {
        let tmp = temporario(fim);
        let mut p = c.arg("-y").arg(&tmp).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().context("ffmpeg não encontrado")?;
        let err = ouve(p.stderr.take());
        let w = BufWriter::with_capacity(1 << 20, p.stdin.take().unwrap());
        Ok(Self { p, w: Some(w), err: Some(err), tmp, fim: fim.to_path_buf() })
    }
    pub fn audio(fim: &Path, canais: u32, f: Formato, kbps: u32, taxa: u32, metadados_de: Option<&Path>) -> Result<Self> {
        let mut c = comando(ferramenta("ffmpeg"));
        c.args(["-v", "error", "-f", "f32le", "-ar", &SR.to_string(), "-ac", &canais.to_string(), "-i", "pipe:0"]);
        if let Some(m) = metadados_de {
            c.arg("-i").arg(m).args(["-map", "0:a", "-map_metadata", "1"]);
        }
        if taxa != SR && taxa > 0 && f != Formato::Opus {
            c.args(["-af", "aresample=filter_size=64:phase_shift=10:cutoff=0.97", "-ar", &taxa.to_string()]);
        }
        c.args(f.args(kbps));
        Self::inicia(c, fim)
    }
    /// Vídeo sem recomprimir a imagem; só o som é trocado.
    pub fn video(origem: &Path, fim: &Path, canais: u32, kbps: u32, manter_original: bool, trilha: Option<(&str, &str)>) -> Result<Self> {
        let mut c = comando(ferramenta("ffmpeg"));
        c.args(["-v", "error", "-f", "f32le", "-ar", &SR.to_string(), "-ac", &canais.to_string(), "-i", "pipe:0", "-i"]).arg(origem);
        c.args(["-map", "1:v:0", "-map", "0:a"]);
        if manter_original {
            c.args(["-map", "1:a:0"]);
        }
        c.args(["-map_metadata", "1", "-map_chapters", "1", "-c:v", "copy"]);
        args_audio_video(&mut c, fim, kbps);
        if manter_original {
            c.args(["-c:a:1", "copy", "-disposition:a:0", "default", "-disposition:a:1", "0"]);
        }
        if let Some((idioma, titulo)) = trilha {
            c.args(["-metadata:s:a:0", &format!("language={idioma}"), "-metadata:s:a:0", &format!("title={titulo}"), "-metadata:s:a:0", &format!("handler_name={titulo}")]);
        }
        Self::inicia(c, fim)
    }
    pub fn escreve(&mut self, x: &[f32]) -> Result<()> {
        let b = unsafe { std::slice::from_raw_parts(x.as_ptr() as *const u8, std::mem::size_of_val(x)) };
        if self.w.as_mut().unwrap().write_all(b).is_err() {
            let e = self.err.take().and_then(|t| t.join().ok()).unwrap_or_default();
            bail!("gravacao: {}", e.lines().next().unwrap_or("falha ao gravar"));
        }
        Ok(())
    }
    pub fn termina(mut self) -> Result<()> {
        if let Some(mut w) = self.w.take() {
            let _ = w.flush();
        }
        let st = self.p.wait()?;
        let e = self.err.take().and_then(|t| t.join().ok()).unwrap_or_default();
        if !st.success() {
            let _ = std::fs::remove_file(&self.tmp);
            return Err(anyhow!("gravacao: {}", e.lines().next().unwrap_or("falha ao gravar")));
        }
        troca(&self.tmp, &self.fim)
    }
}
impl Drop for Gravador {
    fn drop(&mut self) {
        if self.w.is_some() {
            self.w = None;
            let _ = self.p.kill();
            let _ = self.p.wait();
            let _ = std::fs::remove_file(&self.tmp);
        }
    }
}

pub fn args_audio_video(c: &mut Command, fim: &Path, kbps: u32) {
    let e = fim.file_name().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if e.ends_with("webm") {
        c.args(["-c:a", "libopus", "-b:a", "256k"]);
    } else {
        c.args(["-c:a", "aac", "-b:a", &format!("{}k", kbps.clamp(96, 384))]);
    }
    if e.ends_with("mp4") || e.ends_with("mov") {
        c.args(["-movflags", "+faststart"]);
    }
}

/// Um vídeo só com várias faixas de áudio (original tratado + dublagens), sem tocar na imagem.
pub fn junta_faixas(video: &Path, faixas: &[FaixaExtra], fim: &Path, kbps: u32) -> Result<()> {
    if let Some(p) = fim.parent() {
        std::fs::create_dir_all(p).with_context(|| format!("pasta: {}", p.display()))?;
    }
    let mut c = comando(ferramenta("ffmpeg"));
    c.args(["-v", "error", "-nostdin", "-i"]).arg(video);
    for f in faixas {
        c.arg("-i").arg(&f.arquivo);
    }
    c.args(["-map", "0:v:0"]);
    for i in 0..faixas.len() {
        c.args(["-map", &format!("{}:a:0", i + 1)]);
    }
    c.args(["-map_metadata", "0", "-c:v", "copy"]);
    args_audio_video(&mut c, fim, kbps);
    for (i, f) in faixas.iter().enumerate() {
        c.arg(format!("-metadata:s:a:{i}")).arg(format!("language={}", f.idioma));
        c.arg(format!("-metadata:s:a:{i}")).arg(format!("title={}", f.titulo));
        c.arg(format!("-metadata:s:a:{i}")).arg(format!("handler_name={}", f.titulo));
        c.arg(format!("-disposition:a:{i}")).arg(if i == 0 { "default" } else { "0" });
    }
    let tmp = temporario(fim);
    let r = roda(c.arg("-y").arg(&tmp));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r?;
    troca(&tmp, fim)
}

/// Uma miniatura JPEG do vídeo no instante `t`.
pub fn miniatura(p: &Path, t: f64, largura: u32) -> Result<Vec<u8>> {
    roda(
        comando(ferramenta("ffmpeg"))
            .args(["-v", "error", "-nostdin", "-ss", &format!("{t:.3}"), "-i"])
            .arg(p)
            .args(["-frames:v", "1", "-vf", &format!("scale={largura}:-2"), "-q:v", "4", "-f", "image2pipe", "-c:v", "mjpeg", "-"]),
    )
}

/// Regrava `quadros` quadros a partir de `de`, em qualidade visualmente idêntica (só no corte exato).
pub fn regrava(p: &Path, v: &InfoVideo, de: f64, _ate: f64, quadros: usize, saida: &Path) -> Result<PathBuf> {
    let meio = 0.4 / v.fps.max(1.0);
    let mut c = comando(ferramenta("ffmpeg"));
    c.args(["-v", "error", "-nostdin", "-noautorotate"]);
    if de > meio {
        c.args(["-ss", &format!("{:.6}", de - meio)]);
    }
    c.arg("-i").arg(p).args(["-map", "0:v:0", "-frames:v", &quadros.max(1).to_string(), "-fps_mode", "passthrough", "-pix_fmt", &v.pix]);
    match v.codec.as_str() {
        "h264" => c.args(["-c:v", "libx264", "-preset", "medium", "-crf", "6", "-bf", "0", "-g", "600"]),
        "hevc" => c.args(["-c:v", "libx265", "-preset", "medium", "-crf", "7", "-tag:v", "hvc1", "-x265-params", "bframes=0:keyint=600:log-level=error"]),
        o => bail!("corte_exato_indisponivel: {o}"),
    };
    roda(c.args(["-video_track_timescale", "90000", "-y"]).arg(saida))?;
    Ok(saida.to_path_buf())
}
