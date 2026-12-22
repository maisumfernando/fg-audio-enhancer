"""Usa o programa instalado como uma pessoa usaria: abre arquivos, espera, clica nos botões e confere o que saiu.

A janela é a de verdade (WebView2), controlada pela porta de depuração do próprio navegador embutido.
"""
import glob, json, os, re, subprocess, sys, time, traceback
from pathlib import Path
from playwright.sync_api import sync_playwright

prog, dados, telas = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
quais = set(sys.argv[4:])
telas.mkdir(exist_ok=True)
T = Path.cwd() / "trab"
T.mkdir(exist_ok=True)
SAI = T / "saida"
SAI.mkdir(exist_ok=True)
FF, FP = prog / "ferramentas/ffmpeg.exe", prog / "ferramentas/ffprobe.exe"
R, falhas = {}, []


class Dois:
    """escreve na saída e no registro que vai junto com as telas"""
    def __init__(self, a): self.a, self.b = a, open(telas / "registro.txt", "w", encoding="utf-8")
    def write(self, t): self.a.write(t); self.b.write(t); self.b.flush()
    def flush(self): self.a.flush()
    def reconfigure(self, **k): pass


sys.stdout.reconfigure(encoding="utf-8", errors="replace")
sys.stdout = Dois(sys.stdout)


def manda():
    if os.environ.get("GH_TOKEN"):
        subprocess.run([r"C:\Program Files\Git\bin\bash.exe", "testes/manda.sh", str(telas)], capture_output=True)


def ok(nome, cond, extra=""):
    print(("OK    " if cond else "FALHA ") + nome, extra, flush=True)
    R[nome] = [bool(cond), str(extra)]
    if not cond:
        falhas.append(nome)


def ff(*a):
    return subprocess.run([str(FF), "-v", "error", "-y", *map(str, a)], check=True)


def ficha(p):
    j = json.loads(subprocess.run([str(FP), "-v", "error", "-print_format", "json", "-show_format", "-show_streams", str(p)], capture_output=True, check=True).stdout)
    v = [s for s in j["streams"] if s["codec_type"] == "video"]
    a = [s for s in j["streams"] if s["codec_type"] == "audio"]
    return dict(dur=float(j["format"]["duration"]), v=v[0]["codec_name"] if v else None, dv=float(v[0].get("duration", 0)) if v else None, a=[(s["codec_name"], s.get("bit_rate"), s.get("tags", {}).get("language")) for s in a])


def md5_quadros(p, n=None):
    o = subprocess.run([str(FF), "-v", "error", "-i", str(p), "-map", "0:v:0", "-f", "framemd5", "-"], capture_output=True, text=True, encoding="utf-8", errors="replace").stdout
    return [l.split(",")[-1].strip() for l in o.splitlines() if l and not l.startswith("#")]


def lufs(p):
    o = subprocess.run([str(FF), "-hide_banner", "-i", str(p), "-map", "0:a:0", "-af", "ebur128=peak=true", "-f", "null", "-"], capture_output=True, text=True, encoding="utf-8", errors="replace").stderr
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", o)[-1]), float(re.findall(r"Peak:\s+(-?[\d.]+) dBFS", o)[-1])


# ---- material: fala real em português com ventilador, ar e trânsito, um bipe no meio e pausas
suj = sorted(glob.glob(str(dados / "**/sujo/pt_*__*.wav"), recursive=True)) or sorted(glob.glob(str(dados / "**/pt_*__ventilador10.wav"), recursive=True))
# o que cada gravação de teste diz
CERTO = {
    "pt_1": "A ler a Fanny, aquela Fanny, que sabia tantos caminhos de ferro como eu. Que Vossa Excelência tem romances na sua biblioteca é convicção minha.",
    "pt_2": "Entras a barra tu com toda a armada, e porque do caminho trabalhoso trarás a gente débil e cansada, diz que na terra podes reformá-la, que a natureza obriga a descer.",
    "pt_3": "Machado de Assis. Advertência de 1874. Esta novela, sujeita às urgências da publicação",
}
def pal(t): return re.sub(r"[^\w\s]", "", t.lower()).split()
def lembra(certo, dito):
    """parte das palavras certas que apareceram, na ordem"""
    import difflib
    a, b = pal(certo), pal(dito)
    return sum(m.size for m in difflib.SequenceMatcher(None, a, b, autojunk=False).get_matching_blocks()) / max(1, len(a))
def acha(n): return next(p for p in suj if n in p)
if not suj:
    print(list(dados.rglob("*"))[:40])
bruto = T / "bruto.wav"
print(sorted({Path(p).name.split("__")[0] for p in suj}), flush=True)
partes = [acha("pt_1__ventilador10"), acha("pt_2__ar12"), acha("pt_3__transito0")]
ff(*sum((["-i", p] for p in partes), []), "-f", "lavfi", "-i", "sine=1900:d=0.5", "-filter_complex",
   "[0:a]aresample=48000,apad=pad_dur=1.6[a];[1:a]aresample=48000,apad=pad_dur=0.8[b];[2:a]aresample=48000[c];[a][b][c]concat=n=3:v=0:a=1[f];[3:a]aresample=48000,volume=0.4,adelay=12000[p];[f][p]amix=2:normalize=0:duration=first[m]", "-map", "[m]", "-ac", "1", bruto)
video = T / "aula de teste.mp4"
ff("-loop", "1", "-framerate", "30", "-i", Path(__file__).with_name("cena.jpg"), "-i", bruto, "-shortest", "-vf", "zoompan=z='1+0.00025*on':d=1:s=1280x720:fps=30:x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2'", "-c:v", "libx264", "-preset", "veryfast", "-g", "60", "-sc_threshold", "0", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", video)
ff("-i", video, "-c", "copy", T / "mesmo em mkv.mkv")
D = ficha(video)
print("video de teste", D, flush=True)

amb = {**os.environ, "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": "--remote-debugging-port=9222 --remote-allow-origins=*", "FG_DADOS": str(T / "dados")}
exe = prog / "FG-Estudio-de-Audio.exe"
# com direitos de administrador (como no GitHub), o WebView2 só aceita a porta de depuração por política da máquina
import winreg
for raiz in (winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER):
    k = winreg.CreateKey(raiz, r"Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments")
    winreg.SetValueEx(k, exe.name, 0, winreg.REG_SZ, "--remote-debugging-port=9222 --remote-allow-origins=*")
p = subprocess.Popen([str(exe)], env=amb)

try:
    with sync_playwright() as pw:
        for _ in range(90):
            try:
                b = pw.chromium.connect_over_cdp("http://127.0.0.1:9222")
                for _ in range(10):
                    if b.contexts and b.contexts[0].pages: break
                    time.sleep(.5)
                if b.contexts and b.contexts[0].pages: break
                motivo = "ligou, mas a página ainda não apareceu"; b.close(); time.sleep(1)
            except Exception as x:
                motivo = x
                time.sleep(1)
                if p.poll() is not None:
                    raise SystemExit(f"o programa fechou sozinho: {p.returncode}")
        else:
            print("sem ligação com a janela:", str(motivo)[:600], flush=True)
            print(subprocess.run(["powershell", "-c", "Get-CimInstance Win32_Process | ? { $_.Name -match 'webview2|Estudio' } | % { $_.Name + ' ' + $_.CommandLine.Substring(0, [Math]::Min(700, $_.CommandLine.Length)) }; Get-NetTCPConnection -State Listen | ? LocalPort -eq 9222"], capture_output=True, text=True, encoding="utf-8", errors="replace").stdout[:6000], flush=True)
            from PIL import ImageGrab
            ImageGrab.grab().save(telas / "area-de-trabalho.png")
            raise SystemExit("sem janela")
        pg = b.contexts[0].pages[0]
        erros = []
        pg.on("pageerror", lambda e: erros.append(str(e)))
        pg.on("console", lambda m: erros.append(m.text) if m.type == "error" else None)
        pg.set_default_timeout(20000)
        nf = [0]
        def foto(n):
            nf[0] += 1
            try: pg.screenshot(path=str(telas / f"{nf[0]:02d}-{n}.png"))
            except Exception as e: print("sem foto", n, e)
        inv = lambda c, a=None: pg.evaluate("([c,a]) => window.__TAURI__.core.invoke(c, a)", [c, a or {}])
        def espera(cond, limite, cada=None, passo=1.0):
            t = time.time(); ult = 0
            while time.time() - t < limite:
                r = cond()
                if r: return time.time() - t
                if cada and time.time() - ult > 25: ult = time.time(); cada()
                time.sleep(passo)
            return None
        tarefas = lambda: inv("lista_tarefas")
        def fim(tipo, limite, desde=0):
            def c():
                v = [x for x in tarefas() if x["t"]["tarefa"] == tipo and x["id"] > desde]
                return v and all(x["estado"] not in ("fila", "rodando") for x in v)
            def m():
                x = next((x for x in tarefas() if x["estado"] == "rodando"), None)
                if x: print("   ", x["t"]["tarefa"], x["etapa"], round(x["prog"] * 100), "%", flush=True)
            s = espera(c, limite, m)
            v = [x for x in tarefas() if x["t"]["tarefa"] == tipo and x["id"] > desde]
            return s, v
        ult = lambda: max([x["id"] for x in tarefas()] or [0])

        pg.wait_for_selector("main")
        ini = inv("inicio")
        print("idioma do sistema", ini["idioma_sistema"], "versão", ini["versao"], flush=True)
        cfg = ini["config"]; cfg["idioma"] = "pt-BR"; cfg["pasta_saida"] = str(SAI)
        inv("config", {"nova": cfg}); pg.reload(); pg.wait_for_selector("main"); time.sleep(2)
        foto("vazio")
        ok("abre", "Solte aqui" in pg.inner_text("body"))

        # ------------------------------------------------ tratamento
        inv("adiciona", {"caminhos": [str(video)]})
        time.sleep(4); foto("baixando")
        def andar():
            x = next((x for x in tarefas() if x["estado"] == "rodando"), None)
            if x: print("   ", x["etapa"], round(x["prog"] * 100), "%", flush=True)
        t0 = time.time()
        espera(lambda: any(x["etapa"] in ("limpando", "regenerando") or x["estado"] in ("pronto", "erro") for x in tarefas()), 1500, andar)
        print("baixou os modelos em", round(time.time() - t0), "s", flush=True); t0 = time.time()
        time.sleep(6); foto("tratando")
        s, v = fim("trata", 1500)
        ok("trata", v and v[0]["estado"] == "pronto", f"{time.time()-t0:.0f}s para {D['dur']:.0f}s de vídeo; {v and v[0]['erro']}")
        manda()
        pg.wait_for_selector(".onda canvas", timeout=60000); time.sleep(3)
        foto("som")
        P = inv("abre", {"id": 1})
        print("diagnóstico", P["diag"], "sons", [(round(e["ini"], 1), e["tonal"]) for e in P["eventos"]], flush=True)
        ok("acha o bipe", any(e["tonal"] and abs(e["ini"] - 12) < 0.6 for e in P["eventos"]))
        vd = pg.evaluate("(() => { const v = document.querySelector('video'); return v ? [v.videoWidth, v.readyState, v.error && v.error.code] : null })()")
        ok("prévia do vídeo", vd and vd[0] > 0, vd)
        # reprodução
        pg.keyboard.press("Space"); time.sleep(4)
        pos = pg.inner_text(".rel strong"); foto("tocando"); pg.keyboard.press("Space")
        print("posição depois de 4 s:", pos, "(o Windows do GitHub não tem placa de som)", flush=True)

        manda()
        # ------------------------------------------------ transcrição e cortes
        if "cortes" in quais or "dub" in quais:
            pg.click("text=Cortes"); time.sleep(1); foto("cortes-antes")
            n = ult(); pg.click("button:has-text('Transcrever')")
            t0 = time.time(); s, v = fim("transcreve", 1500, n)
            ok("transcreve", v and v[0]["estado"] == "pronto", f"{time.time()-t0:.0f}s {v and v[0]['erro']}"); time.sleep(3)
            foto("cortes")
            P = inv("abre", {"id": 1}); E = P["edicao"]
            print("texto:", " ".join(w["txt"] for w in E["palavras"]), flush=True)
            print("idioma", E["idioma_fala"], "cortes", [[round(a, 2), round(c, 2)] for a, c in P["cortes"]], flush=True)
            ok("idioma detectado", E["idioma_fala"] == "pt", E["idioma_fala"]); ok("sugere cortes", len(P["cortes"]) > 0, len(P["cortes"]))
            # a fala que existe no som tem de estar no texto (o modelo às vezes pula frases inteiras)
            certo = " ".join(CERTO.get(k, "") for k in ("pt_1", "pt_2", "pt_3"))
            if certo.strip():
                k = lembra(certo, " ".join(w["txt"] for w in E["palavras"])); ok("transcreve tudo o que foi dito", k >= .75, f"{k:.0%} das palavras")
            # um som mantido (o bipe da impressora) não pode sair junto com o silêncio
            inv("ajusta", {"id": 1, "ajustes": E["ajustes"], "zonas": [{"ini": 11.9, "fim": 12.6, "modo": "sons", "nivel": 1.0}]}); time.sleep(1)
            C = inv("abre", {"id": 1})["cortes"]; ok("som mantido não é cortado", all(y <= 11.92 or x >= 12.58 for x, y in C), [[round(x, 2), round(y, 2)] for x, y in C])
            # cortar pelo texto
            sp = pg.query_selector_all("[data-i]"); a, c = sp[4].bounding_box(), sp[7].bounding_box()
            pg.mouse.move(a["x"] + 3, a["y"] + 8); pg.mouse.down(); pg.mouse.move(c["x"] + 6, c["y"] + 8, steps=6); pg.mouse.up(); time.sleep(.5); foto("texto-selecionado")
            pg.keyboard.press("Delete"); time.sleep(1)
            C = inv("abre", {"id": 1})["cortes"]; w = E["palavras"][5]; ok("corta pelo texto", any(x <= w["ini"] + .02 and y >= w["fim"] - .02 for x, y in C))
            foto("cortado")

        manda()
        # ------------------------------------------------ exportação
        if "exporta" in quais:
            orig = md5_quadros(video)
            pg.click(".topo .forte"); time.sleep(1.5); foto("exportar")
            n = ult(); pg.click("dialog footer .forte"); s, v = fim("exporta", 600, n)
            ok("exporta pelo botão", v and v[0]["estado"] == "pronto", v and (v[0]["erro"] or v[0]["saidas"])); time.sleep(1); foto("exportado")
            if v and v[0]["saidas"]:
                q = md5_quadros(v[0]["saidas"][0]); f = ficha(v[0]["saidas"][0]); so = set(orig)
                ok("cópia idêntica com cortes", q and all(x in so for x in q), f"{len(q)} de {len(orig)} quadros; {f}")
            def exp(nome, **k):
                n = ult(); d = SAI / nome
                inv("tarefa", {"t": {"tarefa": "exporta", "arq": 1, "itens": [{"destino": str(d), "cortes": False, **k}]}}); s, v = fim("exporta", 600, n)
                return (d if v and v[0]["estado"] == "pronto" and d.exists() else None), v and v[0]["erro"]
            for ext, fm in (("mp3", "mp3"), ("wav", "wav24"), ("flac", "flac"), ("m4a", "m4a"), ("ogg", "ogg"), ("opus", "opus")):
                d, e = exp(f"som.{ext}", tipo="audio", formato=fm, kbps=320)
                ok(f"áudio {ext}", d and abs(ficha(d)["dur"] - D["dur"]) < .12, e or (ficha(d), lufs(d)))
            d, e = exp("inteiro.mp4", tipo="video", kbps=320, manter_original=True)
            ok("vídeo inteiro idêntico", d and md5_quadros(d) == orig, e or ficha(d))
            if d: l = lufs(d); ok("volume no alvo e sem estourar", abs(l[0] + 14) < .8 and l[1] <= -.7, l)
            d, e = exp("trecho.mp4", tipo="video", kbps=320, trecho=[5.3, 14.9]); ok("trecho em cópia", d and all(x in set(orig) for x in md5_quadros(d)), e or ficha(d))
            d, e = exp("trecho exato.mp4", tipo="video", kbps=320, trecho=[5.3, 14.9], exato=True); ok("trecho exato", d and abs(ficha(d)["dv"] - 9.6) < .1, e or ficha(d))
            pg.evaluate("window.__TAURI__.core.invoke('texto_exporta', {id:1, destino: String.raw`%s`, tipo:'srt', cortes:true})" % (SAI / "legenda.srt")); print((SAI / "legenda.srt").read_text("utf-8")[:400], flush=True)
            # mkv passa pelo mesmo caminho e reaproveita os modelos já baixados
            inv("adiciona", {"caminhos": [str(T / "mesmo em mkv.mkv")]}); s, v = fim("trata", 900)
            n = ult(); inv("tarefa", {"t": {"tarefa": "exporta", "arq": 2, "itens": [{"destino": str(SAI / "mkv.mkv"), "tipo": "video", "kbps": 320, "cortes": False, "trecho": [4.2, 12.0]}]}}); s, v = fim("exporta", 600, n)
            ok("mkv cortado", v and v[0]["estado"] == "pronto", v and (v[0]["erro"] or ficha(SAI / "mkv.mkv")))
            inv("remove", {"id": 2}); pg.click("nav .item >> nth=0"); time.sleep(1)

        manda()
        # ------------------------------------------------ demonstração do site
        if "demo" in quais:
            lim = sorted(glob.glob(str(dados / "**/limpo/pt_*__limpo.wav"), recursive=True)); print(lim)
            for k, c in enumerate(lim[:4]):
                d = T / f"demo{k}.wav"
                ff("-i", c, "-f", "lavfi", "-i", "anoisesrc=color=brown:amplitude=1:r=48000:seed=3", "-f", "lavfi", "-i", "anoisesrc=color=pink:amplitude=1:r=48000:seed=9", "-f", "lavfi", "-i", "sine=119:r=48000", "-filter_complex",
                   "[0:a]aresample=48000,loudnorm=I=-24:LRA=11:TP=-3,aresample=48000,aecho=0.95:0.7:19|31|47:0.14|0.10|0.06[v];[1:a]volume=0.16,tremolo=f=6.5:d=0.25[a];[2:a]highpass=300,lowpass=5200,volume=0.035[b];[3:a]volume=0.014[h];[v][a][b][h]amix=4:normalize=0:duration=first[m]", "-map", "[m]", "-ac", 1, "-ar", 48000, d)
                n = ult(); inv("adiciona", {"caminhos": [str(d)]}); s2, v = fim("trata", 900, n); i = v and v[-1]["t"]["arq"]
                n = ult(); inv("tarefa", {"t": {"tarefa": "exporta", "arq": i, "itens": [{"destino": str(T / f"demo{k}-depois.wav"), "tipo": "audio", "formato": "wav24", "kbps": 0, "cortes": False}]}}); fim("exporta", 300, n)
                print("demo", k, inv("abre", {"id": i})["diag"], lufs(d), lufs(T / f"demo{k}-depois.wav"), flush=True)
                ff("-i", d, "-af", "loudnorm=I=-16:TP=-1.5:LRA=11", "-ar", 48000, "-b:a", "160k", telas / f"demo{k}-antes.mp3"); ff("-i", T / f"demo{k}-depois.wav", "-af", "loudnorm=I=-16:TP=-1.5:LRA=11", "-ar", 48000, "-b:a", "160k", telas / f"demo{k}-depois.mp3")
                inv("remove", {"id": i})
            pg.click("nav .item >> nth=0"); time.sleep(1)

        manda()
        # ------------------------------------------------ modelos
        if "modelos" in quais:
            pg.click('[title="Modelos de IA"]'); time.sleep(2); foto("modelos")
            pg.click("text=Procurar atualizações"); time.sleep(5); foto("modelos-atualizados")
            pg.fill("dialog form input", "whisper"); pg.click("dialog form button"); time.sleep(6)
            ok("busca modelos", len(pg.query_selector_all("dialog li.ach")) > 0, len(pg.query_selector_all("dialog li.ach"))); pg.mouse.wheel(0, 0); pg.query_selector("dialog li.ach") and pg.query_selector("dialog li.ach").scroll_into_view_if_needed(); foto("busca")
            pg.keyboard.press("Escape"); time.sleep(.5)
            for t, n in (("Configurações", "configuracoes"), ("Apoiar o projeto", "apoio")):
                pg.click(f'[title="{t}"]'); time.sleep(1); foto(n); pg.keyboard.press("Escape"); time.sleep(.4)

        manda()
        # ------------------------------------------------ dublagem
        if "dub" in quais:
            pg.click("text=Dublagem"); time.sleep(1); foto("dub-antes")
            for l in ("English (US)", "Español (Latinoamérica)", "हिन्दी"):
                c = pg.locator(f"li:has-text('{l}') input"); c.is_checked() or c.check()
            time.sleep(1); foto("dub-escolha")
            n = ult(); pg.click("aside .forte"); t0 = time.time(); time.sleep(20); foto("dublando")
            s, v = fim("dubla", 5400, n)
            ok("dubla", v and v[0]["estado"] == "pronto", f"{time.time()-t0:.0f}s {v and v[0]['erro']} {v and v[0]['saidas']}"); time.sleep(3); foto("dub-pronta")
            P = inv("abre", {"id": 1})
            for d in P["dublagens"]:
                print(f"== {d['idioma']} falada {d['falada']} {d['duracao']:.2f}s", flush=True)
                for l in d["linhas"]: print(f"  {l['ini']:6.2f}-{l['fim']:6.2f} (até {l['ate']:6.2f}) fala {l['dur']:5.2f}s ritmo {l['ritmo']:.2f} {l['aviso']:8} | {l['orig']} | {l['txt']}", flush=True)
                ok(f"tempo {d['idioma']}", all(l["dur"] <= l["ate"] - l["ini"] + .35 for l in d["linhas"]))
            for s in (v and v[0]["saidas"]) or []:
                f = ficha(s); print(Path(s).name, f, lufs(s), flush=True)
            for s in SAI.glob("* - *.mp3"):
                ff("-i", s, "-ac", 1, "-b:a", "64k", telas / s.name.replace(" ", "_"))
            # a fala dublada tem de ser entendida: transcreve de volta e compara com o texto
            textos = {d["idioma"]: " ".join(l["txt"] for l in d["linhas"]) for d in P["dublagens"]}
            for l, curto in (("en-US", "en"), ("es-419", "es"), ("hi-IN", "hi")):
                f = SAI / f"aula de teste - {l}.mp3"
                if not f.exists(): continue
                n = ult(); inv("adiciona", {"caminhos": [str(f)]}); s, v = fim("trata", 900, n); i = v and v[-1]["t"]["arq"]
                n = ult(); inv("tarefa", {"t": {"tarefa": "transcreve", "arq": i, "idioma": curto}}); t0 = time.time(); s, v = fim("transcreve", 2400, n)
                tx = " ".join(w["txt"] for w in inv("abre", {"id": i})["edicao"]["palavras"]); k = lembra(textos.get(l, ""), tx)
                ok(f"dublagem {l} é entendida", v and v[0]["estado"] == "pronto" and k > (.35 if l == "hi-IN" else .7), f"{k:.0%} em {time.time()-t0:.0f}s {v and v[0]['erro']} | {tx}")
                inv("remove", {"id": i})
            # um vídeo só com todas as faixas
            n = ult(); inv("tarefa", {"t": {"tarefa": "dubla", "arq": 1, "idiomas": ["en-US", "es-419", "hi-IN"], "com_cortes": True, "saida": {"pasta": str(T / "junto"), "audio": None, "video": False, "junto": True}}}); s, v = fim("dubla", 900, n)
            f = v and v[0]["saidas"] and ficha(v[0]["saidas"][0]); ok("um vídeo com todas as faixas", f and len(f["a"]) == 4 and len({a[2] for a in f["a"]}) == 4, v and (v[0]["erro"], f))
            # revisão de erros com a IA que já foi baixada para traduzir
            n = ult(); inv("tarefa", {"t": {"tarefa": "revisa_erros", "arq": 1}}); t0 = time.time(); s, v = fim("revisa_erros", 1500, n)
            ok("procura erros com IA", v and v[0]["estado"] == "pronto", f"{time.time()-t0:.0f}s {v and v[0]['erro']} {[(i['motivo'], i['txt'], i['ativo']) for i in inv('abre', {'id': 1})['edicao']['itens'] if i['txt']]}")
        # ------------------------------------------------ fotos grandes, para o site
        if "site" in quais:
            pg.click("nav .item >> nth=0"); cdp = b.contexts[0].new_cdp_session(pg)
            cdp.send("Emulation.setDeviceMetricsOverride", {"width": 1440, "height": 860, "deviceScaleFactor": 1.5, "mobile": False}); time.sleep(2)
            for aba in ("Som", "Cortes", "Dublagem"):
                pg.click(f".topo >> text={aba}"); time.sleep(1.5)
                (telas / f"site-{aba.lower()}.png").write_bytes(__import__("base64").b64decode(cdp.send("Page.captureScreenshot", {"format": "png"})["data"]))
            cdp.send("Emulation.clearDeviceMetricsOverride")
        ok("nenhum erro na janela", not erros, erros[:5])
        b.close()
except BaseException:
    traceback.print_exc()
    falhas.append("o teste parou no meio")
finally:
    time.sleep(1)
    p.terminate(); time.sleep(3)
    viv = subprocess.run(["tasklist"], capture_output=True, text=True, encoding="utf-8", errors="replace").stdout
    ok("nada fica rodando depois de fechar", not re.search(r"zonos3-server|llama-server|whisper-cli", viv))
    json.dump(R, open(telas / "resultado.json", "w"), ensure_ascii=False, indent=1)
print("\nFALHAS:", falhas or "nenhuma")
sys.exit(1 if falhas else 0)
