"""Passa o conjunto de teste por um modelo e mede o tempo."""
import glob, json, os, subprocess, sys, time
import numpy as np, soundfile as sf

SR = 48000
nome, dados, saida = sys.argv[1:4]
os.makedirs(saida, exist_ok=True)


def reamostra(x, a, b):
    from scipy.signal import resample_poly
    from math import gcd
    g = gcd(a, b)
    return x if a == b else resample_poly(x, b // g, a // g).astype(np.float32)


def f_original():
    return lambda x: x


def f_audiosronnx(engine, tipo="den", **kw):
    from audiosronnx import load_denoise, load_sr
    m = load_sr(engine, **kw) if tipo == "sr" else load_denoise(engine, **kw)
    def f(x):
        y, sr = (m.upscale if tipo == "sr" else m.denoise)(x, SR) if True else None
        return reamostra(np.asarray(y, np.float32).reshape(-1), sr, SR)
    return f


def sess(p):
    import onnxruntime as ort
    o = ort.SessionOptions(); o.intra_op_num_threads = os.cpu_count()
    return ort.InferenceSession(p, o, providers=["CPUExecutionProvider"])


def f_restore():
    from huggingface_hub import hf_hub_download
    import torch
    s = sess(hf_hub_download("audiojs/restore", "restore.fp16.onnx"))
    w = torch.hann_window(2048)
    def f(x):
        g = 10 ** ((-20 - 10 * np.log10((x ** 2).mean() + 1e-12)) / 20)
        S = torch.stft(torch.from_numpy(x * g), 2048, 512, window=w, center=True, pad_mode="reflect", return_complex=True)
        o = s.run(None, {"spec": torch.stack([S.real, S.imag])[None].numpy()})[0][0]
        y = torch.istft(torch.complex(torch.from_numpy(o[0]), torch.from_numpy(o[1])), 2048, 512, window=w, center=True, length=len(x))
        return y.numpy() / g
    return f


def f_melrof():
    from huggingface_hub import hf_hub_download
    import torch
    s = sess(hf_hub_download("audiojs/mel-roformer", "mel-roformer.fp16.onnx"))
    print([ (i.name, i.shape) for i in s.get_inputs()], [(o.name, o.shape) for o in s.get_outputs()])
    w = torch.hann_window(2048); N = 441 * 800
    def f(x):
        z = reamostra(x, SR, 44100); n = len(z); z = np.pad(z, (N // 2, N)); y = np.zeros_like(z); c = np.zeros_like(z)
        jan = np.hanning(N) + 1e-4
        for i in range(0, len(z) - N + 1, N // 2):
            S = torch.stft(torch.from_numpy(z[i:i + N].astype(np.float32)), 2048, 441, window=w, center=True, return_complex=True)
            e = torch.stack([S.real, S.imag, S.real, S.imag])[None].numpy()
            o = s.run(None, {s.get_inputs()[0].name: e})[0].reshape(4, 1025, -1)
            q = torch.istft(torch.complex(torch.from_numpy(o[0]), torch.from_numpy(o[1])), 2048, 441, window=w, center=True, length=N).numpy()
            y[i:i + N] += q * jan; c[i:i + N] += jan
        y = (y / np.maximum(c, 1e-3))[N // 2: N // 2 + n]
        return reamostra(y.astype(np.float32), 44100, SR)
    return f


def f_cli(cmd):
    def f(x):
        os.makedirs("/tmp/cli_e", exist_ok=True); os.makedirs("/tmp/cli_s", exist_ok=True)
        for p in glob.glob("/tmp/cli_[es]/*"): os.remove(p)
        sf.write("/tmp/cli_e/a.wav", x, SR, subtype="PCM_16")
        r = subprocess.run(cmd, shell=True, capture_output=True, text=True)
        a = glob.glob("/tmp/cli_s/*")
        if not a:
            raise RuntimeError(r.stdout[-1500:] + r.stderr[-3000:])
        y, sr = sf.read(a[0], dtype="float32")
        return reamostra(y if y.ndim == 1 else y.mean(1), sr, SR)
    return f


M = {
    "original": f_original,
    "dfn3": lambda: f_cli("/tmp/deep-filter -D -o /tmp/cli_s /tmp/cli_e/a.wav"),
    "dpdfnet8": lambda: f_audiosronnx("dpdfnet", model="dpdfnet8_48khz"),
    "mossformer2": lambda: f_audiosronnx("mossformer2"),
    "sidon": lambda: f_audiosronnx("sidon", "sr"),
    "unipase": lambda: f_audiosronnx("unipase"),
    "voicefixer": lambda: f_audiosronnx("voicefixer"),
    "restore": f_restore,
    "melrof": f_melrof,
    "vibr": lambda: f_cli("timeout 600 vibr clean /tmp/cli_e/a.wav -o /tmp/cli_s/a.wav --preset none --no-loudnorm --json"),
    "resemble": lambda: __import__("resemble").carrega(),
}

ch = nome.split("+")
fs = [M[c]() for c in ch]
itens = json.load(open(f"{dados}/itens.json"))
# os pesados rodam só em parte dos clipes; a comparação com eles usa esses mesmos clipes
if any(c in ("vibr", "melrof", "resemble") for c in ch):
    itens = [i for i in itens if i["nome"].split("__")[0] in ("en_1", "pt_1") and i["nome"].split("__")[1] in ("limpo", "ventilador10", "transito0", "sala_ventilador", "salona_ar_moto", "moto5")]
tempo = dur = 0
for it in itens:
    x, _ = sf.read(f"{dados}/sujo/{it['nome']}.wav", dtype="float32")
    t = time.time()
    y = x
    for f in fs:
        y = f(np.asarray(y, np.float32))
    dt = time.time() - t; tempo += dt; dur += len(x) / SR
    y = np.asarray(y, np.float32)[: len(x)]; y = np.pad(y, (0, len(x) - len(y)))
    sf.write(f"{saida}/{it['nome']}.wav", y, SR, subtype="FLOAT")
    print(it["nome"], round(dt, 2), flush=True)
json.dump(dict(rtf=tempo / dur, cpus=os.cpu_count()), open(f"{saida}/tempo.json", "w"))
print("RTF", tempo / dur)
