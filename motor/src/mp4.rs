//! Corte de vídeo sem recompressão: lê o índice do MP4/MOV, escolhe os quadros e monta um arquivo novo
//! copiando os bytes originais. A imagem sai idêntica, bit a bit.
use anyhow::{bail, Context, Result};
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug)]
pub struct Amostra {
    pub pos: u64,
    pub tam: u32,
    pub dts: i64,
    pub pts: i64,
    pub dur: i64,
    pub chave: bool,
}

#[derive(Clone, Debug)]
pub struct Trilha {
    pub arq: PathBuf,
    pub escala: u32,
    /// em ordem de decodificação; `pts` já é o tempo de exibição (0 = começo do arquivo)
    pub am: Vec<Amostra>,
    stsd: Vec<u8>,
    tkhd: Vec<u8>,
    pub codec: [u8; 4],
}

fn u32b(b: &[u8], i: usize) -> u32 {
    u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn u64b(b: &[u8], i: usize) -> u64 {
    ((u32b(b, i) as u64) << 32) | u32b(b, i + 4) as u64
}

/// Caixas filhas de um trecho: (tipo, conteúdo, caixa inteira)
fn caixas(b: &[u8]) -> Vec<([u8; 4], &[u8], &[u8])> {
    let (mut v, mut i) = (vec![], 0);
    while i + 8 <= b.len() {
        let mut n = u32b(b, i) as usize;
        let t = [b[i + 4], b[i + 5], b[i + 6], b[i + 7]];
        let mut c = 8;
        if n == 1 && i + 16 <= b.len() {
            n = u64b(b, i + 8) as usize;
            c = 16;
        }
        if n == 0 {
            n = b.len() - i;
        }
        if n < c || i + n > b.len() {
            break;
        }
        v.push((t, &b[i + c..i + n], &b[i..i + n]));
        i += n;
    }
    v
}
fn acha<'a>(b: &'a [u8], cam: &[&[u8; 4]]) -> Option<&'a [u8]> {
    let mut a = b;
    for t in cam {
        a = caixas(a).into_iter().find(|c| &c.0 == *t)?.1;
    }
    Some(a)
}

/// Só o quadro IDR zera o decodificador; começar em outro tipo de quadro-chave embaralha a ordem de exibição.
fn entrada_limpa(f: &mut File, pos: u64, tam: u32, hevc: bool) -> Result<bool> {
    let mut o = 0u64;
    while o + 5 < tam as u64 {
        let mut h = [0u8; 5];
        f.seek(SeekFrom::Start(pos + o))?;
        f.read_exact(&mut h)?;
        let t = if hevc { (h[4] >> 1) & 63 } else { h[4] & 31 };
        if (hevc && t < 32) || (!hevc && (1..=5).contains(&t)) {
            return Ok(if hevc { t == 19 || t == 20 } else { t == 5 });
        }
        o += 4 + u32b(&h, 0) as u64;
    }
    Ok(false)
}

impl Trilha {
    pub fn abre(p: &Path) -> Result<Self> {
        let mut f = File::open(p)?;
        let tot = f.metadata()?.len();
        let (mut at, mut moov) = (0u64, None);
        while at + 8 <= tot {
            f.seek(SeekFrom::Start(at))?;
            let mut h = [0u8; 16];
            let n = f.read(&mut h)?;
            if n < 8 {
                break;
            }
            let mut s = u32b(&h, 0) as u64;
            if s == 1 {
                s = u64b(&h, 8);
            }
            if s == 0 {
                s = tot - at;
            }
            if s < 8 {
                break;
            }
            if &h[4..8] == b"moov" {
                let c = if u32b(&h, 0) == 1 { 16 } else { 8 };
                f.seek(SeekFrom::Start(at + c))?;
                let mut b = vec![0u8; (s - c) as usize];
                f.read_exact(&mut b)?;
                moov = Some(b);
                break;
            }
            at += s;
        }
        let moov = moov.context("mp4_sem_indice")?;
        let mov_escala = acha(&moov, &[b"mvhd"]).map(|b| if b[0] == 1 { u32b(b, 20) } else { u32b(b, 12) }).unwrap_or(1000).max(1);
        for (t, trak, _) in caixas(&moov) {
            if &t != b"trak" || acha(trak, &[b"mdia", b"hdlr"]).map(|h| &h[8..12] != b"vide").unwrap_or(true) {
                continue;
            }
            let mdhd = acha(trak, &[b"mdia", b"mdhd"]).context("mdhd")?;
            let escala = if mdhd[0] == 1 { u32b(mdhd, 20) } else { u32b(mdhd, 12) }.max(1);
            let stbl = acha(trak, &[b"mdia", b"minf", b"stbl"]).context("stbl")?;
            let g = |t: &[u8; 4]| acha(stbl, &[t]);
            let stsz = g(b"stsz").context("stsz")?;
            let (fixo, n) = (u32b(stsz, 4), u32b(stsz, 8) as usize);
            if n == 0 {
                bail!("mp4_fragmentado");
            }
            let tam: Vec<u32> = (0..n).map(|i| if fixo > 0 { fixo } else { u32b(stsz, 12 + 4 * i) }).collect();
            let off: Vec<u64> = match (g(b"stco"), g(b"co64")) {
                (Some(b), _) => (0..u32b(b, 4) as usize).map(|i| u32b(b, 8 + 4 * i) as u64).collect(),
                (_, Some(b)) => (0..u32b(b, 4) as usize).map(|i| u64b(b, 8 + 8 * i)).collect(),
                _ => bail!("stco"),
            };
            let stsc = g(b"stsc").context("stsc")?;
            let sc: Vec<(usize, usize)> = (0..u32b(stsc, 4) as usize).map(|i| (u32b(stsc, 8 + 12 * i) as usize, u32b(stsc, 12 + 12 * i) as usize)).collect();
            let mut pos = Vec::with_capacity(n);
            let mut k = 0;
            for (c, o) in off.iter().enumerate() {
                while k + 1 < sc.len() && sc[k + 1].0 <= c + 1 {
                    k += 1;
                }
                let mut o = *o;
                for _ in 0..sc[k].1 {
                    if pos.len() < n {
                        pos.push(o);
                        o += tam[pos.len() - 1] as u64;
                    }
                }
            }
            if pos.len() != n {
                bail!("mp4_indice_incompleto");
            }
            let mut dts = Vec::with_capacity(n);
            let mut dur = Vec::with_capacity(n);
            let stts = g(b"stts").context("stts")?;
            let mut t = 0i64;
            for i in 0..u32b(stts, 4) as usize {
                let (q, d) = (u32b(stts, 8 + 8 * i), u32b(stts, 12 + 8 * i) as i64);
                for _ in 0..q {
                    dts.push(t);
                    dur.push(d);
                    t += d;
                }
            }
            dts.resize(n, t);
            dur.resize(n, 1);
            let mut ct = vec![0i64; n];
            if let Some(b) = g(b"ctts") {
                let mut j = 0;
                for i in 0..u32b(b, 4) as usize {
                    let (q, o) = (u32b(b, 8 + 8 * i), u32b(b, 12 + 8 * i) as i32 as i64);
                    for _ in 0..q {
                        if j < n {
                            ct[j] = o;
                            j += 1;
                        }
                    }
                }
            }
            let mut chave = vec![g(b"stss").is_none(); n];
            if let Some(b) = g(b"stss") {
                for i in 0..u32b(b, 4) as usize {
                    if let Some(c) = chave.get_mut((u32b(b, 8 + 4 * i) as usize).wrapping_sub(1)) {
                        *c = true;
                    }
                }
            }
            // lista de edição: atraso inicial e corte da reordenação
            let mut desloc = 0i64;
            if let Some(e) = acha(trak, &[b"edts", b"elst"]) {
                let v1 = e[0] == 1;
                let mut vazio = 0i64;
                for i in 0..u32b(e, 4) as usize {
                    let (d, m) = if v1 { (u64b(e, 8 + 20 * i) as i64, u64b(e, 16 + 20 * i) as i64) } else { (u32b(e, 8 + 12 * i) as i64, u32b(e, 12 + 12 * i) as i32 as i64) };
                    if m < 0 {
                        vazio += d * escala as i64 / mov_escala as i64;
                    } else {
                        desloc = vazio - m;
                        break;
                    }
                }
            } else {
                desloc = -(0..n.min(64)).map(|i| dts[i] + ct[i]).min().unwrap_or(0);
            }
            // só serve de ponto de entrada o quadro-chave que nenhum quadro seguinte atravessa (GOP fechado)
            for i in 0..n {
                chave[i] = chave[i] && (i + 1..n.min(i + 33)).all(|j| dts[j] + ct[j] > dts[i] + ct[i]);
            }
            let inteira = |b: &[u8], t: &[u8; 4]| caixas(b).into_iter().find(|c| &c.0 == t).map(|c| c.2.to_vec());
            let stsd = inteira(stbl, b"stsd").context("stsd")?;
            let codec = [stsd[20], stsd[21], stsd[22], stsd[23]];
            let hevc = matches!(&codec, b"hvc1" | b"hev1" | b"dvh1" | b"dvhe");
            if hevc || matches!(&codec, b"avc1" | b"avc3") {
                for i in (0..n).filter(|i| chave[*i]).collect::<Vec<_>>() {
                    chave[i] = entrada_limpa(&mut f, pos[i], tam[i], hevc).unwrap_or(false);
                }
            }
            let am = (0..n).map(|i| Amostra { pos: pos[i], tam: tam[i], dts: dts[i], pts: dts[i] + ct[i] + desloc, dur: dur[i], chave: chave[i] }).collect();
            return Ok(Self { arq: p.to_path_buf(), escala, am, stsd, tkhd: inteira(trak, b"tkhd").context("tkhd")?, codec });
        }
        bail!("mp4_sem_video")
    }

    pub fn seg(&self, t: i64) -> f64 {
        t as f64 / self.escala as f64
    }
    pub fn fim(&self) -> i64 {
        self.am.iter().map(|a| a.pts + a.dur).max().unwrap_or(0)
    }
    /// Maior distância entre pontos de entrada, em segundos.
    pub fn maior_gop(&self) -> f64 {
        let mut k: Vec<i64> = self.am.iter().filter(|a| a.chave).map(|a| a.pts).collect();
        k.push(self.fim());
        k.windows(2).map(|w| self.seg(w[1] - w[0])).fold(0.0, f64::max)
    }

    /// Conjuntos de parâmetros (SPS/PPS/VPS) para repetir dentro do fluxo quando o codificador muda.
    fn parametros(&self) -> Vec<u8> {
        // entrada visual: 8 de cabeçalho + 78 fixos, depois as caixas
        let e = &self.stsd[16..];
        let mut v = vec![];
        if e.len() < 86 {
            return v;
        }
        let mut poe = |n: &[u8]| {
            v.extend_from_slice(&(n.len() as u32).to_be_bytes());
            v.extend_from_slice(n);
        };
        for (t, b, _) in caixas(&e[86..]) {
            if &t == b"avcC" && b.len() > 6 {
                let mut i = 6;
                for _ in 0..(b[5] & 31) {
                    let n = u16::from_be_bytes([b[i], b[i + 1]]) as usize;
                    poe(&b[i + 2..i + 2 + n]);
                    i += 2 + n;
                }
                let q = b[i];
                i += 1;
                for _ in 0..q {
                    let n = u16::from_be_bytes([b[i], b[i + 1]]) as usize;
                    poe(&b[i + 2..i + 2 + n]);
                    i += 2 + n;
                }
            } else if &t == b"hvcC" && b.len() > 23 {
                let mut i = 23;
                for _ in 0..b[22] {
                    let q = u16::from_be_bytes([b[i + 1], b[i + 2]]);
                    i += 3;
                    for _ in 0..q {
                        let n = u16::from_be_bytes([b[i], b[i + 1]]) as usize;
                        poe(&b[i + 2..i + 2 + n]);
                        i += 2 + n;
                    }
                }
            }
        }
        v
    }
}

/// Um pedaço contínuo do vídeo final, em tempo do arquivo original.
#[derive(Clone, Debug)]
pub struct Trecho {
    /// amostras copiadas (índices na ordem de decodificação)
    pub copia: Vec<usize>,
    pub ini: i64,
    pub fim: i64,
    /// quando o corte é exato: [de, até) que será regravado antes da cópia
    pub regrava: Option<(i64, i64)>,
}

#[derive(Clone, Debug, Default)]
pub struct Plano {
    pub trechos: Vec<Trecho>,
}

impl Plano {
    /// `manter`: intervalos em segundos. Sem `exato`, o começo recua até o quadro-chave e nada é regravado.
    pub fn novo(t: &Trilha, manter: &[(f64, f64)], exato: bool) -> Self {
        let tk = |s: f64| (s * t.escala as f64).round() as i64;
        let n = t.am.len();
        let fim_total = t.fim();
        let mut p = Plano::default();
        for &(a, b) in manter {
            let (a, b) = (tk(a).max(0), tk(b).min(fim_total));
            if b <= a {
                continue;
            }
            // quadro em exibição no instante `a`
            let q = t.am.iter().filter(|s| s.pts <= a).map(|s| s.pts).max().unwrap_or(0);
            let k_ant = (0..n).filter(|&i| t.am[i].chave && t.am[i].pts <= q).last();
            let k_prox = (0..n).find(|&i| t.am[i].chave && t.am[i].pts >= q);
            let (k, regrava) = match (exato, k_ant, k_prox) {
                (_, Some(i), _) if t.am[i].pts == q => (Some(i), None),
                (true, _, Some(i)) if t.am[i].pts < b => (Some(i), Some((q, t.am[i].pts))),
                (true, _, _) => (None, Some((q, b))),
                (_, Some(i), _) => (Some(i), None),
                _ => (k_prox, None),
            };
            let Some(k) = k else {
                // o trecho inteiro cabe entre dois quadros-chave
                let f = t.am.iter().filter(|s| s.pts < b).map(|s| s.pts + s.dur).max().unwrap_or(b);
                p.trechos.push(Trecho { copia: vec![], ini: q, fim: f, regrava: Some((q, f)) });
                continue;
            };
            let base = t.am[k].pts;
            let (mut copia, mut maior, mut soma) = (vec![], i64::MIN, 0i64);
            let mut i = k;
            while i < n {
                let s = &t.am[i];
                if s.pts < base {
                    // quadro que depende do grupo anterior (GOP aberto): fica de fora
                    i += 1;
                    continue;
                }
                copia.push(i);
                soma += s.dur;
                maior = maior.max(s.pts + s.dur);
                i += 1;
                // só para onde tudo o que foi decodificado também pode ser exibido sem buraco
                if maior >= b && (maior - base - soma).abs() <= s.dur / 2 {
                    break;
                }
            }
            let ini = regrava.map(|r| r.0).unwrap_or(base);
            match p.trechos.last_mut() {
                // o recuo até o quadro-chave encostou no trecho anterior: vira um só
                Some(u) if regrava.is_none() && u.regrava.map(|r| r.1 < u.fim).unwrap_or(true) && base < u.fim && !u.copia.is_empty() => {
                    let visto = *u.copia.last().unwrap();
                    let mut j = visto + 1;
                    let fim_novo = *copia.last().unwrap();
                    while j <= fim_novo {
                        u.copia.push(j);
                        j += 1;
                    }
                    u.fim = u.fim.max(maior);
                }
                _ => p.trechos.push(Trecho { copia, ini, fim: maior, regrava }),
            }
        }
        p
    }

    /// Intervalos (em segundos do original) que o vídeo final realmente mostra.
    pub fn intervalos(&self, t: &Trilha) -> Vec<(f64, f64)> {
        self.trechos.iter().map(|x| (t.seg(x.ini), t.seg(x.fim))).collect()
    }
    /// Quantos segundos seriam regravados.
    pub fn regravado(&self, t: &Trilha) -> f64 {
        self.trechos.iter().filter_map(|x| x.regrava).map(|(a, b)| t.seg(b - a)).fold(0.0, |s, x| s + x)
    }

    /// Monta o vídeo (sem áudio). `regrava(de, até, quadros)` devolve um MP4 com o pedaço recodificado.
    pub fn monta(&self, t: &Trilha, fim: &Path, cancela: &AtomicBool, mut regrava: impl FnMut(f64, f64, usize) -> Result<PathBuf>, mut prog: impl FnMut(f32)) -> Result<()> {
        struct S {
            arq: usize,
            pos: u64,
            tam: u32,
            pts: i64,
            chave: bool,
            prefixo: usize,
        }
        let mut arqs = vec![File::open(&t.arq)?];
        let mut prefixos: Vec<Vec<u8>> = vec![vec![]];
        let tem_regravado = self.trechos.iter().any(|x| x.regrava.is_some());
        if tem_regravado {
            prefixos.push(t.parametros());
        }
        let mut v: Vec<S> = vec![];
        let mut cum = 0i64;
        for x in &self.trechos {
            if let Some((a, b)) = x.regrava {
                let nq = t.am.iter().filter(|s| s.pts >= a && s.pts < b).count();
                let r = Trilha::abre(&regrava(t.seg(a), t.seg(b), nq)?)?;
                arqs.push(File::open(&r.arq)?);
                prefixos.push(r.parametros());
                let pf = prefixos.len() - 1;
                // os tempos vêm do original, então vídeo de taxa variável continua certo
                let mut orig: Vec<i64> = t.am.iter().filter(|s| s.pts >= a && s.pts < b).map(|s| s.pts).collect();
                orig.sort();
                let mut ordem: Vec<usize> = (0..r.am.len()).collect();
                ordem.sort_by_key(|&i| r.am[i].pts);
                let mut posto = vec![0; r.am.len()];
                for (k, i) in ordem.into_iter().enumerate() {
                    posto[i] = k;
                }
                for (i, s) in r.am.iter().enumerate().filter(|(i, _)| posto[*i] < orig.len()) {
                    v.push(S { arq: arqs.len() - 1, pos: s.pos, tam: s.tam, pts: cum + orig[posto[i]] - a, chave: s.chave, prefixo: if s.chave { pf } else { 0 } });
                }
            }
            for &i in &x.copia {
                let s = &t.am[i];
                v.push(S { arq: 0, pos: s.pos, tam: s.tam, pts: cum + s.pts - x.ini, chave: s.chave, prefixo: usize::from(tem_regravado && s.chave) });
            }
            cum += x.fim - x.ini;
        }
        if v.is_empty() {
            bail!("nada_para_exportar");
        }
        // dts: os próprios tempos em ordem, atrasados o mínimo para nunca passar do pts
        let mut ord: Vec<i64> = v.iter().map(|s| s.pts).collect();
        ord.sort();
        let atraso = v.iter().zip(&ord).map(|(s, d)| d - s.pts).max().unwrap_or(0).max(0);
        let mut w = BufWriter::with_capacity(4 << 20, File::create(fim)?);
        let ftyp: &[u8] = b"\0\0\0\x20ftypisom\0\0\x02\0isomiso2avc1mp41";
        w.write_all(ftyp)?;
        let total: u64 = v.iter().map(|s| s.tam as u64 + prefixos[s.prefixo].len() as u64).sum();
        w.write_all(&1u32.to_be_bytes())?;
        w.write_all(b"mdat")?;
        w.write_all(&(total + 16).to_be_bytes())?;
        let mut at = ftyp.len() as u64 + 16;
        let mut pedacos: Vec<(u64, u32)> = vec![]; // chunks: posição e nº de amostras
        let (mut buf, mut feito) = (vec![], 0u64);
        let mut i = 0;
        while i < v.len() {
            if cancela.load(Ordering::Relaxed) {
                bail!("cancelado");
            }
            // junta amostras vizinhas no arquivo de origem numa leitura só
            let mut j = i + 1;
            let mut bytes = v[i].tam as u64;
            while j < v.len() && j - i < 64 && v[j].arq == v[i].arq && v[j].pos == v[j - 1].pos + v[j - 1].tam as u64 && v[j].prefixo == 0 && bytes < 16 << 20 {
                bytes += v[j].tam as u64;
                j += 1;
            }
            let pf = &prefixos[v[i].prefixo];
            pedacos.push((at, (j - i) as u32));
            w.write_all(pf)?;
            buf.resize(bytes as usize, 0);
            let f = &mut arqs[v[i].arq];
            f.seek(SeekFrom::Start(v[i].pos))?;
            f.read_exact(&mut buf)?;
            w.write_all(&buf)?;
            at += pf.len() as u64 + bytes;
            feito += bytes;
            prog((feito as f64 / total as f64) as f32);
            i = j;
        }

        // ---- moov
        fn cx(t: &[u8; 4], c: Vec<u8>) -> Vec<u8> {
            let mut v = Vec::with_capacity(c.len() + 8);
            v.extend_from_slice(&((c.len() + 8) as u32).to_be_bytes());
            v.extend_from_slice(t);
            v.extend(c);
            v
        }
        fn ct(ver: u8, xs: &[u32]) -> Vec<u8> {
            let mut v = vec![ver, 0, 0, 0];
            for x in xs {
                v.extend_from_slice(&x.to_be_bytes());
            }
            v
        }
        fn rle(it: impl Iterator<Item = u32>) -> Vec<u32> {
            let mut v: Vec<u32> = vec![0];
            for x in it {
                let n = v.len();
                if n >= 3 && v[n - 1] == x {
                    v[n - 2] += 1;
                } else {
                    v.push(1);
                    v.push(x);
                    v[0] += 1;
                }
            }
            v
        }
        let mut durs: Vec<u32> = ord.windows(2).map(|w| (w[1] - w[0]).max(0) as u32).collect();
        durs.push((cum - ord.last().unwrap()).max(1) as u32);
        let dur_mid = cum + atraso;
        let stts = cx(b"stts", ct(0, &rle(durs.into_iter())));
        let ctts = cx(b"ctts", ct(0, &rle(v.iter().zip(&ord).map(|(s, d)| (s.pts - d + atraso) as u32))));
        let ks: Vec<u32> = v.iter().enumerate().filter(|(_, s)| s.chave).map(|(i, _)| i as u32 + 1).collect();
        let stss = cx(b"stss", ct(0, &[&[ks.len() as u32][..], &ks].concat()));
        let ts: Vec<u32> = v.iter().map(|s| s.tam + prefixos[s.prefixo].len() as u32).collect();
        let stsz = cx(b"stsz", ct(0, &[&[0, ts.len() as u32][..], &ts].concat()));
        let mut sc = vec![0u32];
        let mut ult = 0;
        for (i, p) in pedacos.iter().enumerate() {
            if p.1 != ult {
                sc.extend([i as u32 + 1, p.1, 1]);
                sc[0] += 1;
                ult = p.1;
            }
        }
        let stsc = cx(b"stsc", ct(0, &sc));
        let mut co = ct(0, &[pedacos.len() as u32]);
        for p in &pedacos {
            co.extend_from_slice(&p.0.to_be_bytes());
        }
        let stbl = cx(b"stbl", [t.stsd.clone(), stts, ctts, stss, stsc, stsz, cx(b"co64", co)].concat());
        let dinf = cx(b"dinf", cx(b"dref", [ct(0, &[1]), cx(b"url ", vec![0, 0, 0, 1])].concat()));
        let minf = cx(b"minf", [cx(b"vmhd", vec![0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]), dinf, stbl].concat());
        let mut hd = ct(0, &[0]);
        hd.extend_from_slice(b"vide\0\0\0\0\0\0\0\0\0\0\0\0VideoHandler\0");
        let mut md = vec![1, 0, 0, 0];
        md.extend([0u8; 16]);
        md.extend_from_slice(&t.escala.to_be_bytes());
        md.extend_from_slice(&dur_mid.to_be_bytes());
        md.extend_from_slice(&[0x55, 0xc4, 0, 0]);
        let mdia = cx(b"mdia", [cx(b"mdhd", md), cx(b"hdlr", hd), minf].concat());
        let mut el = vec![1, 0, 0, 0, 0, 0, 0, 1];
        el.extend_from_slice(&cum.to_be_bytes());
        el.extend_from_slice(&atraso.to_be_bytes());
        el.extend_from_slice(&[0, 1, 0, 0]);
        // cabeçalho da trilha: guarda matriz (rotação) e tamanho do original, com a duração nova
        let v1 = self_versao(&t.tkhd);
        let cauda = if v1 { &t.tkhd[8 + 36..] } else { &t.tkhd[8 + 24..] };
        let mut tk = vec![1, 0, 0, 7];
        tk.extend([0u8; 16]);
        tk.extend_from_slice(&1u32.to_be_bytes());
        tk.extend_from_slice(&[0; 4]);
        tk.extend_from_slice(&cum.to_be_bytes());
        tk.extend_from_slice(cauda);
        let trak = cx(b"trak", [cx(b"tkhd", tk), cx(b"edts", cx(b"elst", el)), mdia].concat());
        let mut mv = vec![1, 0, 0, 0];
        mv.extend([0u8; 16]);
        mv.extend_from_slice(&t.escala.to_be_bytes());
        mv.extend_from_slice(&cum.to_be_bytes());
        mv.extend_from_slice(&[0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        for x in [0x10000u32, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000, 0, 0, 0, 0, 0, 0, 2] {
            mv.extend_from_slice(&x.to_be_bytes());
        }
        w.write_all(&cx(b"moov", [cx(b"mvhd", mv), trak].concat()))?;
        w.flush()?;
        Ok(())
    }
}

fn self_versao(tkhd: &[u8]) -> bool {
    tkhd.get(8) == Some(&1)
}
