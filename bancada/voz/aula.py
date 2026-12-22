"""Narração de um tutorial em português, com o timbre de um audiolivro em domínio público, para testar o programa inteiro
como uma pessoa usaria: pausas, muleta, recomeço, bipe da impressora e barulho de ventilador."""
import base64, glob, io, json, os, subprocess, sys, time, urllib.request
import numpy as np, soundfile as sf
from scipy.signal import resample_poly, butter, sosfilt
exe, mod, cab, dados = sys.argv[1:5]
T = [("Olha só, a impressora chegou, e hoje ela vai funcionar sem fio, direto no celular.", .5),
     ("Primeiro, aperte o botão de energia e espere", .7),
     ("Primeiro, aperte o botão de energia e espere a luz verde parar de piscar.", 1.5),
     ("Ouviu esse bipe? Ele avisa que a impressora está pronta para entrar na rede da sua casa.", .9),
     ("Agora abra o aplicativo no celular e escolha a sua rede.", 1.3),
     ("Digite a senha com calma, porque as letras maiúsculas e minúsculas fazem diferença.", .8),
     ("Pronto. A partir de agora, qualquer aparelho da casa imprime sem cabo nenhum.", .6)]
q = "pt_1"; x, sr = sf.read(sorted(glob.glob(f"{dados}/**/limpo/{q}__limpo.wav", recursive=True))[0], dtype="float32")
y = resample_poly(x, 147, 160); b = io.BytesIO(); sf.write(b, y * .7 / abs(y).max(), 44100, subtype="PCM_16", format="WAV")
p = subprocess.Popen([exe, f"{mod}/backbone-ptq.gguf", "--host", "127.0.0.1", "--port", "1919", "--cpu", "--batch", "1", "--zac-threads", "1", "--stream-decode-default", "whole", "--laci-heads", f"pt_br={cab}/pt_br.json"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env={**os.environ, "ZONOS3_NO_WARMUP": "1", "ZAC_THREADS": "4"})
U = "http://127.0.0.1:1919"
for _ in range(120):
    try: urllib.request.urlopen(U + "/v2/capabilities", timeout=3).read(); break
    except Exception: time.sleep(1)
pede = lambda c, j: urllib.request.urlopen(urllib.request.Request(U + c, json.dumps(j).encode(), {"Content-Type": "application/json", "X-TTS-Session-ID": "fg-estudio"}), timeout=300).read()
i = json.loads(pede("/v2/speakers", dict(speaker_audio_base64=base64.b64encode(b.getvalue()).decode(), speaker_audio_name="voz.wav", label="aula")))["id"]
P = [np.zeros(26000, np.float32)]; bipe = None; n = len(P[0])
for k, (t, pausa) in enumerate(T):
    a = np.frombuffer(pede("/v2/generate", dict(text=t, language="pt_br", stream=False, seed=5 + k, speaker_mode="embedding", laci=True, speaker_embedding_id=i)), np.float32).copy()
    e = np.sqrt((a[: len(a) // 441 * 441].reshape(-1, 441) ** 2).mean(1)); v = np.where(e > e.max() * .012)[0]; a = a[max(0, v[0] - 3) * 441:(v[-1] + 8) * 441]
    print(t, round(len(a) / 44100, 2), "s em", round(n / 44100, 2), flush=True)
    P += [a, np.zeros(int(pausa * 44100), np.float32)]; n += len(a)
    if k == 2: bipe = n / 44100 + .55
    n += len(P[-1])
p.kill(); y = resample_poly(np.concatenate(P), 160, 147).astype(np.float32); y *= .28 / np.percentile(abs(y), 99.5)
r = np.random.default_rng(4); L = len(y); t = np.arange(L) / 48000
# sala pequena, ventilador (ruído grave e chiado que oscilam com as pás), zumbido da rede e o bipe
ir = np.zeros(9600); ir[0] = 1; d = r.normal(size=9600) * np.exp(-np.arange(9600) / 1500) * .035; ir[300:] += d[300:]; y = np.convolve(y, ir)[:L]
f = lambda x, a, b: sosfilt(butter(2, [a, b], "band", fs=48000, output="sos"), x)
w = r.normal(size=L); ruido = f(w, 60, 900) * .055 + f(r.normal(size=L), 900, 7000) * .012; ruido *= 1 + .22 * np.sin(2 * np.pi * 6.3 * t); ruido += .004 * np.sin(2 * np.pi * 120 * t)
o = y + ruido; k = int(bipe * 48000); m = int(.32 * 48000); o[k:k + m] += .16 * np.sin(2 * np.pi * 1900 * t[:m]) * np.minimum(1, np.minimum(np.arange(m), np.arange(m)[::-1]) / 300)
sf.write("aula.wav", o.astype(np.float32), 48000); print("bipe em", bipe, "duração", L / 48000, "ruído", 20 * np.log10(np.std(ruido) / np.sqrt(np.mean(y[abs(y) > .01] ** 2))))
json.dump({"bipe": bipe, "falas": [a for a, _ in T]}, open("aula.json", "w"), ensure_ascii=False)
