//! Transcrição pelo whisper.cpp, para os idiomas que o modelo padrão não cobre e para modelos novos que surgirem.
use crate::dsp::reamostra;
use crate::dublagem::wav16;
use crate::fala::{ajusta_bordas, Palavra};
use crate::midia::comando;
use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::*};

#[allow(clippy::too_many_arguments)]
pub fn transcreve(exe: &Path, modelo: &Path, voz48: &[f32], idioma: &str, dir: &Path, placa: bool, cancela: &AtomicBool, mut prog: impl FnMut(f32)) -> Result<Vec<Palavra>> {
    let w = dir.join("fala16.wav");
    std::fs::write(&w, wav16(&reamostra(voz48, 48000, 16000), 16000))?;
    let base = dir.join("fala16");
    let l = idioma.get(..2).unwrap_or("auto");
    let l = if l == "au" { "auto" } else { l };
    let roda = |gpu: bool, prog: &mut dyn FnMut(f32)| -> Result<()> {
        let mut c = comando(exe);
        c.arg("-m").arg(modelo).arg("-f").arg(&w).args(["-l", l, "-ojf", "-of"]).arg(&base).args(["-pp", "-np", "-t", &crate::rede::nucleos().to_string(), "-ml", "1", "-sow"]);
        if !gpu {
            c.arg("-ng");
        }
        let mut p = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().context("motor_ausente: whisper-cli")?;
        crate::midia::prende(&p);
        for li in BufReader::new(p.stderr.take().unwrap()).lines().map_while(|l| l.ok()) {
            if cancela.load(Relaxed) {
                let _ = p.kill();
                let _ = p.wait();
                bail!("cancelado");
            }
            if let Some(x) = li.split("progress =").nth(1).and_then(|x| x.trim().trim_end_matches('%').parse::<f32>().ok()) {
                prog(x / 100.0);
            }
        }
        if !p.wait()?.success() {
            bail!("motor_saiu: whisper-cli");
        }
        Ok(())
    };
    if !placa || roda(true, &mut prog).is_err() {
        if cancela.load(Relaxed) {
            bail!("cancelado");
        }
        roda(false, &mut prog)?;
    }
    let j: serde_json::Value = serde_json::from_slice(&std::fs::read(base.with_extension("json"))?)?;
    let _ = std::fs::remove_file(&w);
    let _ = std::fs::remove_file(base.with_extension("json"));
    let mut v: Vec<Palavra> = vec![];
    for s in j["transcription"].as_array().into_iter().flatten() {
        let t = s["text"].as_str().unwrap_or("");
        let limpo = t.trim();
        // marcas como [Música] ou (risos) não são fala
        if limpo.is_empty() || limpo.starts_with(['[', '(', '♪']) {
            continue;
        }
        let conf = s["tokens"].as_array().map(|k| k.iter().filter_map(|x| x["p"].as_f64()).fold(1.0, f64::min)).unwrap_or(0.8) as f32;
        let (a, b) = (s["offsets"]["from"].as_f64().unwrap_or(0.0) / 1000.0, s["offsets"]["to"].as_f64().unwrap_or(0.0) / 1000.0);
        v.push(Palavra { ini: a, fim: b.max(a + 0.03), txt: limpo.into(), conf });
    }
    for i in 1..v.len() {
        if v[i - 1].fim > v[i].ini {
            v[i - 1].fim = v[i].ini.max(v[i - 1].ini + 0.02);
        }
    }
    ajusta_bordas(&mut v, voz48);
    Ok(v)
}
