"""Erro de palavra de cada versão do som, por condição, e quantas palavras sumiram."""
import json, sys, collections
L = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8") if l.startswith("{")]
w = lambda t: "".join(c for c in t.lower() if c.isalnum() or c.isspace()).split()
certo = {l["clipe"]: w(l["txt"]) for l in L if l["versao"] == "certo"}
for c in {k.split("__")[1] for k in certo}:
    certo["junto__" + c] = sum((certo[k] for k in sorted(certo) if k.startswith("pt") and k.endswith("__" + c)), [])
def erro(a, b):
    # (erros, palavras que sumiram)
    d = [[(j, 0) for j in range(len(b) + 1)]]
    for i, x in enumerate(a, 1):
        d.append([(i, i)])
        for j, y in enumerate(b, 1):
            s, t, u = d[i - 1][j - 1], d[i - 1][j], d[i][j - 1]
            d[i].append(min((s[0] + (x != y), s[1]), (t[0] + 1, t[1] + 1), (u[0] + 1, u[1])))
    return d[-1][-1]
R = collections.defaultdict(lambda: [0, 0, 0]); T = {}
for l in L:
    if l["versao"] == "certo": continue
    q, c = l["clipe"].split("__"); g = "junto" if q == "junto" else "só"
    e, s = erro(certo[l["clipe"]], w(l["txt"])); n = len(certo[l["clipe"]])
    for k in ((g, l["versao"], c), (g, l["versao"], "TODAS")):
        R[k][0] += e; R[k][1] += s; R[k][2] += n
    T[l["clipe"], l["versao"]] = (100 * e / max(n, 1), l["txt"])
for g in ("só", "junto"):
    cs = sorted({k[2] for k in R if k[0] == g}, key=lambda c: (c == "TODAS", c)); vs = list(dict.fromkeys(l["versao"] for l in L if l["versao"] != "certo" and (l["clipe"].startswith("junto")) == (g == "junto")))
    print(f"\n== {g}: erro% (sumiram%)\n{'':24}" + "".join(f"{c[:14]:>15}" for c in cs))
    for v in vs: print(f"{v:24}" + "".join(f"{100*R[g,v,c][0]/max(R[g,v,c][2],1):8.1f} ({100*R[g,v,c][1]/max(R[g,v,c][2],1):4.1f})" for c in cs))
for (c, v), (e, t) in sorted(T.items()):
    if c.startswith("junto") and v in ("pedaço 11", "pedaço 14"): print(f"\n{c} {v} {e:.0f}%: {t}".replace("\n\n", " "))
