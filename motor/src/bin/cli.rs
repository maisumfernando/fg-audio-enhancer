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
        // transcreve <pasta do modelo> <voz limpa> [outras versões do mesmo som]
        Some("transcreve") => {
            let xs: Vec<Vec<f32>> = a[2..].iter().map(|p| le(Path::new(p))).collect::<Result<_>>()?;
            let t0 = std::time::Instant::now();
            let t = fala::Transcritor::abre(Path::new(&a[1]), rede::Disp::Cpu, 0)?;
            println!("abriu em {:.1}s", t0.elapsed().as_secs_f32());
            let t0 = std::time::Instant::now();
            let v = t.tudo(&xs.iter().map(|x| &x[..]).collect::<Vec<_>>(), "", &AtomicBool::new(false), |_| {})?;
            println!("{}\n\n{}", fala::texto(&v), fala::srt(&fala::frases(&v, 7.0, 84, 0.8)));
            println!("RTF {:.3}", t0.elapsed().as_secs_f32() / (xs[0].len() as f32 / 48000.0));
        }
        // mede-fala <pasta do modelo> <limpo> <sujo> <voz> <estúdio>: textos de cada versão, para a bancada
        Some("mede-fala") => {
            let t = fala::Transcritor::abre(Path::new(&a[1]), rede::Disp::Cpu, 0)?;
            let nunca = AtomicBool::new(false);
            let mut arqs: Vec<_> = std::fs::read_dir(&a[3])?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            arqs.sort();
            let pega = |d: usize, n: &str| le(&Path::new(&a[d]).join(n)).unwrap_or_default();
            let diz = |clipe: &str, v: &str, p: &[fala::Palavra]| println!("{}", serde_json::json!({"clipe": clipe, "versao": v, "txt": fala::texto(p), "conf": p.iter().map(|w| (w.conf * 100.0).round()).collect::<Vec<_>>()}));
            let uma = |x: &[f32]| t.trecho(&dsp::reamostra(x, 48000, 16000), 0.0);
            let nivela = |x: &[f32]| { let g = dsp::lin(-24.0 - dsp::percentil(&dsp::envelope_db(x, 4800), 92.0)); x.iter().map(|v| v * g).collect::<Vec<f32>>() };
            let mut juntos: std::collections::BTreeMap<String, Vec<Vec<f32>>> = Default::default();
            for n in &arqs {
                let (quem, cond) = n.trim_end_matches(".wav").split_once("__").unwrap_or((n, ""));
                let (l, s, v, e) = (pega(2, &format!("{quem}__limpo.wav")), nivela(&pega(3, n)), nivela(&pega(4, n)), nivela(&pega(5, n)));
                let mix = |k: f32| v.iter().zip(&s).map(|(a, b)| a * (1.0 - k) + b * k).collect::<Vec<f32>>();
                let clipe = format!("{quem}__{cond}");
                diz(&clipe, "certo", &uma(&l)?);
                for (nome, x) in [("sujo", &s), ("voz", &v), ("estudio", &e), ("mix25", &mix(0.25)), ("mix50", &mix(0.5))] {
                    diz(&clipe, nome, &uma(x)?);
                }
                for (nome, f) in [("tudo-voz", vec![&v[..]]), ("tudo-voz+sujo", vec![&v[..], &s[..]]), ("tudo-voz+mix25", vec![&v[..], &mix(0.25)[..]]), ("tudo-voz+sujo+estudio", vec![&v[..], &s[..], &e[..]])] {
                    diz(&clipe, nome, &t.tudo(&f, "", &nunca, |_| {})?);
                }
                if quem.starts_with("pt") {
                    let j = juntos.entry(cond.into()).or_insert_with(|| vec![vec![]; 4]);
                    for (o, x) in j.iter_mut().zip([&l, &s, &v, &e]) {
                        o.extend_from_slice(x);
                        o.extend(std::iter::repeat(0.0).take(48000));
                    }
                }
            }
            for (cond, j) in juntos {
                let clipe = format!("junto__{cond}");
                for (nome, f) in [("velho", vec![2usize]), ("tudo-voz", vec![2]), ("tudo-voz+sujo", vec![2, 1]), ("tudo-voz+sujo+estudio", vec![2, 1, 3])] {
                    let p = if nome == "velho" {
                        let mut p = vec![];
                        for (a, b) in fala::divide(&j[2], 26.0) { p.extend(uma(&j[2][a..b])?); }
                        p
                    } else { t.tudo(&f.iter().map(|k| &j[*k][..]).collect::<Vec<_>>(), "", &nunca, |_| {})? };
                    diz(&clipe, nome, &p);
                }
            }
        }
        // lote <modelos> <pasta de wavs> <saida>: grava as camadas de voz para a bancada
        Some("lote") => {
            let redes = std::sync::Arc::new(projeto::Redes::abre(Path::new(&a[1]))?);
            let sai = Path::new(&a[3]);
            let trab = std::env::temp_dir().join("fg-lote");
            let (mut ts, mut ds) = (0.0, 0.0);
            let mut arqs: Vec<_> = std::fs::read_dir(&a[2])?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
            arqs.sort();
            for f in arqs {
                let t = std::time::Instant::now();
                let r = redes.clone();
                let p = projeto::Projeto::prepara(&f, &trab, &Default::default(), move || Ok(r), &AtomicBool::new(false), &|_| {}, |_, _| {})?;
                let dt = t.elapsed().as_secs_f64();
                ts += dt;
                ds += p.duracao();
                let nome = f.file_name().unwrap();
                let d = &p.diag;
                println!("{:34} {:5.1}s ruido {:5.1} eco {:5.1} reducao {:5.1} alcance {:6.0} regenera {}", nome.to_string_lossy(), dt, d.ruido_db, d.eco_db, d.reducao_db, d.alcance, d.regenerado);
                for (v, x) in [("fg-real", p.camada("voz")), ("fg-estudio", p.camada("estudio")), ("fg-auto", if d.regenerado > 0.5 { p.camada("estudio") } else { p.camada("voz") })] {
                    std::fs::create_dir_all(sai.join(v))?;
                    let mut g = midia::Gravador::audio(&sai.join(v).join(nome), 1, midia::Formato::Wav32f, 0, 48000, None)?;
                    g.escreve(x)?;
                    g.termina()?;
                }
                let e = projeto::Exportacao { destino: sai.join("fg-final").join(nome), tipo: projeto::Tipo::Audio { formato: midia::Formato::Wav24, kbps: 0, taxa: 0 }, trecho: None, cortes: false };
                p.exporta(&e, &AtomicBool::new(false), |_| {})?;
                let _ = std::fs::remove_dir_all(&p.dir);
            }
            println!("RTF {:.3}", ts / ds);
        }
        // calibra <modelos> <pasta> <saída>: a troca pela voz real com vários limites
        Some("calibra") => {
            use fg_motor::{dsp::*, fusao, separa::por_trechos};
            let r = projeto::Redes::abre(Path::new(&a[1]))?;
            let mut arqs: Vec<_> = std::fs::read_dir(&a[2])?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
            arqs.sort();
            for f in arqs {
                let x = le(&f)?;
                let g = lin((-22.0 - percentil(&envelope_db(&x, 4800), 92.0)).clamp(-12.0, 40.0)).min(0.97 / x.iter().fold(1e-6f32, |a, v| a.max(v.abs())));
                let x: Vec<f32> = x.iter().map(|v| v * g).collect();
                let nat = por_trechos(&x, 480000, 48000, |t| r.moss.trecho(t), |_| Ok(()))?;
                let mut ger = reamostra(&r.reg.tudo(&reamostra(&x, 48000, 16000), |_| Ok(()))?, 16000, 48000);
                ger.resize(x.len(), 0.0);
                let u = fusao::funde(&nat, &ger, &x);
                let at: Vec<f32> = u.dif.iter().cloned().filter(|v| *v > 0.0).collect();
                let nome = f.file_name().unwrap();
                let mut l = format!("{:34} dif p50 {:4.1} p75 {:4.1} p90 {:4.1} p97 {:4.1} |", nome.to_string_lossy(), percentil(&at, 50.0), percentil(&at, 75.0), percentil(&at, 90.0), percentil(&at, 97.0));
                for lim in [99.0f32, 5.0, 6.0, 7.0, 8.0, 10.0] {
                    let (o, q) = fusao::confere(&u.voz, &u.estudio, &u.dif, lim);
                    l += &format!(" {lim}: {:.0}%", q * 100.0);
                    let d = Path::new(&a[3]).join(format!("seg{lim:02.0}"));
                    std::fs::create_dir_all(&d)?;
                    let mut w = midia::Gravador::audio(&d.join(nome), 1, midia::Formato::Wav32f, 0, 48000, None)?;
                    w.escreve(&o.iter().map(|v| v / g).collect::<Vec<_>>())?;
                    w.termina()?;
                }
                println!("{l}");
            }
        }
        // trata <modelos> <entrada> <saída>: tudo no automático
        Some("trata") => {
            let m = a[1].clone();
            let t = std::time::Instant::now();
            let p = projeto::Projeto::prepara(Path::new(&a[2]), &std::env::temp_dir().join("fg-trata"), &Default::default(), move || Ok(std::sync::Arc::new(projeto::Redes::abre(Path::new(&m))?)), &AtomicBool::new(false), &|_| {}, |e, x| eprint!("\r{e:?} {:3.0}%   ", x * 100.0))?;
            eprintln!("\n{:#?}\n{:.1}s para {:.1}s de áudio", p.diag, t.elapsed().as_secs_f32(), p.duracao());
            println!("sons: {:?}", p.eventos);
            let s = Path::new(&a[3]);
            let tipo = match s.extension().and_then(|e| e.to_str()) {
                Some("mp4" | "mov" | "mkv" | "webm") => projeto::Tipo::Video { kbps: 320, exato: false, manter_original: false },
                Some("mp3") => projeto::Tipo::Audio { formato: midia::Formato::Mp3, kbps: 320, taxa: 0 },
                Some("flac") => projeto::Tipo::Audio { formato: midia::Formato::Flac, kbps: 0, taxa: 0 },
                Some("m4a") => projeto::Tipo::Audio { formato: midia::Formato::M4a, kbps: 256, taxa: 0 },
                Some("ogg") => projeto::Tipo::Audio { formato: midia::Formato::Ogg, kbps: 0, taxa: 0 },
                Some("opus") => projeto::Tipo::Audio { formato: midia::Formato::Opus, kbps: 192, taxa: 0 },
                _ => projeto::Tipo::Audio { formato: midia::Formato::Wav24, kbps: 0, taxa: 0 },
            };
            p.exporta(&projeto::Exportacao { destino: s.into(), tipo, trecho: None, cortes: false }, &AtomicBool::new(false), |_| {})?;
        }
        // acaba <entrada> <saída.wav> <ajustes em json>: só os acabamentos, para medir quanto mudam o timbre
        Some("acaba") => {
            let x = le(Path::new(&a[1]))?;
            let aj: cadeia::Ajustes = serde_json::from_str(&a[3])?;
            struct S { x: Vec<f32>, z: Vec<f32>, n: cadeia::Curva, r: cadeia::Curva }
            impl cadeia::Fonte for S {
                fn len(&self) -> usize { self.x.len() }
                fn canais(&self) -> usize { 1 }
                fn original(&self, _: usize) -> &[f32] { &self.x }
                fn voz(&self) -> &[f32] { &self.x }
                fn estudio(&self) -> &[f32] { &self.x }
                fn sons(&self, _: usize) -> &[f32] { &self.z }
                fn ruido(&self, _: usize) -> &[f32] { &self.z }
                fn musica(&self, _: usize) -> &[f32] { &self.z }
                fn nivel(&self) -> &cadeia::Curva { &self.n }
                fn respiros(&self) -> &cadeia::Curva { &self.r }
            }
            let f = S { z: vec![0.0; x.len()], n: cadeia::curva_nivel(&x), r: cadeia::curva_respiros(&x), x };
            let g = cadeia::ganho_para(aj.alvo, cadeia::mede_lufs(&f, &aj, &[]));
            let mut o = vec![0f32; f.x.len()];
            cadeia::Mesa::nova(&aj, g).processa(&f, &[], 0, &mut o);
            cadeia::Limitador::novo(1, aj.teto).processa(&mut o);
            let mut w = midia::Gravador::audio(Path::new(&a[2]), 1, midia::Formato::Wav32f, 0, 48000, None)?;
            w.escreve(&o)?;
            w.termina()?;
        }
        _ => eprintln!("comandos: corta transcreve mede-fala lote trata acaba calibra"),
    }
    Ok(())
}
