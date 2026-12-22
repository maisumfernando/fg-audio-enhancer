"""Dá nota objetiva a cada modelo e gera a tabela."""
import glob, json, os, sys, subprocess
import numpy as np, soundfile as sf
from concurrent.futures import ProcessPoolExecutor
from scipy.signal import resample_poly

SR = 48000
dados, saidas, destino = sys.argv[1:4]
os.makedirs(destino, exist_ok=True)


def r16(x): return resample_poly(x, 1, 3).astype(np.float32)


def alinha(ref, y):
    """alguns modelos atrasam alguns ms; alinha antes das notas que comparam amostra a amostra"""
    n = 1 << 18; a, b = np.fft.rfft(ref[:n // 2], n), np.fft.rfft(y[:n // 2], n)
    c = np.fft.irfft(b * np.conj(a), n); m = 4800
    k = int(np.argmax(np.abs(np.concatenate([c[-m:], c[:m]])))) - m
    return (np.concatenate([y[k:], np.zeros(k, y.dtype)]) if k > 0 else np.concatenate([np.zeros(-k, y.dtype), y[:k]]) if k < 0 else y), k


def lsd(a, b):
    from scipy.signal import stft
    A, B = [np.log10(np.abs(stft(v, SR, nperseg=2048, noverlap=1536)[2]) ** 2 + 1e-9) for v in (a, b)]
    e = A.max(0) > A.max() - 5
    return float(np.sqrt(((A - B) ** 2).mean(0))[e].mean())


def f0(x):
    import pyworld
    f, _ = pyworld.harvest(r16(x).astype(np.float64), 16000, f0_floor=60, f0_ceil=400); return f


def uma(arg):
    m, nome = arg
    from pesq import pesq
    from pystoi import stoi
    if not os.path.exists(f"{saidas}/{m}/{nome}.wav"): return dict(modelo=m, clipe=nome, erro=1)
    lim, _ = sf.read(f"{dados}/limpo/{nome}.wav", dtype="float32"); y, _ = sf.read(f"{saidas}/{m}/{nome}.wav", dtype="float32")
    if not np.isfinite(y).all() or np.abs(y).max() < 1e-5: return dict(modelo=m, clipe=nome, erro=1)
    y, atraso = alinha(lim, y)
    d = dict(modelo=m, clipe=nome, atraso=atraso)
    try: d["pesq"] = pesq(16000, r16(lim), r16(y), "wb")
    except Exception: d["pesq"] = np.nan
    d["estoi"] = stoi(lim, y, SR, extended=True)
    a = (lim * y).sum() / (lim ** 2).sum(); e = y - a * lim; d["sisdr"] = float(10 * np.log10(((a * lim) ** 2).sum() / ((e ** 2).sum() + 1e-12)))
    y2 = y * np.sqrt((lim ** 2).sum() / (y ** 2).sum()); d["lsd"] = lsd(lim, y2)
    fa, fb = f0(lim), f0(y); n = min(len(fa), len(fb)); fa, fb = fa[:n], fb[:n]; v = (fa > 0) & (fb > 0)
    d["tom_err"] = float((np.abs(1200 * np.log2(fb[v] / fa[v])) > 50).mean() * 100) if v.sum() > 10 else 100.0
    # corpo da voz: energia 80-300 Hz em relação ao limpo; pausas: ruído que sobrou quando ninguém fala
    P = lambda s, lo, hi: 10 * np.log10((np.abs(np.fft.rfft(s))[int(lo * len(s) / SR): int(hi * len(s) / SR)] ** 2).sum() + 1e-9)
    d["grave_db"] = float(P(y2, 80, 300) - P(lim, 80, 300)); d["agudo_db"] = float(P(y2, 6000, 14000) - P(lim, 6000, 14000))
    q = SR // 50; E = lambda s: 10 * np.log10((s[: len(s) // q * q].reshape(-1, q) ** 2).mean(1) + 1e-12)
    el, ey = E(lim), E(y2); p = el < np.percentile(el, 97) - 38
    d["pausa_db"] = float(np.median(ey[p]) - np.percentile(ey, 97)) if p.sum() > 5 else np.nan
    return d


def dnsmos():
    import onnxruntime as ort
    s = ort.InferenceSession(os.environ.get("DNSMOS", "/tmp/dnsmos.onnx"), providers=["CPUExecutionProvider"]); T = int(9.01 * 16000)
    ps, pb, po = np.poly1d([-0.08397278, 1.22083953, 0.0052439]), np.poly1d([-0.13166888, 1.60915514, -0.39604546]), np.poly1d([-0.06766283, 1.11546468, 0.04602535])
    def f(x):
        x = r16(x); x = np.resize(x, max(len(x), T)); r = []
        for i in range(0, len(x) - T + 1, 16000): r.append(s.run(None, {"input_1": x[i:i + T][None]})[0][0])
        a = np.mean(r, 0); return ps(a[0]), pb(a[1]), po(a[2])
    return f


def main():
    import pandas as pd
    ms = sorted(os.path.basename(p) for p in glob.glob(f"{saidas}/*") if glob.glob(p + "/*.wav")); itens = [i["nome"] for i in json.load(open(f"{dados}/itens.json"))]
    with ProcessPoolExecutor() as ex: L = list(ex.map(uma, [(m, n) for m in ms for n in itens], chunksize=4))
    D = dnsmos()
    import torch
    from distillmos import ConvTransformerSQAModel
    dm = ConvTransformerSQAModel().eval()
    from resemblyzer import VoiceEncoder, preprocess_wav
    _tl = torch.load; torch.load = lambda *a, **k: _tl(*a, **{**k, "weights_only": False})
    enc = VoiceEncoder("cpu", verbose=False)
    import sherpa_onnx
    p = glob.glob(os.environ.get("PARAKEET", "/tmp/parakeet") + "/*/encoder*.onnx")[0]; b = os.path.dirname(p)
    asr = sherpa_onnx.OfflineRecognizer.from_transducer(encoder=p, decoder=glob.glob(b + "/decoder*.onnx")[0], joiner=glob.glob(b + "/joiner*.onnx")[0], tokens=b + "/tokens.txt", num_threads=4, model_type="nemo_transducer")
    def fala(x):
        s = asr.create_stream(); s.accept_waveform(16000, r16(x)); asr.decode_stream(s)
        return "".join(c for c in s.result.text.lower() if c.isalnum() or c == " ").split()
    def wer(a, b):
        d = np.arange(len(b) + 1)
        for i, w in enumerate(a, 1):
            a0, d[0] = d[0], i
            for j, z in enumerate(b, 1): a0, d[j] = d[j], min(d[j] + 1, d[j - 1] + 1, a0 + (w != z))
        return 100 * d[-1] / max(1, len(a))
    emb, txt = {}, {}
    for n in itens:
        v = n.split("__")[0]
        if v not in emb:
            x, _ = sf.read(f"{dados}/limpo/{v}__limpo.wav", dtype="float32"); emb[v] = enc.embed_utterance(preprocess_wav(r16(x), 16000)); txt[v] = fala(x); print(v, ":", " ".join(txt[v]))
    for d in L:
        if "erro" in d: continue
        x, _ = sf.read(f"{saidas}/{d['modelo']}/{d['clipe']}.wav", dtype="float32"); v = d["clipe"].split("__")[0]
        d["sig"], d["bak"], d["ovrl"] = D(x)
        with torch.no_grad(): d["dmos"] = float(dm(torch.from_numpy(r16(x) / (np.abs(x).max() + 1e-9) * .9)[None]))
        try: d["voz_igual"] = float(enc.embed_utterance(preprocess_wav(r16(x), 16000)) @ emb[v])
        except Exception: d["voz_igual"] = np.nan
        d["wer"] = wer(txt[v], fala(x))
    df = pd.DataFrame([d for d in L if "erro" not in d]); df["cond"] = df.clipe.str.split("__").str[1]; df.to_csv(f"{destino}/notas.csv", index=False)
    df.to_csv(f"{destino}/notas.csv", index=False)
    cols = [c for c in ["pesq", "estoi", "sisdr", "lsd", "sig", "bak", "ovrl", "dmos", "voz_igual", "tom_err", "wer", "grave_db", "agudo_db", "pausa_db"] if c in df]
    t = df.groupby("modelo")[cols].mean().round(2)
    for m in t.index:
        try: t.loc[m, "rtf"] = round(json.load(open(f"{saidas}/{m}/tempo.json"))["rtf"], 3)
        except Exception: pass
    pd.set_option("display.width", 250, "display.max_columns", 50, "display.max_rows", 500)
    print("\n== média geral\n", t.to_string())
    ok = df.dropna(subset=["pesq"]); n = ok.groupby("clipe").modelo.nunique(); com = n[n == ok.modelo.nunique()].index
    print("\n== só nos clipes comuns a todos:", len(com), "\n", ok[ok.clipe.isin(com)].groupby("modelo")[cols].mean().round(2).to_string())
    for c in ("pesq", "ovrl", "dmos", "wer", "voz_igual"): print(f"\n== {c} por condição\n", df.pivot_table(index="modelo", columns="cond", values=c).round(2).to_string())
    open(f"{destino}/resumo.md", "w").write(t.to_markdown())


if __name__ == "__main__": main()
