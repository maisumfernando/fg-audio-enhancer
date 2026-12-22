"""Camada própria: une a voz real (só limpa) com a voz regenerada, tirando o melhor de cada uma."""
import numpy as np
from scipy.signal import stft, istft, resample_poly, butter, sosfiltfilt
from scipy.ndimage import uniform_filter1d, gaussian_filter1d
SR = 48000


def alinha(ref, y, m=2400):
    n = 1 << int(np.ceil(np.log2(2 * len(ref)))); c = np.fft.irfft(np.fft.rfft(y, n) * np.conj(np.fft.rfft(ref, n)), n)
    k = int(np.argmax(np.concatenate([c[-m:], c[:m]]))) - m
    return np.roll(y, -k) if k else y


def suav(P, larg):
    """suaviza na frequência com largura que cresce com a frequência"""
    F = P.shape[0]; f = np.arange(F) * SR / 2 / (F - 1); c = np.vstack([np.zeros((1, P.shape[1])), np.cumsum(P, 0)])
    bw = np.maximum(larg, f * .12) / (SR / 2 / (F - 1)) / 2
    a = np.clip(np.floor(np.arange(F) - bw), 0, F - 1).astype(int); b = np.clip(np.ceil(np.arange(F) + bw) + 1, 1, F).astype(int)
    return (c[b] - c[a]) / (b - a)[:, None]


def timbre(N, U, quant=70):
    """curva que devolve à voz regenerada o equilíbrio de graves e agudos da voz real"""
    e = N[4:200].sum(0); q = e > np.percentile(e, quant)
    h = 10 * np.log10((N[:, q].mean(1) + 1e-12) / (U[:, q].mean(1) + 1e-12))
    return gaussian_filter1d(h, 6)


def funde(nat, ger, corte=7300, piso=-34, teto=6, larg=170, nper=1024, mix=0.0, eq=True):
    """`nat`: voz real limpa (48 kHz). `ger`: voz regenerada. Devolve a voz real esculpida pela regenerada.
    mix: quanto da regenerada entra diretamente na faixa dela (0 a 1)."""
    n = len(nat); hop = nper // 4; ger = alinha(nat, ger)
    A = stft(nat, SR, nperseg=nper, noverlap=nper - hop)[2]; B = stft(ger, SR, nperseg=nper, noverlap=nper - hop)[2]
    T = min(A.shape[1], B.shape[1]); A, B = A[:, :T], B[:, :T]
    PA, PB = np.abs(A) ** 2, np.abs(B) ** 2; f = np.arange(A.shape[0]) * SR / nper; kb = int(corte / SR * nper)
    if eq:
        h = np.clip(timbre(suav(PA, 100), suav(PB, 100)), -12, 12); h[kb:] = h[kb - 6:kb].mean(); g = 10 ** (h / 20); B = B * g[:, None]; PB = PB * (g ** 2)[:, None]
    sa, sb = suav(PA, larg), suav(PB, larg); sa, sb = [uniform_filter1d(x, 3, axis=1) for x in (sa, sb)]
    G = np.clip(10 * np.log10((sb + 1e-13) / (sa + 1e-13)), piso, teto)
    # acima do alcance da regenerada: segue o ganho da faixa vizinha
    viz = G[int(3500 / SR * nper):kb].mean(0); r = np.clip((f - corte + 800) / 800, 0, 1)[:, None]
    G = G * (1 - r) + np.minimum(viz, 0)[None] * r
    S = A * 10 ** (G / 20)
    if mix > 0: S = S * (1 - mix * (1 - r)) + B * mix * (1 - r)
    y = istft(S, SR, nperseg=nper, noverlap=nper - hop)[1]
    return np.pad(y, (0, max(0, n - len(y))))[:n].astype(np.float32)


def faixas(nat, ger, corte=7000):
    """graves e médios da regenerada, agudos da real esculpida"""
    n = len(nat); ger = alinha(nat, ger); e = funde(nat, ger)
    A = stft(e, SR, nperseg=2048, noverlap=1536)[2]; B = stft(ger, SR, nperseg=2048, noverlap=1536)[2]; N = stft(nat, SR, nperseg=2048, noverlap=1536)[2]
    h = np.clip(timbre(np.abs(N) ** 2, np.abs(B) ** 2), -9, 9); f = np.arange(A.shape[0]) * SR / 2048; r = np.clip((f - corte + 500) / 500, 0, 1)[:, None]
    y = istft(B * 10 ** (h / 20)[:, None] * (1 - r) + A * r, SR, nperseg=2048, noverlap=1536)[1]
    return np.pad(y, (0, max(0, n - len(y))))[:n].astype(np.float32)


V = {
    "esculpe": lambda n, u: funde(n, u),
    "esculpe_fino": lambda n, u: funde(n, u, larg=60, nper=2048),
    "esculpe_suave": lambda n, u: funde(n, u, piso=-18, teto=3),
    "esculpe_mix50": lambda n, u: funde(n, u, mix=.5),
    "faixas": lambda n, u: faixas(n, u),
}
if __name__ == "__main__":
    import sys, os, json, soundfile as sf
    from concurrent.futures import ProcessPoolExecutor
    dados, saidas, nats, gers = sys.argv[1], sys.argv[2], sys.argv[3].split(","), sys.argv[4].split(",")
    def um(a):
        nat, ger, v, nome = a
        n, _ = sf.read(f"{saidas}/{nat}/{nome}.wav", dtype="float32"); u, _ = sf.read(f"{saidas}/{ger}/{nome}.wav", dtype="float32")
        d = f"{saidas}/{v}({nat},{ger})"; os.makedirs(d, exist_ok=True); sf.write(f"{d}/{nome}.wav", V[v](n, u), SR, subtype="FLOAT")
    L = [(a, b, v, i["nome"]) for a in nats for b in gers for v in (sys.argv[5].split(",") if len(sys.argv) > 5 else V) for i in json.load(open(f"{dados}/itens.json"))]
    with ProcessPoolExecutor() as ex: list(ex.map(um, L, chunksize=4))
    print(len(L), "fusões")
