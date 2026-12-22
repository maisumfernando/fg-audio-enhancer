//! Linha de comando usada nos testes.
use anyhow::Result;
use fg_motor::*;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn le(p: &Path) -> Result<Vec<f32>> {
    let i = midia::examina(p)?;
    let t = std::env::temp_dir().join(format!("fg-{}.raw", std::process::id()));
    midia::decodifica(p, 0, 1, i.duracao, &t, &AtomicBool::new(false), |_| {})?;
    let b = std::fs::read(&t)?;
    let _ = std::fs::remove_file(&t);
    Ok(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(|s| s.as_str()) {
        // corta <entrada> <saída> <exato 0/1> ini-fim ini-fim ...
        Some("corta") => {
            let t = mp4::Trilha::abre(Path::new(&a[1]))?;
            let m: Vec<(f64, f64)> = a[4..].iter().filter_map(|s| s.split_once('-')).map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).collect();
            let p = mp4::Plano::novo(&t, &m, a[3] == "1");
            println!("gop {:.3}s regravado {:.3}s intervalos {:?}", t.maior_gop(), p.regravado(&t), p.intervalos(&t));
            let i = midia::examina(Path::new(&a[1]))?;
            let mut n = 0;
            p.monta(&t, Path::new(&a[2]), &AtomicBool::new(false), |x, y, q| { n += 1; midia::regrava(Path::new(&a[1]), i.video.as_ref().unwrap(), x, y, q, &std::env::temp_dir().join(format!("reg{n}.mp4"))) }, |_| {})?;
        }
        // transcreve <pasta do modelo> <arquivo>
        Some("transcreve") => {
            let x = le(Path::new(&a[2]))?;
            let t0 = std::time::Instant::now();
            let t = fala::Transcritor::abre(Path::new(&a[1]), rede::Disp::Cpu, 0)?;
            println!("abriu em {:.1}s", t0.elapsed().as_secs_f32());
            println!("divide {:?}", fala::divide(&x, 26.0));
            println!("inteiro: {}", fala::texto(&t.trecho(&dsp::reamostra(&x, 48000, 16000), 0.0)?));
            let t0 = std::time::Instant::now();
            let v = t.tudo(&x, &AtomicBool::new(false), |_| {})?;
            println!("{}\n{}", fala::texto(&v), fala::srt(&fala::frases(&v, 7.0, 84, 0.8)));
            println!("{:?}", &v[..v.len().min(8)]);
            println!("RTF {:.3}", t0.elapsed().as_secs_f32() / (x.len() as f32 / 48000.0));
        }
        _ => eprintln!("comandos: corta"),
    }
    Ok(())
}
