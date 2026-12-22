#!/usr/bin/env python3
"""Gera modelos/catalogo.json: o que o programa pode baixar, de onde, com que licença e com que SHA-256.

Uso: catalogo.py <SHA256SUMS.txt e tamanhos da versão de componentes, em json> <saída>
Arquivos do Hugging Face ficam presos a uma revisão, para nunca mudarem sem que o catálogo mude.
"""
import json, sys
from huggingface_hub import HfApi

VERSAO = 1
REPO = "https://github.com/maisumfernando/fg-audio-enhancer/releases/download/componentes-1/"
comp = json.load(open(sys.argv[1]))
api = HfApi()


def da_versao(nome, abre=""):
    c = comp[nome]
    return dict(nome=nome, url=REPO + nome, sha256=c["sha256"], bytes=c["bytes"], **({"abre": abre} if abre else {}))


def do_hf(repo, arqs, confere=None):
    i = api.model_info(repo, files_metadata=True)
    f = {s.rfilename: s for s in i.siblings}
    r = []
    for a in arqs:
        s = f[a]
        h = s.lfs.sha256
        if confere and confere.get(a) and confere[a] != h:
            sys.exit(f"{repo}/{a} mudou desde a conferência: {h}")
        r.append(dict(nome=a.split("/")[-1], url=f"https://huggingface.co/{repo}/resolve/{i.sha}/{a}", sha256=h, bytes=s.size))
    lic = (i.card_data or {}).get("license") if i.card_data else None
    print(repo, i.sha, lic, [(x["nome"], x["bytes"]) for x in r], file=sys.stderr)
    return r


PARAKEET = ["bg", "hr", "cs", "da", "nl", "en", "et", "fi", "fr", "de", "el", "hu", "it", "lv", "lt", "mt", "pl", "pt", "ro", "sk", "sl", "es", "sv", "ru", "uk"]
itens = [
    dict(id="tratamento-fg-1", funcao="tratamento", nome="FG Voz 1", autor="MossFormer2 (Alibaba) + UniPASE", licenca="Apache 2.0", comercial=True, pagina="https://github.com/maisumfernando/fg-audio-enhancer/blob/main/LICENCAS-DE-TERCEIROS.md",
         adaptador="fg-1", padrao=True, essencial=True, arquivos=[da_versao(n) for n in ("limpeza.onnx", "regenera-ouvido.onnx", "regenera-voz.onnx")]),
    dict(id="transcricao-parakeet", funcao="transcricao", nome="Parakeet TDT 0.6B v3", autor="NVIDIA", licenca="CC BY 4.0", comercial=True, pagina="https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3",
         adaptador="parakeet", padrao=True, idiomas=PARAKEET, arquivos=[da_versao(n) for n in ("encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt")]),
    dict(id="transcricao-whisper", funcao="transcricao", nome="Whisper large v3 turbo", autor="OpenAI", licenca="MIT", comercial=True, pagina="https://huggingface.co/openai/whisper-large-v3-turbo",
         adaptador="whisper", precisa=["motor-whisper"], arquivos=do_hf("ggerganov/whisper.cpp", ["ggml-large-v3-turbo-q5_0.bin"])),
    dict(id="traducao-gemma4-e4b", funcao="traducao", nome="Gemma 4 E4B", autor="Google", licenca="Apache 2.0", comercial=True, pagina="https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf",
         adaptador="gguf", padrao=True, precisa=["motor-traducao"], arquivos=do_hf("google/gemma-4-E4B-it-qat-q4_0-gguf", ["gemma-4-E4B_q4_0-it.gguf"], {"gemma-4-E4B_q4_0-it.gguf": "676c35070db6dbe52f93e9c864ee0fba4eddea94b9c875d9cb10daff453fbaee"})),
    dict(id="voz-zonos3-mini", funcao="voz", nome="ZONOS3 Mini", autor="Zyphra", licenca="Apache 2.0", comercial=True, pagina="https://huggingface.co/Zyphra/ZONOS3-Mini",
         adaptador="zonos", padrao=True, precisa=["motor-voz"], arquivos=do_hf("Zyphra/ZONOS3-Mini", ["gguf/backbone-ptq.gguf", "gguf/zac-keep2.gguf", "gguf/spk-encoder.gguf", "gguf/steer.gguf"],
         {"gguf/backbone-ptq.gguf": "66fceb6d73a8c30bde80249e4112bb308380ab7f3384fa11c8e4048115e4ceec", "gguf/zac-keep2.gguf": "834e5b70b88294afc3c702a478487e0664dcc6b574c16fc6167d72444aabeafd", "gguf/spk-encoder.gguf": "9539f340b70be246005403b9c254732e180e85e0b3c57fb1973f0d6bc6c59bdc", "gguf/steer.gguf": "6e8e3f86e89a09801ce083b9286f43263ec696acfaff72e25aca537aa9efa90c"})),
]
G12 = [s for s in api.model_info("google/gemma-4-12B-it-qat-q4_0-gguf").siblings if s.rfilename.endswith(".gguf") and "mmproj" not in s.rfilename]
itens.insert(4, dict(id="traducao-gemma4-12b", funcao="traducao", nome="Gemma 4 12B", autor="Google", licenca="Apache 2.0", comercial=True, pagina="https://huggingface.co/google/gemma-4-12B-it-qat-q4_0-gguf",
     adaptador="gguf", precisa=["motor-traducao"], arquivos=do_hf("google/gemma-4-12B-it-qat-q4_0-gguf", [G12[0].rfilename])))
M = lambda id, nome, autor, pag, zipe: dict(id=id, funcao="motor", nome=nome, autor=autor, licenca="MIT", comercial=True, pagina=pag, adaptador="motor", arquivos=[da_versao(zipe, "zip")])
itens += [
    M("motor-voz", "Servidor de voz ZONOS3", "Zyphra", "https://github.com/Zyphra/ZONOS3-Mini", "motor-voz-win-x64.zip"),
    M("motor-whisper", "whisper.cpp", "ggml-org", "https://github.com/ggml-org/whisper.cpp", "motor-whisper-win-x64.zip"),
    M("motor-traducao", "llama.cpp", "ggml-org", "https://github.com/ggml-org/llama.cpp", "motor-traducao-win-x64.zip"),
]
json.dump(dict(versao=VERSAO, itens=itens), open(sys.argv[2], "w"), ensure_ascii=False, indent=1)
