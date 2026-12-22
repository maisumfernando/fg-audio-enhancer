"""Sobe o servidor de voz e gera uma frase por idioma com o timbre da amostra."""
import base64, json, os, subprocess, sys, time, urllib.request
exe, mod, amostra, saida, assets = sys.argv[1:6]
os.makedirs(saida, exist_ok=True)
T = {
    "en_us": "Your printer is making a strange noise? In this video, I'll show you how to fix it in less than five minutes, without spending any money.",
    "en_gb": "Your printer is making a strange noise? In this video, I'll show you how to fix it in less than five minutes, without spending any money.",
    "es": "¿Tu impresora hace un ruido extraño? En este video te muestro cómo arreglarla en menos de cinco minutos, sin gastar nada.",
    "fr_fr": "Votre imprimante fait un bruit étrange ? Dans cette vidéo, je vous montre comment la réparer en moins de cinq minutes, sans rien dépenser.",
    "de": "Dein Drucker macht ein seltsames Geräusch? In diesem Video zeige ich dir, wie du ihn in weniger als fünf Minuten reparierst, ohne Geld auszugeben.",
    "hi": "क्या आपका प्रिंटर अजीब आवाज़ कर रहा है? इस वीडियो में मैं दिखाऊँगा कि इसे पाँच मिनट से कम समय में बिना पैसे खर्च किए कैसे ठीक करें।",
    "cmn": "你的打印机发出奇怪的声音吗？在这个视频里，我会教你如何在五分钟内修好它，不用花一分钱。",
    "ja": "プリンターから変な音がしますか？この動画では、お金をかけずに五分以内で直す方法を紹介します。",
    "id": "Printer Anda mengeluarkan suara aneh? Di video ini, saya akan menunjukkan cara memperbaikinya dalam waktu kurang dari lima menit tanpa biaya.",
    "ms": "Pencetak anda mengeluarkan bunyi pelik? Dalam video ini, saya akan tunjukkan cara membaikinya dalam masa kurang daripada lima minit tanpa sebarang kos.",
    "ko": "프린터에서 이상한 소리가 나나요? 이 영상에서는 돈을 들이지 않고 5분 안에 고치는 방법을 알려 드리겠습니다.",
    "ar": "هل تصدر طابعتك صوتًا غريبًا؟ في هذا الفيديو سأوضح لك كيفية إصلاحها في أقل من خمس دقائق دون إنفاق أي مال.",
    "ru": "Ваш принтер издаёт странный шум? В этом видео я покажу, как починить его меньше чем за пять минут и без затрат.",
    "it": "La tua stampante fa un rumore strano? In questo video ti mostro come sistemarla in meno di cinque minuti senza spendere nulla.",
    "bn": "আপনার প্রিন্টার কি অদ্ভুত শব্দ করছে? এই ভিডিওতে আমি দেখাব কীভাবে পাঁচ মিনিটেরও কম সময়ে বিনা খরচে এটি ঠিক করবেন।",
    "pt_br": "A sua impressora está fazendo um barulho estranho? Neste vídeo, eu mostro como resolver em menos de cinco minutos, sem gastar nada.",
}
log = open(f"{saida}/servidor.log", "w")
p = subprocess.Popen([exe, f"{mod}/backbone-ptq.gguf", "--port", "1919", "--cpu"] + [x for l, f in ({"en_us": "zonos3_mini_heads.json"} | {os.path.basename(p).rsplit("_", 1)[1][:-5]: os.path.basename(p) for p in __import__("glob").glob(assets + "/assets/laci_heads/*_heads_*.json")}).items() for x in ("--laci-heads", f"{l}={assets}/assets/laci_heads/{f}")], stdout=log, stderr=subprocess.STDOUT)
U = "http://127.0.0.1:1919"
t0 = time.time()
while time.time() - t0 < 120:
    try:
        cap = json.load(urllib.request.urlopen(U + "/v2/capabilities", timeout=3)); break
    except Exception:
        time.sleep(1)
print("subiu em", round(time.time() - t0, 1), "s"); json.dump(cap, open(f"{saida}/capacidades.json", "w"), indent=1)
clip = base64.b64encode(open(amostra, "rb").read()).decode()


def gera(nome, corpo):
    t = time.time()
    r = urllib.request.Request(U + "/v2/generate", json.dumps(corpo).encode(), {"Content-Type": "application/json"})
    try:
        b = urllib.request.urlopen(r, timeout=150).read()
    except urllib.error.HTTPError as e:
        print(nome, "ERRO", e.code, e.read()[:400], flush=True); return
    except Exception as e:
        print(nome, "FALHOU", repr(e), flush=True); return
    open(f"{saida}/{nome}.wav", "wb").write(b)
    d = (len(b) - 44) / 2 / 44100
    print(f"{nome}: {d:.2f}s de áudio em {time.time()-t:.1f}s", flush=True)


base = dict(stream=False, format="wav", seed=7, speaker_audio_base64=clip)
for m in ("embedding",):
    for l, t in T.items():
        gera(f"{m}__{l}", dict(base, text=t, language=l, speaker_mode=m))
# controle de ritmo: a mesma frase mais lenta e mais rápida
for v in (10, 13, 16, 19, 22):
    gera(f"ritmo{v}__en_us", dict(base, text=T["en_us"], language="en_us", speaker_mode="embedding", condition_values={"speaking_rate": v}))
for l in ("en_us", "es", "de"):
    gera(f"laci__{l}", dict(base, text=T[l], language=l, speaker_mode="embedding", laci=True))
p.kill()
print(open(f"{saida}/servidor.log", errors="replace").read()[-3000:])
json.dump(T, open(f"{saida}/textos.json", "w"), ensure_ascii=False, indent=1)
