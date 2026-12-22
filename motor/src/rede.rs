//! Execução dos modelos ONNX no processador ou na placa de vídeo (DirectML).
use anyhow::{anyhow, bail, Context, Result};
use once_cell::sync::OnceCell;
use ort::environment::Environment;
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use parking_lot::Mutex;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Disp {
    Cpu,
    Gpu,
}

static AMB: OnceCell<Environment> = OnceCell::new();

fn biblioteca() -> PathBuf {
    let nome = if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" };
    if let Ok(p) = std::env::var("FG_ORT") {
        return p.into();
    }
    let d = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    for s in ["", "ferramentas", "resources/ferramentas"] {
        let p = d.join(s).join(nome);
        if p.exists() {
            return p;
        }
    }
    nome.into()
}

fn ambiente() -> Result<&'static Environment> {
    AMB.get_or_try_init(|| {
        let b = biblioteca();
        #[cfg(windows)]
        if let Some(d) = b.parent().filter(|d| d.is_absolute()) {
            // as bibliotecas do Visual C++ ficam junto da do ONNX Runtime, e não dependem do que há no Windows
            use std::os::windows::ffi::OsStrExt;
            let w: Vec<u16> = d.as_os_str().encode_wide().chain([0]).collect();
            unsafe { windows_sys::Win32::System::LibraryLoader::SetDllDirectoryW(w.as_ptr()) };
        }
        ort::init_from(&b).map_err(|e| anyhow!("onnxruntime ({}): {e}", b.display()))?.with_name("fg").with_telemetry(false).build().map_err(|e| anyhow!("onnxruntime: {e}"))
    })
}

/// Núcleos físicos (aproximado): usar todos os lógicos deixa o computador travando e não acelera.
pub fn nucleos() -> usize {
    let l = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    if l >= 8 { l / 2 } else { l.max(1) }
}

pub enum Ent {
    F(Vec<i64>, Vec<f32>),
    I(Vec<i64>, Vec<i64>),
    I32(Vec<i64>, Vec<i32>),
    B(Vec<i64>, Vec<bool>),
}
#[derive(Debug, Clone)]
pub struct Sai {
    pub forma: Vec<usize>,
    pub f: Vec<f32>,
    pub i: Vec<i64>,
}

pub struct Rede {
    s: Mutex<Session>,
    pub disp: Disp,
    pub entradas: Vec<String>,
    pub saidas: Vec<String>,
}

fn er<E: std::fmt::Display>(e: E) -> anyhow::Error {
    anyhow!("modelo: {e}")
}

impl Rede {
    pub fn abre(p: &Path, disp: Disp, fios: usize) -> Result<Self> {
        if !p.exists() {
            bail!("modelo_ausente: {}", p.file_name().unwrap_or_default().to_string_lossy());
        }
        let mut b = Session::builder(ambiente()?).map_err(er)?.with_optimization_level(GraphOptimizationLevel::All).map_err(er)?;
        // sem espera ativa: os fios dormem entre um trecho e outro em vez de ocupar o processador à toa
        b = b.with_intra_threads(if fios == 0 { nucleos() } else { fios }).map_err(er)?.with_intra_op_spinning(false).map_err(er)?;
        if disp == Disp::Gpu {
            #[cfg(feature = "directml")]
            {
                use ort::ep::{directml::PerformancePreference, DirectML};
                b = b.with_memory_pattern(false).map_err(er)?.with_parallel_execution(false).map_err(er)?;
                b = b.with_execution_providers([DirectML::default().with_performance_preference(PerformancePreference::HighPerformance).build().error_on_failure()]).map_err(er)?;
            }
            #[cfg(not(feature = "directml"))]
            bail!("sem_placa");
        }
        let s = b.commit_from_file(p).map_err(er).with_context(|| format!("abrindo {}", p.display()))?;
        let entradas = s.inputs().iter().map(|i| i.name().to_string()).collect();
        let saidas = s.outputs().iter().map(|i| i.name().to_string()).collect();
        Ok(Self { s: Mutex::new(s), disp, entradas, saidas })
    }

    pub fn roda(&self, ent: Vec<(&str, Ent)>) -> Result<Vec<Sai>> {
        let mut v: Vec<(String, ort::session::SessionInputValue)> = Vec::with_capacity(ent.len());
        for (n, e) in ent {
            let t: ort::session::SessionInputValue = match e {
                Ent::F(s, d) => Tensor::from_array((s, d)).map_err(er)?.into(),
                Ent::I(s, d) => Tensor::from_array((s, d)).map_err(er)?.into(),
                Ent::I32(s, d) => Tensor::from_array((s, d)).map_err(er)?.into(),
                Ent::B(s, d) => Tensor::from_array((s, d)).map_err(er)?.into(),
            };
            v.push((n.to_string(), t));
        }
        let mut s = self.s.lock();
        let o = s.run(v).map_err(er)?;
        let mut r = vec![];
        for n in &self.saidas {
            let x = &o[n.as_str()];
            if let Ok((f, d)) = x.try_extract_tensor::<f32>() {
                r.push(Sai { forma: f.iter().map(|x| *x as usize).collect(), f: d.to_vec(), i: vec![] });
            } else if let Ok((f, d)) = x.try_extract_tensor::<i64>() {
                r.push(Sai { forma: f.iter().map(|x| *x as usize).collect(), f: vec![], i: d.to_vec() });
            } else if let Ok((f, d)) = x.try_extract_tensor::<i32>() {
                r.push(Sai { forma: f.iter().map(|x| *x as usize).collect(), f: vec![], i: d.iter().map(|v| *v as i64).collect() });
            } else {
                r.push(Sai { forma: vec![], f: vec![], i: vec![] });
            }
        }
        Ok(r)
    }
}
