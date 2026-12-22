#!/usr/bin/env python3
"""Baixa os modelos das fontes oficiais, confere e grava no formato que o programa usa.

Os pesos ficam guardados em 16 bits (metade do download) e o ONNX Runtime os expande para 32 bits ao abrir,
então a velocidade é a mesma do original. Uso: prepara_modelos.py <pasta de saída>
"""
import hashlib, json, os, sys
import numpy as np, onnx
from huggingface_hub import hf_hub_download
from onnx import TensorProto, helper, numpy_helper

FONTES = {
    "limpeza.onnx": dict(repo="OpenVoiceOS-Model-Exports/mossformer2", rev="0d91401f480ab971bb26daa108771c5fc9c8cfeb", arq="mossformer2_48k.onnx",
                         modelo="MossFormer2 SE 48K", autor="Alibaba (ClearerVoice-Studio)", licenca="Apache-2.0", origem="https://huggingface.co/alibabasglab/MossFormer2_SE_48K"),
    "regenera-ouvido.onnx": dict(repo="OpenVoiceOS-Model-Exports/unipase", rev="d8b02fd63974552bd99a8db8fd95ea146155a5c8", arq="encoder_adapter.onnx",
                                 modelo="UniPASE", autor="Xiaobin Rong e outros (Universidade de Nanjing)", licenca="Apache-2.0", origem="https://huggingface.co/Xiaobin-Rong/unipase"),
    "regenera-voz.onnx": dict(repo="OpenVoiceOS-Model-Exports/unipase", rev="d8b02fd63974552bd99a8db8fd95ea146155a5c8", arq="vocoder.onnx",
                              modelo="UniPASE", autor="Xiaobin Rong e outros (Universidade de Nanjing)", licenca="Apache-2.0", origem="https://huggingface.co/Xiaobin-Rong/unipase"),
}


def meia_precisao(m):
    g = m.graph; novos, nos = [], []
    for t in g.initializer:
        if t.data_type == TensorProto.FLOAT and np.prod(t.dims) >= 1024:
            a = numpy_helper.to_array(t)
            if np.abs(a).max() < 65000 and (np.abs(a[a != 0]).min() if (a != 0).any() else 1) > 0:
                novos.append(numpy_helper.from_array(a.astype(np.float16), t.name + "_f16")); nos.append(helper.make_node("Cast", [t.name + "_f16"], [t.name], to=TensorProto.FLOAT, name=t.name + "_expande"))
                continue
        novos.append(t)
    velhos = list(g.node); del g.initializer[:]; del g.node[:]
    g.initializer.extend(novos); g.node.extend(nos + velhos)
    return m


if __name__ == "__main__":
    out = sys.argv[1]; os.makedirs(out, exist_ok=True); ficha = {}
    for nome, f in FONTES.items():
        p = hf_hub_download(f["repo"], f["arq"], revision=f["rev"])
        h0 = hashlib.sha256(open(p, "rb").read()).hexdigest()
        m = meia_precisao(onnx.load(p)); d = os.path.join(out, nome); onnx.save(m, d)
        b = open(d, "rb").read(); ficha[nome] = dict(bytes=len(b), sha256=hashlib.sha256(b).hexdigest(), fonte=f"{f['repo']}@{f['rev']}/{f['arq']}", sha256_fonte=h0, **{k: f[k] for k in ("modelo", "autor", "licenca", "origem")})
        print(nome, len(b), ficha[nome]["sha256"], "fonte", h0, flush=True)
    json.dump(ficha, open(os.path.join(out, "ficha.json"), "w"), ensure_ascii=False, indent=1)
