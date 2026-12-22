"""Acha em que ponto o servidor de voz trava no Windows."""
import base64, json, os, subprocess, sys, time, urllib.request, urllib.error
exe, mod, amostra = sys.argv[1:4]
clip = base64.b64encode(open(amostra, "rb").read()).decode()
T = "Hello, this is a short test of the voice server."
P = 1919
def testa(nome, args, env, passos):
    global P
    P += 1
    U = f"http://127.0.0.1:{P}"
    log = open(f"srv-{nome}.log", "w")
    p = subprocess.Popen([exe, f"{mod}/backbone-ptq.gguf", "--port", str(P), "--cpu"] + args, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, env={**os.environ, **env})
    t0 = time.time()
    while time.time() - t0 < 120 and p.poll() is None:
        try:
            urllib.request.urlopen(U + "/v2/capabilities", timeout=3).read(); break
        except Exception:
            time.sleep(.5)
    print(f"[{nome}] subiu em {time.time()-t0:.1f}s rc={p.poll()}", flush=True)
    ctx = {}
    for q, cam, corpo in passos:
        t = time.time()
        c = {k: (ctx.get("id") if v == "@id" else v) for k, v in corpo.items()}
        r = urllib.request.Request(U + cam, json.dumps(c).encode(), {"Content-Type": "application/json", "X-TTS-Session-ID": "fg-estudio"})
        try:
            b = urllib.request.urlopen(r, timeout=90).read()
            if cam.endswith("speakers"): ctx["id"] = json.loads(b)["id"]
            print(f"[{nome}] {q}: {len(b)} bytes em {time.time()-t:.1f}s", flush=True)
        except urllib.error.HTTPError as e:
            print(f"[{nome}] {q}: HTTP {e.code} {e.read()[:300]}", flush=True)
        except Exception as e:
            print(f"[{nome}] {q}: FALHOU {e!r} em {time.time()-t:.1f}s", flush=True); break
    p.kill(); p.wait(); log.close()
    print("\n".join("   | " + l for l in open(f"srv-{nome}.log", errors="replace").read().splitlines() if "repack" not in l)[-1800:], flush=True)
b = dict(text=T, language="en_us", stream=False, seed=7)
sem = [("sem voz", "/v2/generate", b)]
reg = [("registra", "/v2/speakers", dict(speaker_audio_base64=clip, speaker_audio_name="voz.wav", label="voz")), ("com id", "/v2/generate", dict(b, speaker_mode="embedding", speaker_embedding_id="@id")), ("com id 2", "/v2/generate", dict(b, seed=8, speaker_mode="embedding", speaker_embedding_id="@id"))]
um = ["--batch", "1", "--zac-threads", "1"]
testa("padrao", [], {}, sem)
testa("um", um, {"ZONOS3_NO_WARMUP": "1"}, sem + reg)
testa("um-fios", um, {"ZONOS3_NO_WARMUP": "1", "ZAC_THREADS": "2", "SPK_THREADS": "2"}, sem + reg)
testa("omp-passivo", um, {"ZONOS3_NO_WARMUP": "1", "OMP_WAIT_POLICY": "passive"}, sem + reg)
