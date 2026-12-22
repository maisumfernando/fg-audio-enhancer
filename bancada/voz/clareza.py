"""O que atrapalha a fala dublada: a amostra da voz, a proteção contra pulos ou o ritmo pedido?"""
import base64, glob, io, json, os, subprocess, sys, time, urllib.request, urllib.error, collections
import numpy as np, soundfile as sf, sherpa_onnx
from scipy.signal import resample_poly
exe, mod, cab, dados, motor, asr = sys.argv[1:7]
P = glob.glob(asr + "/*parakeet*")[0]
rec = sherpa_onnx.OfflineRecognizer.from_transducer(encoder=P + "/encoder.int8.onnx", decoder=P + "/decoder.int8.onnx", joiner=P + "/joiner.int8.onnx", tokens=P + "/tokens.txt", num_threads=4, model_type="nemo_transducer")
def ouve(x):
    s = rec.create_stream(); s.accept_waveform(16000, resample_poly(x, 160, 441).astype(np.float32)); rec.decode_stream(s); return s.result.text
n = lambda s: [c for c in s.lower() if c.isalnum()]
def igual(a, b):
    a, b = n(a), n(b)
    if not a or not b: return 0
    d = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        p, d[0] = d[0], i
        for j, y in enumerate(b, 1): p, d[j] = d[j], min(d[j] + 1, d[j - 1] + 1, p + (x != y))
    return 1 - d[-1] / max(len(a), len(b))
def amostra(ps):
    y = np.concatenate([np.concatenate([(lambda x: x if x.ndim == 1 else x[:, 0])(sf.read(p, dtype="float32")[0]), np.zeros(9600, np.float32)]) for p in ps])[: 24 * 48000]
    y = resample_poly(y, 147, 160); y = y * .7 / abs(y).max(); b = io.BytesIO(); sf.write(b, y, 44100, subtype="PCM_16", format="WAV"); return base64.b64encode(b.getvalue()).decode()
A = lambda pat: sorted(glob.glob(pat, recursive=True))
vozes = {}
for q in ("pt_1", "pt_2", "pt_3", "pt_4"):
    c = {"pt_1": "ventilador10", "pt_2": "ar12", "pt_3": "ventilador10", "pt_4": "sala"}[q]
    vozes[q, "limpa"] = A(f"{dados}/**/limpo/{q}__limpo.wav")[:1]
    vozes[q, "suja"] = A(f"{dados}/**/sujo/{q}__{c}.wav")[:1]
    vozes[q, "real"] = A(f"{motor}/**/fg-real/{q}__{c}.wav")[:1]
    vozes[q, "estudio"] = A(f"{motor}/**/fg-estudio/{q}__{c}.wav")[:1]
T = [("en_us", "And because of the difficult journey, you will bring us weak and tired. He says you can reform the land, but nature forces you to descend."), ("en_us", "In this video, I will show you how to connect your printer to the wireless network in less than five minutes."), ("es", "En este video te muestro cómo conectar tu impresora a la red en menos de cinco minutos."), ("fr_fr", "Dans cette vidéo, je vous montre comment connecter votre imprimante au réseau en moins de cinq minutes.")]
CFG = {"nada": {}, "qualidade": {"condition_values": {"loudness": -18.0, "fmax": 20000.0}}, "frio": {"temperature": 0.5}, "13 já": {"condition_values": {"speaking_rate": 13.0}, "start_immediately": True}}
nome = list(CFG)[int(os.environ.get("PARTE", 0))]
args = [exe, f"{mod}/backbone-ptq.gguf", "--host", "127.0.0.1", "--port", "1919", "--cpu", "--batch", "1", "--zac-threads", "1", "--stream-decode-default", "whole"]
for l in ("en_us", "es", "fr_fr"): args += ["--laci-heads", f"{l}={cab}/{l}.json"]
log = open("srv.log", "w"); p = subprocess.Popen(args, stdout=log, stderr=log, stdin=subprocess.DEVNULL, env={**os.environ, "ZONOS3_NO_WARMUP": "1", "ZAC_THREADS": "4"})
U = "http://127.0.0.1:1919"
for _ in range(120):
    try: cap = json.load(urllib.request.urlopen(U + "/v2/capabilities", timeout=3)); break
    except Exception: time.sleep(1)
print(json.dumps(cap)[:1500], flush=True)
def pede(c, j):
    try: return urllib.request.urlopen(urllib.request.Request(U + c, json.dumps(j).encode(), {"Content-Type": "application/json", "X-TTS-Session-ID": "fg-estudio"}), timeout=300).read()
    except urllib.error.HTTPError as e: print("ERRO", e.code, e.read()[:600], flush=True); raise
R = collections.defaultdict(list)
for v, ps in vozes.items():
    i = json.loads(pede("/v2/speakers", dict(speaker_audio_base64=amostra(ps), speaker_audio_name="voz.wav", label="-".join(v))))["id"]
    for k, (l, t) in enumerate(T):
        c = dict(text=t, language=l, stream=False, seed=21 + k, speaker_mode="embedding", laci=True, speaker_embedding_id=i, **CFG[nome])
        t0 = time.time(); x = np.frombuffer(pede("/v2/generate", c), np.float32); g = time.time() - t0
        e = np.sqrt((x[: len(x) // 441 * 441].reshape(-1, 441) ** 2).mean(1)); fim = 20 * np.log10((e[-5:].mean() + 1e-9) / e.max()); q = igual(t, ouve(x)); R[v].append(q); R["TODAS", v[1]].append(q)
        print(f"{nome:10} {v[0]} {v[1]:8} {l} {len(x)/44100:5.2f}s ({len(t.encode())/(len(x)/44100):4.1f}/s) em {g:4.1f}s fim {fim:5.0f} {q:.2f} | {ouve(x)}", flush=True)
print("\nMÉDIAS"); [print(f"média {nome:10} {k[0]:6} {k[1]:8} {np.mean(v):.3f}  pior {min(v):.2f}") for k, v in sorted(R.items())]
p.kill(); print(open("srv.log", errors="replace").read()[-1500:])
