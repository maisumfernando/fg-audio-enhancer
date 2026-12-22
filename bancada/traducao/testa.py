"""Traduz um roteiro curto respeitando o tempo de cada frase e mostra o resultado para leitura."""
import json, sys, time, urllib.request
F = [("Muita gente compra uma impressora nova e desiste na primeira tentativa de ligar no Wi-Fi.", 5.2),
     ("O problema quase nunca é a impressora.", 2.3),
     ("Na maioria das vezes, o celular está na rede de cinco giga, e ela só enxerga a de dois ponto quatro.", 6.0),
     ("Então, antes de qualquer coisa, abra as configurações do roteador e separe as duas redes.", 5.1),
     ("Feito isso, segure o botão de Wi-Fi por cinco segundos, até a luz começar a piscar.", 4.8),
     ("Esse bipe que você ouviu agora significa que ela entrou no modo de conexão.", 4.2),
     ("Se não deu certo, calma, porque existe um segundo caminho.", 3.4),
     ("Você pode economizar perto de duzentos reais por ano só trocando o cartucho pela versão com tanque de tinta.", 6.1),
     ("E aqui fica uma ressalva importante: a garantia cobre defeito de fábrica, mas não cobre mau uso.", 5.6),
     ("Se este vídeo ajudou, deixe o seu gostei, inscreva-se no canal e conte nos comentários qual é a sua impressora.", 6.4)]
CPS = {"en-US": ("American English", 15.5), "en-GB": ("British English (British spelling, vocabulary and idiom)", 15.5), "es-419": ("neutral Latin American Spanish, understood in every Spanish-speaking country (use 'ustedes'/'tú', avoid regional slang)", 16.5), "fr": ("French", 16), "de": ("German", 15.5), "hi": ("Hindi in Devanagari, natural spoken style", 13), "zh": ("Mandarin Chinese in Simplified characters", 4.8), "ja": ("Japanese, polite spoken style", 7.5), "id": ("Indonesian", 16), "ms": ("Malay (Malaysia)", 16)}
U = "http://127.0.0.1:8099/v1/chat/completions"
def pede(sis, usr, esquema):
    c = dict(messages=[dict(role="system", content=sis), dict(role="user", content=usr)], temperature=0.2, max_tokens=4000, response_format=dict(type="json_schema", json_schema=dict(name="r", schema=esquema)), chat_template_kwargs=dict(enable_thinking=False))
    t = time.time(); r = json.load(urllib.request.urlopen(urllib.request.Request(U, json.dumps(c).encode(), {"Content-Type": "application/json"}), timeout=1500))
    return json.loads(r["choices"][0]["message"]["content"]), time.time() - t, r["usage"]["completion_tokens"]
for cod, (nome, cps) in CPS.items():
    linhas = [dict(id=i + 1, pt=t, max_chars=int(d * cps)) for i, (t, d) in enumerate(F)]
    sis = f"You translate the narration of a Brazilian YouTube tutorial for dubbing into {nome}. Write what a native narrator would naturally say aloud, not a literal translation. Keep the meaning, tone, product names and facts. Spell out numbers and units as they are spoken. Each line is spoken in a fixed time slot: stay within max_chars characters, and use at least 70% of it; when the line would be too long, rephrase it shorter without dropping facts. Convert nothing (keep currencies). Return JSON with one translation per id, same order."
    esq = dict(type="object", properties=dict(lines=dict(type="array", minItems=len(F), maxItems=len(F), items=dict(type="object", properties=dict(id=dict(type="integer"), text=dict(type="string")), required=["id", "text"]))), required=["lines"])
    try:
        r, s, n = pede(sis, json.dumps(linhas, ensure_ascii=False), esq)
        print(f"\n== {cod}  {s:.0f}s {n} fichas ({n/s:.1f}/s)")
        for l, o in zip(r["lines"], linhas): print(f"{len(l['text']):4d}/{o['max_chars']:<4d} {l['text']}")
    except Exception as e: print(cod, "ERRO", e)
