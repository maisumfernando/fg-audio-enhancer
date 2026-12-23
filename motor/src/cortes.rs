//! Sugestões de corte: silêncios, respirações, hesitações, muletas, repetições e recomeços.
//! Nada é cortado sem passar por aqui como item que a pessoa pode ligar ou desligar.
use crate::dsp::*;
use crate::fala::Palavra;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motivo {
    Silencio,
    Respiro,
    Hesitacao,
    Muleta,
    Repeticao,
    Recomeco,
    Manual,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: u32,
    pub ini: f64,
    pub fim: f64,
    pub motivo: Motivo,
    pub txt: String,
    pub ativo: bool,
    /// índices das palavras cobertas [de, até)
    pub pal: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Regras {
    pub silencios: bool,
    /// silêncio a partir de quantos segundos vira corte
    pub min_silencio: f64,
    /// respiro deixado depois da última palavra e antes da próxima
    pub folga_depois: f64,
    pub folga_antes: f64,
    pub respiros: bool,
    pub hesitacoes: bool,
    pub muletas: bool,
    pub repeticoes: bool,
    pub recomecos: bool,
    /// quão abaixo da fala um som precisa estar para contar como silêncio, em dB
    pub sensibilidade: f32,
    /// palavras extras que a pessoa quer tratar como muleta
    pub extras: Vec<String>,
    pub idioma: String,
}
impl Default for Regras {
    fn default() -> Self {
        Self { silencios: true, min_silencio: 0.55, folga_depois: 0.14, folga_antes: 0.10, respiros: true, hesitacoes: true, muletas: true, repeticoes: true, recomecos: true, sensibilidade: 32.0, extras: vec![], idioma: "pt".into() }
    }
}

/// Um "ééé" ou "hummm" mais comprido que isto, em segundos, já é tratado como fala.
const MAX_HESITACAO: f64 = 1.6;

/// Muletas certas (saem por padrão) e duvidosas (só aparecem como sugestão).
fn lexico(id: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match id.get(..2).unwrap_or("pt") {
        "en" => (&["um", "uh", "uhm", "erm", "hmm", "mm", "you know", "i mean"], &["like", "so", "well", "okay", "right", "basically", "actually"]),
        "es" => (&["eh", "em", "ehm", "mmm", "este", "o sea"], &["bueno", "pues", "vale", "entonces", "digamos", "sabes", "verdad", "no"]),
        "fr" => (&["euh", "heu", "hum", "ben", "bah"], &["du coup", "genre", "quoi", "voilà", "en fait", "donc", "bon"]),
        "de" => (&["äh", "ähm", "öh", "hm", "ehm"], &["halt", "also", "naja", "ne", "genau", "sozusagen"]),
        "it" => (&["ehm", "eh", "mmm", "uhm"], &["cioè", "allora", "insomma", "diciamo", "tipo", "praticamente"]),
        _ => (&["né", "ah", "ahn", "ãh", "ã", "hã", "eh", "ehh", "éé", "ééé", "hum", "hmm", "uhum", "tá", "tá bom", "sabe", "entendeu", "é"], &["então", "tipo", "assim", "aí", "bom", "beleza", "ok", "certo", "olha", "enfim", "basicamente", "digamos"]),
    }
}

pub fn norma(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || *c == '\'').flat_map(|c| c.to_lowercase()).collect()
}
fn fecha(s: &str) -> bool {
    s.ends_with(['.', '!', '?', '…', '。', '？', '！'])
}
fn pausa_escrita(s: &str) -> bool {
    fecha(s) || s.ends_with([',', ';', ':'])
}

/// Sons sem palavra entre as falas: (início, fim, tem voz sonora).
fn sons_soltos(voz: &[f32], pal: &[Palavra], sens: f32) -> Vec<(f64, f64, bool)> {
    let p = 480;
    let e = envelope_db(voz, p);
    if e.is_empty() {
        return vec![];
    }
    let mut g = voz.to_vec();
    Biquad::passa_alta(85.0, 0.707, 48000.0).aplica(&mut g);
    Biquad::passa_baixa(500.0, 0.707, 48000.0).aplica(&mut g);
    Biquad::passa_baixa(500.0, 0.707, 48000.0).aplica(&mut g);
    let s = envelope_db(&g, p);
    let topo = percentil(&e, 95.0);
    let topo_s = percentil(&s, 95.0);
    // respirações ficam mais baixas que a fala: o limite aqui é mais sensível
    let lim = topo - sens - 12.0;
    let mut v = vec![];
    let mut faixas = vec![(0.0, pal.first().map(|p| p.ini).unwrap_or(e.len() as f64 / 100.0))];
    for w in pal.windows(2) {
        faixas.push((w[0].fim, w[1].ini));
    }
    if let Some(u) = pal.last() {
        faixas.push((u.fim, e.len() as f64 / 100.0));
    }
    for (a, b) in faixas {
        let (a, b) = (((a + 0.04) * 100.0) as usize, ((b - 0.03).max(0.0) * 100.0) as usize);
        let mut i = a;
        while i < b.min(e.len()) {
            if e[i] <= lim {
                i += 1;
                continue;
            }
            let ini = i;
            let mut furo = 0;
            let mut fim = i;
            while i < b.min(e.len()) && furo < 6 {
                if e[i] > lim {
                    fim = i;
                    furo = 0;
                } else {
                    furo += 1;
                }
                i += 1;
            }
            let n = fim + 1 - ini;
            if n >= 9 {
                let voz = (ini..=fim).filter(|k| s[*k] > topo_s - 20.0).count();
                v.push((ini as f64 / 100.0, (fim + 1) as f64 / 100.0, voz * 2 > n));
            }
        }
    }
    v
}

pub fn sugere(voz: &[f32], pal: &[Palavra], r: &Regras) -> Vec<Item> {
    // sem as palavras, fala e hesitação seriam a mesma coisa
    if pal.is_empty() {
        return vec![];
    }
    let mut v: Vec<Item> = vec![];
    let n = pal.len();
    let w: Vec<String> = pal.iter().map(|p| norma(&p.txt)).collect();
    let mut usado = vec![false; n];
    let trecho = |a: usize, b: usize| pal[a..b].iter().map(|p| p.txt.as_str()).collect::<Vec<_>>().join(" ");
    let mut poe = |a: usize, b: usize, m: Motivo, ativo: bool, usado: &mut Vec<bool>| {
        usado[a..b].iter_mut().for_each(|u| *u = true);
        v.push(Item { id: 0, ini: pal[a].ini, fim: pal[b - 1].fim, motivo: m, txt: trecho(a, b), ativo, pal: Some((a, b)) });
    };
    let pausa = |i: usize| if i == 0 { 9.0 } else if i >= n { 9.0 } else { pal[i].ini - pal[i - 1].fim };

    // recomeços: um trecho abandonado que volta logo depois, quase igual
    if r.recomecos {
        let mut i = 0;
        while i + 3 < n {
            let comeco = i == 0 || fecha(&pal[i - 1].txt) || pausa(i) > 0.22 || pausa_escrita(&pal[i - 1].txt);
            let mut achou = None;
            if comeco {
                for j in (i + 2)..(i + 46).min(n.saturating_sub(1)) {
                    if pal[j].ini - pal[i].ini > 28.0 {
                        break;
                    }
                    let k = (0..8).take_while(|k| i + k < j && j + k < n && w[i + k] == w[j + k] && !w[i + k].is_empty()).count();
                    if k < 2 || (k < 3 && (j - i > 5 || pausa(j) < 0.25)) {
                        continue;
                    }
                    if !(pausa(j) > 0.18 || pausa_escrita(&pal[j - 1].txt) || k >= 4) {
                        continue;
                    }
                    let a = &w[i..j];
                    let b = &w[j..(j + a.len() + 2).min(n)];
                    let sem = lcs(a, b) as f64 / a.len() as f64;
                    let inacabado = !fecha(&pal[j - 1].txt);
                    // frase completa e só parecida costuma ser paralelismo de propósito
                    if sem >= 0.6 || (inacabado && k >= 3 && a.len() <= k + 4) {
                        let ativo = sem >= 0.85 || (inacabado && sem >= 0.55) || (inacabado && pausa(j) > 0.45);
                        achou = Some((j, ativo));
                        break;
                    }
                }
            }
            if let Some((j, ativo)) = achou {
                // uma repetição grudada de até três palavras é tratada logo abaixo como repetição
                if j - i > 3 {
                    poe(i, j, Motivo::Recomeco, ativo, &mut usado);
                    i = j;
                    continue;
                }
            }
            i += 1;
        }
    }
    if r.repeticoes {
        let enfase = ["muito", "bem", "não", "sim", "very", "really", "no", "muy", "très", "sehr", "so", "ha", "blá", "bla"];
        let mut i = 0;
        while i + 1 < n {
            if usado[i] {
                i += 1;
                continue;
            }
            let mut achou = 0;
            for k in (1..=5).rev() {
                if i + 2 * k <= n && (0..k).all(|q| w[i + q] == w[i + k + q] && !w[i + q].is_empty() && !usado[i + q]) {
                    achou = k;
                    break;
                }
            }
            if achou > 0 {
                let num = w[i].chars().all(|c| c.is_ascii_digit());
                let ativo = !(num || (achou == 1 && enfase.contains(&w[i].as_str())) || fecha(&pal[i + achou - 1].txt));
                poe(i, i + achou, Motivo::Repeticao, ativo, &mut usado);
                i += achou;
                continue;
            }
            // palavra começada e refeita: "impre- impressora"
            let (a, b) = (&w[i], &w[i + 1]);
            if a.chars().count() >= 2 && a.len() < b.len() && b.starts_with(a.as_str()) && (pal[i].txt.ends_with('-') || pal[i].txt.ends_with('…') || (pal[i].conf < 0.6 && a.chars().count() >= 3)) {
                poe(i, i + 1, Motivo::Repeticao, true, &mut usado);
            }
            i += 1;
        }
    }
    if r.muletas {
        let (certas, talvez) = lexico(&r.idioma);
        let extras: Vec<Vec<String>> = r.extras.iter().map(|s| s.split_whitespace().map(norma).collect()).filter(|v: &Vec<String>| !v.is_empty()).collect();
        for i in 0..n {
            if usado[i] {
                continue;
            }
            let bate = |s: &str| -> usize {
                let p: Vec<&str> = s.split(' ').collect();
                if i + p.len() <= n && p.iter().enumerate().all(|(k, q)| w[i + k] == *q && !usado[i + k]) { p.len() } else { 0 }
            };
            let ex = extras.iter().map(|e| if i + e.len() <= n && e.iter().enumerate().all(|(k, q)| w[i + k] == *q) { e.len() } else { 0 }).max().unwrap_or(0);
            let c = certas.iter().map(|s| bate(s)).max().unwrap_or(0);
            let t = talvez.iter().map(|s| bate(s)).max().unwrap_or(0);
            let k = ex.max(c).max(t);
            if k == 0 {
                continue;
            }
            let ant = i == 0 || pausa_escrita(&pal[i - 1].txt) || pausa(i) > 0.12;
            let dep = pausa_escrita(&pal[i + k - 1].txt) || pausa(i + k) > 0.12;
            // "é" e parecidas só contam quando estão soltas; grudadas, são parte da frase
            let solta = ant && dep;
            let encostada = ant || dep;
            if ex > 0 {
                poe(i, i + k, Motivo::Muleta, true, &mut usado);
            } else if c >= t && c > 0 {
                let ambigua = matches!(w[i].as_str(), "é" | "tá" | "sabe" | "entendeu" | "ah" | "este" | "i" | "you" | "eh") && k <= 2;
                if solta || (!ambigua && encostada) {
                    poe(i, i + k, Motivo::Muleta, true, &mut usado);
                }
            } else if solta {
                poe(i, i + k, Motivo::Muleta, false, &mut usado);
            }
        }
    }
    let soltos = sons_soltos(voz, pal, r.sensibilidade);
    // voz demais num vão sem palavras é fala que a transcrição não entendeu, e fala nunca sai sozinha
    let fala_solta = |a: f64, b: f64| {
        let i = pal.partition_point(|p| p.ini < a);
        let (x, y) = (if i > 0 { pal[i - 1].fim } else { 0.0 }, pal.get(i).map(|p| p.ini).unwrap_or(f64::MAX));
        b - a > MAX_HESITACAO || soltos.iter().filter(|s| s.2 && s.0 >= x - 0.01 && s.1 <= y + 0.01).map(|s| s.1 - s.0).sum::<f64>() > MAX_HESITACAO
    };
    for &(a, b, sonoro) in &soltos {
        let (m, lig) = if sonoro { (Motivo::Hesitacao, r.hesitacoes) } else { (Motivo::Respiro, r.respiros) };
        if lig && b - a > 0.09 {
            v.push(Item { id: 0, ini: a, fim: b, motivo: m, txt: String::new(), ativo: !fala_solta(a, b), pal: None });
        }
    }
    if r.silencios {
        let fim = voz.len() as f64 / 48000.0;
        let mut ilhas: Vec<(f64, f64)> = pal.iter().map(|p| (p.ini, p.fim)).collect();
        // som que não é palavra e que a pessoa não pediu para tirar conta como conteúdo
        ilhas.extend(soltos.iter().filter(|s| (s.2 && !r.hesitacoes) || fala_solta(s.0, s.1)).map(|s| (s.0, s.1)));
        ilhas.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut ant = 0.0;
        for (a, b) in ilhas.into_iter().chain([(fim, fim)]) {
            if a - ant >= r.min_silencio {
                v.push(Item { id: 0, ini: ant, fim: a, motivo: Motivo::Silencio, txt: String::new(), ativo: true, pal: None });
            }
            ant = b.max(ant);
        }
    }
    v.sort_by(|a, b| a.ini.total_cmp(&b.ini).then(b.fim.total_cmp(&a.fim)));
    for (i, x) in v.iter_mut().enumerate() {
        x.id = i as u32 + 1;
    }
    v
}

/// A frase volta logo depois, quase igual? Só nesse caso a sugestão da IA já vem ligada.
pub fn repetida(frase: &str, depois: &str) -> bool {
    let p = |s: &str| s.split_whitespace().map(norma).filter(|w| !w.is_empty()).collect::<Vec<_>>();
    let (a, b) = (p(frase), p(depois));
    a.len() >= 3 && lcs(&a, &b[..b.len().min(a.len() * 2 + 4)]) * 2 >= a.len()
}

fn lcs(a: &[String], b: &[String]) -> usize {
    let mut d = vec![0usize; b.len() + 1];
    for x in a {
        let mut p = 0;
        for (j, y) in b.iter().enumerate() {
            let t = d[j + 1];
            d[j + 1] = if x == y { p + 1 } else { d[j + 1].max(d[j]) };
            p = t;
        }
    }
    d[b.len()]
}

/// Transforma os itens ligados na lista final de cortes, com as folgas e sem encostar no que fica.
/// `protege`: trechos que a pessoa mandou manter (um bipe no meio do silêncio, por exemplo).
pub fn calcula(itens: &[Item], pal: &[Palavra], r: &Regras, dur: f64, protege: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let ativos: Vec<&Item> = itens.iter().filter(|i| i.ativo).collect();
    let mut fora = vec![false; pal.len()];
    for i in &ativos {
        if let Some((a, b)) = i.pal {
            fora[a.min(pal.len())..b.min(pal.len())].iter_mut().for_each(|f| *f = true);
        }
    }
    // o que fica: palavras mantidas e sons soltos que não foram marcados
    let mut ilhas: Vec<(f64, f64)> = pal.iter().zip(&fora).filter(|x| !x.1).map(|x| (x.0.ini, x.0.fim)).collect();
    ilhas.extend(itens.iter().filter(|i| !i.ativo && matches!(i.motivo, Motivo::Hesitacao | Motivo::Respiro)).map(|i| (i.ini, i.fim)));
    ilhas.extend(protege);
    ilhas.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut c: Vec<(f64, f64)> = vec![];
    let mut ant = 0.0f64;
    let fim_ilhas = [(dur, dur)];
    for &(a, b) in ilhas.iter().chain(&fim_ilhas) {
        if a > ant {
            let dentro: Vec<&&Item> = ativos.iter().filter(|i| i.motivo != Motivo::Manual && i.ini < a - 0.005 && i.fim > ant + 0.005).collect();
            if !dentro.is_empty() {
                let (borda_ini, borda_fim) = (ant <= 0.0, a >= dur);
                let vao = a - ant;
                let mut fd = if borda_ini { 0.0 } else { r.folga_depois };
                let mut fa = if borda_fim { 0.0 } else { r.folga_antes };
                // a folga não pode trazer de volta um pedaço do que saiu
                for i in dentro.iter().filter(|i| i.motivo != Motivo::Silencio) {
                    fd = fd.min((i.ini - ant - 0.015).max(0.0));
                    fa = fa.min((a - i.fim - 0.015).max(0.0));
                }
                if fd + fa < vao - 0.03 {
                    c.push((ant + fd, a - fa));
                }
            }
        }
        ant = ant.max(b);
    }
    c.extend(ativos.iter().filter(|i| i.motivo == Motivo::Manual).map(|i| (i.ini, i.fim)));
    une(c, dur)
}

pub fn une(mut c: Vec<(f64, f64)>, dur: f64) -> Vec<(f64, f64)> {
    c.retain(|x| x.1 > x.0);
    c.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut r: Vec<(f64, f64)> = vec![];
    for (a, b) in c {
        let (a, b) = (a.max(0.0), b.min(dur));
        match r.last_mut() {
            Some(u) if a <= u.1 + 0.02 => u.1 = u.1.max(b),
            _ if b > a => r.push((a, b)),
            _ => {}
        }
    }
    r
}

/// O que fica dentro de [de, até) depois dos cortes.
pub fn restante(cortes: &[(f64, f64)], de: f64, ate: f64) -> Vec<(f64, f64)> {
    let mut v = vec![];
    let mut t = de;
    for &(a, b) in cortes {
        if b <= de || a >= ate {
            continue;
        }
        if a > t {
            v.push((t, a.min(ate)));
        }
        t = t.max(b);
    }
    if t < ate {
        v.push((t, ate));
    }
    v.retain(|x| x.1 - x.0 > 0.02);
    v
}

#[cfg(test)]
mod testes {
    use super::*;
    /// "palavra palavra |0.8 palavra": `|x` abre uma pausa de x segundos
    fn monta(s: &str) -> (Vec<f32>, Vec<Palavra>) {
        let (mut t, mut v) = (0.3f64, vec![]);
        for p in s.split_whitespace() {
            if let Some(x) = p.strip_prefix('|') {
                t += x.parse::<f64>().unwrap();
                continue;
            }
            let d = 0.08 + 0.05 * p.chars().count() as f64;
            v.push(Palavra { ini: t, fim: t + d, txt: p.into(), conf: 0.99 });
            t += d + 0.02;
        }
        let n = ((t + 0.5) * 48000.0) as usize;
        let mut x = vec![0f32; n];
        for p in &v {
            for i in (p.ini * 48000.0) as usize..(p.fim * 48000.0) as usize {
                x[i] = (i as f32 * 2.0 * std::f32::consts::PI * 150.0 / 48000.0).sin() * 0.2;
            }
        }
        (x, v)
    }
    fn acha(s: &str) -> Vec<(Motivo, String, bool)> {
        let (x, p) = monta(s);
        sugere(&x, &p, &Regras::default()).into_iter().filter(|i| i.motivo != Motivo::Silencio).map(|i| (i.motivo, i.txt, i.ativo)).collect()
    }
    #[test]
    fn repeticao_e_palavra_refeita() {
        assert_eq!(acha("Eu eu quero mostrar a impre- impressora nova"), vec![(Motivo::Repeticao, "Eu".into(), true), (Motivo::Repeticao, "impre-".into(), true)]);
        assert_eq!(acha("Isso é muito muito bom"), vec![(Motivo::Repeticao, "muito".into(), false)]);
        assert_eq!(acha("para configurar o para configurar o roteador basta"), vec![(Motivo::Repeticao, "para configurar o".into(), true)]);
    }
    #[test]
    fn recomeco_de_frase() {
        let r = acha("Primeiro você abre as configurações do |0.7 Primeiro você abre as configurações da televisão e procura a rede.");
        assert_eq!(r, vec![(Motivo::Recomeco, "Primeiro você abre as configurações do".into(), true)]);
        // paralelismo de propósito não pode sair sozinho
        let r = acha("Você pode usar no celular. |0.3 Você pode usar na televisão da sala.");
        assert!(r.iter().all(|x| !x.2), "{r:?}");
        let r = acha("A impressora imprime em preto. |0.3 O celular carrega em uma hora e a bateria dura o dia todo.");
        assert!(r.is_empty(), "{r:?}");
        // três tentativas: só a última fica
        let (x, p) = monta("Hoje eu vou mostrar como |0.6 hoje eu vou mostrar como instalar |0.6 hoje eu vou mostrar como instalar a impressora.");
        let it = sugere(&x, &p, &Regras::default());
        let c = calcula(&it, &p, &Regras::default(), x.len() as f64 / 48000.0, &[]);
        let fica: Vec<&str> = p.iter().filter(|q| !c.iter().any(|k| q.ini >= k.0 - 0.01 && q.fim <= k.1 + 0.01)).map(|q| q.txt.as_str()).collect();
        assert_eq!(fica.join(" "), "hoje eu vou mostrar como instalar a impressora.");
    }
    #[test]
    fn muletas_soltas() {
        assert_eq!(acha("A tela ficou boa, né? |0.2 E o som também."), vec![(Motivo::Muleta, "né?".into(), true)]);
        assert!(acha("A câmera é boa e está no lugar").is_empty());
        assert_eq!(acha("A câmera |0.3 é |0.4 boa"), vec![(Motivo::Muleta, "é".into(), true)]);
        assert_eq!(acha("Tem cor viva. |0.3 Então, |0.2 vamos ligar"), vec![(Motivo::Muleta, "Então,".into(), false)]);
    }
    #[test]
    fn sugestao_da_ia_so_liga_se_repete() {
        assert!(repetida("Primeiro aperte o botão de energia e espere", "Primeiro, aperte o botão de energia e espere a luz verde parar de piscar."));
        assert!(!repetida("Olha só,", "a impressora chegou, e hoje ela vai funcionar sem fio"));
        assert!(!repetida("A tela ficou muito boa.", "O som também melhorou bastante com o ajuste novo."));
    }
    #[test]
    fn fala_nao_transcrita_nunca_sai() {
        let (x, mut p) = monta("Liga a televisão |0.4 e procura a rede da sua casa |0.6 depois espera um pouco");
        let tirada = p.drain(3..10).collect::<Vec<_>>();
        let r = Regras::default();
        let c = calcula(&sugere(&x, &p, &r), &p, &r, x.len() as f64 / 48000.0, &[]);
        assert!(tirada.iter().all(|q| c.iter().all(|k| k.1 <= q.ini + 0.02 || k.0 >= q.fim - 0.02)), "{c:?} {tirada:?}");
        // e um "ééé" curto continua saindo
        let (x, mut p) = monta("Liga a televisão |0.3 éééééé |0.3 depois espera um pouco");
        let e = p.remove(3);
        let c = calcula(&sugere(&x, &p, &r), &p, &r, x.len() as f64 / 48000.0, &[]);
        assert!(c.iter().any(|k| k.0 <= e.ini && k.1 >= e.fim), "{c:?} {e:?}");
    }
    #[test]
    fn folgas_e_restante() {
        let (x, p) = monta("Liga a televisão |1.5 e espera um pouco");
        let (r, dur) = (Regras::default(), x.len() as f64 / 48000.0);
        let it = sugere(&x, &p, &r);
        let c = calcula(&it, &p, &r, dur, &[]);
        let k = c.iter().find(|k| k.0 > p[2].fim && k.1 < p[3].ini).unwrap();
        assert!((k.0 - p[2].fim - r.folga_depois).abs() < 1e-6 && (p[3].ini - k.1 - r.folga_antes).abs() < 1e-6);
        let f = restante(&c, 0.0, dur);
        assert!(p.iter().all(|q| f.iter().any(|i| q.ini >= i.0 && q.fim <= i.1)));
        let tot: f64 = f.iter().map(|i| i.1 - i.0).sum::<f64>() + c.iter().map(|i| i.1 - i.0).sum::<f64>();
        assert!((tot - dur).abs() < 1e-6);
    }
}
