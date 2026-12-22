//! Programas auxiliares (tradutor e voz) em processo separado: quando a tarefa acaba, a memória volta inteira.
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::time::{Duration, Instant};

pub struct Servidor {
    p: Child,
    pub porta: u16,
    ag: ureq::Agent,
}

fn porta_livre() -> Result<u16> {
    Ok(std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

impl Servidor {
    /// `monta` recebe a porta e devolve o comando. `saude` responde 200 quando o modelo terminou de carregar.
    pub fn sobe(monta: impl FnOnce(u16) -> Command, saude: &str, espera: u64, registro: &Path, cancela: &AtomicBool) -> Result<Self> {
        let porta = porta_livre()?;
        let mut c = monta(porta);
        // a saída vai para arquivo: um cano que ninguém lê enche e trava o programa
        let l = std::fs::File::create(registro)?;
        let p = c.stdin(Stdio::null()).stdout(l.try_clone()?).stderr(l).spawn().with_context(|| format!("motor_ausente: {:?}", c.get_program()))?;
        let ag = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(5))).timeout_global(Some(Duration::from_secs(1800))).proxy(None).http_status_as_error(false).build().new_agent();
        let mut s = Self { p, porta, ag };
        let t = Instant::now();
        loop {
            if cancela.load(Relaxed) {
                bail!("cancelado");
            }
            if let Ok(Some(st)) = s.p.try_wait() {
                bail!("motor_saiu: {st} {}", fim_do_registro(registro));
            }
            let r = s.ag.get(s.url(saude)).config().timeout_global(Some(Duration::from_secs(3))).build().call();
            if r.map(|r| r.status().as_u16() == 200).unwrap_or(false) {
                return Ok(s);
            }
            if t.elapsed().as_secs() > espera {
                bail!("motor_demorou: {}", fim_do_registro(registro));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    pub fn url(&self, c: &str) -> String {
        format!("http://127.0.0.1:{}{c}", self.porta)
    }
    pub fn pede(&self, caminho: &str, corpo: &Value, limite: u64) -> Result<Vec<u8>> {
        let mut r = self.ag.post(self.url(caminho)).config().timeout_global(Some(Duration::from_secs(limite))).build().header("Content-Type", "application/json").header("X-TTS-Session-ID", "fg-estudio").send(serde_json::to_vec(corpo)?).context("motor_parou")?;
        let st = r.status().as_u16();
        let b = r.body_mut().with_config().limit(1 << 30).read_to_vec().context("motor_parou")?;
        if st != 200 {
            bail!("motor {st}: {}", String::from_utf8_lossy(&b).chars().take(300).collect::<String>());
        }
        Ok(b)
    }
}
impl Drop for Servidor {
    fn drop(&mut self) {
        let _ = self.p.kill();
        let _ = self.p.wait();
    }
}
fn fim_do_registro(p: &Path) -> String {
    std::fs::read(p).map(|b| String::from_utf8_lossy(&b[b.len().saturating_sub(500)..]).replace('\n', " | ")).unwrap_or_default()
}
