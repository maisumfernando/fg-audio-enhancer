"""Monta o conjunto de teste: voz limpa (inglês e português) + ruídos reais + salas simuladas.

Nada daqui é redistribuído com o programa; serve só para medir a qualidade.
"""
import io, json, os, sys, urllib.request, urllib.parse, zipfile, subprocess, glob
import numpy as np, soundfile as sf
from scipy import signal

SR = 48000
OUT = sys.argv[1] if len(sys.argv) > 1 else "dados"
RAW = os.path.join(OUT, "_bruto")
os.makedirs(RAW, exist_ok=True)
rng = np.random.default_rng(7)
UA = {"User-Agent": "fg-audio-enhancer-bench/1.0"}


def baixar(url, dest, tentativas=4):
    if os.path.exists(dest) and os.path.getsize(dest) > 0:
        return dest
    for i in range(tentativas):
        r = subprocess.run(["curl", "-sSfL", "--retry", "3", "-m", "900", "-A", UA["User-Agent"], "-o", dest, url])
        if r.returncode == 0:
            return dest
    raise RuntimeError("falhou: " + url)


def ler(path, ini=None, dur=None):
    cmd = ["ffmpeg", "-v", "error"]
    if ini is not None:
        cmd += ["-ss", str(ini)]
    cmd += ["-i", path]
    if dur is not None:
        cmd += ["-t", str(dur)]
    cmd += ["-ac", "1", "-ar", str(SR), "-f", "f32le", "-"]
    return np.frombuffer(subprocess.run(cmd, capture_output=True, check=True).stdout, dtype=np.float32).copy()


def rms(x):
    return float(np.sqrt(np.mean(x ** 2) + 1e-12))


def rms_voz(x):
    """nível só dos trechos com fala"""
    n = SR // 50
    q = x[: len(x) // n * n].reshape(-1, n)
    e = np.sqrt((q ** 2).mean(1) + 1e-12)
    return float(np.sqrt((e[e > e.max() * 0.1] ** 2).mean()))


def vozes():
    v = {}
    z = baixar("https://datashare.ed.ac.uk/bitstream/handle/10283/2791/clean_testset_wav.zip", f"{RAW}/vb.zip")
    with zipfile.ZipFile(z) as zf:
        nomes = sorted(n for n in zf.namelist() if n.endswith(".wav"))
        for spk, tag in (("p232", "en_homem"), ("p257", "en_mulher")):
            partes, tot = [], 0
            for n in [n for n in nomes if spk in n][20:]:
                x, sr = sf.read(io.BytesIO(zf.read(n)), dtype="float32")
                partes += [x, np.zeros(SR // 3, np.float32)]
                tot += len(x)
                if tot > 10 * SR:
                    break
            v[tag] = np.concatenate(partes)[: 11 * SR]
    try:
        itens = []
        for lang in ("Portuguese", "por", "portuguese"):
            q = urllib.parse.urlencode({"q": f"collection:librivoxaudio AND language:{lang}", "fl[]": "identifier",
                                        "sort[]": "downloads desc", "rows": 12, "output": "json"})
            d = json.load(urllib.request.urlopen(urllib.request.Request("https://archive.org/advancedsearch.php?" + q, headers=UA), timeout=60))
            itens += [i["identifier"] for i in d["response"]["docs"]]
        print("LibriVox em português:", itens)
        k = 0
        for ident in dict.fromkeys(itens):
            m = json.load(urllib.request.urlopen(urllib.request.Request(f"https://archive.org/metadata/{ident}", headers=UA), timeout=60))
            mp3 = sorted(f["name"] for f in m["files"] if f["name"].endswith(".mp3") and "64kb" not in f["name"])
            if not mp3:
                continue
            p = baixar(f"https://archive.org/download/{ident}/{urllib.parse.quote(mp3[min(1, len(mp3)-1)])}", f"{RAW}/{ident}.mp3")
            x = ler(p, 70, 11)
            if len(x) < 10 * SR:
                continue
            k += 1
            v[f"pt_{k}"] = x
            print(f"pt_{k} =", ident)
            if k == 4:
                break
    except Exception as e:
        print("sem LibriVox:", e)
    return {k: x / rms_voz(x) * 0.09 for k, x in v.items()}


def ventilador(n):
    """ventilador sintético: sopro largo + harmônicos das pás com leve flutuação"""
    w = rng.standard_normal(n)
    b, a = signal.butter(1, 220 / (SR / 2)); sopro = signal.lfilter(b, a, w) * 3
    b, a = signal.butter(2, [300 / (SR / 2), 5000 / (SR / 2)], "band"); chiado = signal.lfilter(b, a, rng.standard_normal(n)) * .35
    t = np.arange(n) / SR; f0 = 61 * (1 + .004 * np.sin(2 * np.pi * .3 * t)); fase = 2 * np.pi * np.cumsum(f0) / SR
    tons = sum(np.sin(k * fase + rng.uniform(0, 6)) * .12 / k ** .7 for k in range(1, 9))
    x = (sopro + chiado + tons) * (1 + .12 * np.sin(2 * np.pi * 1.7 * t))
    return (x / rms(x)).astype(np.float32)


def ruidos(n):
    r = {"ventilador": ventilador(n)}
    for env, tag in (("STRAFFIC", "transito"), ("DWASHING", "maquina"), ("OOFFICE", "escritorio")):
        try:
            z = baixar(f"https://zenodo.org/records/1227121/files/{env}_48k.zip?download=1", f"{RAW}/{env}.zip")
            with zipfile.ZipFile(z) as zf:
                nome = sorted(x for x in zf.namelist() if x.endswith("ch01.wav"))[0]
                x, _ = sf.read(io.BytesIO(zf.read(nome)), dtype="float32")
            r[tag] = x[40 * SR: 40 * SR + n]
        except Exception as e:
            print("sem", env, e)
    if not os.path.isdir(f"{RAW}/snsd"):
        subprocess.run(["git", "clone", "-q", "--depth", "1", "https://github.com/microsoft/MS-SNSD", f"{RAW}/snsd"], check=True)
    ac = sorted(glob.glob(f"{RAW}/snsd/noise_*/AirConditioner*.wav"))
    x = np.concatenate([ler(p) for p in ac[:3]])
    # as gravações vêm em 16 kHz: completa os agudos com sopro no mesmo nível para o teste ser banda cheia
    b, a = signal.butter(4, 7600 / (SR / 2), "high"); hf = signal.lfilter(b, a, rng.standard_normal(len(x)))
    x = x + hf / rms(hf) * rms(x) * .12
    r["ar_condicionado"] = np.resize(x, n)
    if not os.path.isdir(f"{RAW}/esc"):
        subprocess.run(["git", "clone", "-q", "--depth", "1", "https://github.com/karolpiczak/ESC-50", f"{RAW}/esc"], check=True)
    esc = {}
    for l in open(f"{RAW}/esc/meta/esc50.csv").read().splitlines()[1:]:
        c = l.split(","); esc.setdefault(c[3], []).append(f"{RAW}/esc/audio/{c[0]}")
    def env_passa(x):
        t = np.linspace(-1, 1, len(x)); return x * np.exp(-(t / .33) ** 2)
    moto = np.concatenate([ler(p) for p in esc["engine"][:4]])
    r["moto"] = env_passa(np.resize(moto / rms(moto), n)).astype(np.float32)
    al = ler(esc["clock_alarm"][3]); y = np.zeros(n, np.float32); al = al / (abs(al).max() + 1e-9)
    y[int(4.2 * SR): int(4.2 * SR) + 2 * SR] = al[: 2 * SR]; r["bipe"] = y
    dig = np.concatenate([ler(p) for p in esc["keyboard_typing"][:3]]); r["teclado"] = np.resize(dig, n)
    return {k: x / rms(x) for k, x in r.items()}


def sala(x, rt60, dist):
    import pyroomacoustics as pra
    dim = [4.2, 3.4, 2.7]
    e, mo = pra.inverse_sabine(rt60, dim)
    room = pra.ShoeBox(dim, fs=SR, materials=pra.Material(e), max_order=min(mo, 40), air_absorption=True)
    boca = np.array([1.6, 1.7, 1.25]); room.add_source(boca)
    room.add_microphone((boca + np.array([dist, .15, .1])).reshape(3, 1))
    room.compute_rir(); h = room.rir[0][0]
    d = int(np.argmax(np.abs(h))); h = h[d:] / abs(h[d])
    return signal.fftconvolve(x, h)[: len(x)].astype(np.float32)


def main():
    vs = vozes(); n = 11 * SR
    rs = ruidos(n)
    print({k: len(v) / SR for k, v in vs.items()}, list(rs))
    itens = []

    def grava(nome, limpo, sujo, extra=None):
        m = min(len(limpo), len(sujo)); limpo, sujo = limpo[:m], sujo[:m]
        g = min(1.0, .98 / (np.abs(sujo).max() + 1e-9))
        sf.write(f"{OUT}/sujo/{nome}.wav", sujo * g, SR, subtype="FLOAT"); sf.write(f"{OUT}/limpo/{nome}.wav", limpo * g, SR, subtype="FLOAT")
        itens.append(dict(nome=nome, **(extra or {})))

    os.makedirs(f"{OUT}/sujo", exist_ok=True); os.makedirs(f"{OUT}/limpo", exist_ok=True)
    def mis(x, tag, snr):
        r = rs[tag][: len(x)]; ref = r if tag != "bipe" else r[np.abs(r) > 1e-4]
        return x + r * (rms_voz(x) / 10 ** (snr / 20))
    for v, x in vs.items():
        grava(f"{v}__limpo", x, x)
        grava(f"{v}__ventilador10", x, mis(x, "ventilador", 10))
        grava(f"{v}__ar12", x, mis(x, "ar_condicionado", 12))
        grava(f"{v}__moto5", x, mis(x, "moto", 5))
        if "transito" in rs:
            grava(f"{v}__transito0", x, mis(x, "transito", 0))
        s = sala(x, .45, .6)
        grava(f"{v}__sala", x, s)
        grava(f"{v}__sala_ventilador", x, mis(s, "ventilador", 14))
        s2 = sala(x, .7, 1.1)
        grava(f"{v}__salona_ar_moto", x, mis(mis(s2, "ar_condicionado", 14), "moto", 10))
        grava(f"{v}__teclado8", x, mis(x, "teclado", 8))
    json.dump(itens, open(f"{OUT}/itens.json", "w"), indent=1)
    print(len(itens), "clipes")


main()
