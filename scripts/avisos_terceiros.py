# Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Gera THIRD-PARTY-NOTICES.md das bibliotecas Rust
"""Lista as bibliotecas que entram no GizNaTela.exe (dependências normais, no Windows), com versão, licença e o texto
da licença tirado do próprio pacote baixado pelo cargo. MIT e Apache pedem que o aviso acompanhe o programa: o
arquivo vai no instalador e na versão portátil. Uso (PowerShell, com o cargo no PATH): python scripts/avisos_terceiros.py"""
import json
import subprocess
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--filter-platform",
                                  "x86_64-pc-windows-msvc"], cwd=RAIZ, capture_output=True, check=True).stdout)
pacotes = {p["id"]: p for p in meta["packages"]}
nos = {n["id"]: n for n in meta["resolve"]["nodes"]}
raiz = meta["resolve"]["root"]

# só o que vai para o programa: dependências normais (nem de build nem de teste), a partir do giz-na-tela
vistos, fila = set(), [raiz]
while fila:
    i = fila.pop()
    for d in nos[i]["deps"]:
        if any(k["kind"] is None for k in d["dep_kinds"]) and d["pkg"] not in vistos:
            vistos.add(d["pkg"])
            fila.append(d["pkg"])

MIT = """MIT License

Copyright (c) {autores}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
lista = sorted((pacotes[i] for i in vistos), key=lambda p: (p["name"], p["version"]))
partes = ["# Avisos de terceiros do Giz na Tela\n",
          "O Giz na Tela (licença MIT, ver LICENSE) é feito com as bibliotecas abaixo, cada uma com a sua licença. "
          "Usa também o WebView2 da Microsoft, que já vem no Windows 10 e 11 atualizados: o programa e o pacote comum não "
          "o levam; só o pacote para escola sem internet leva junto o instalador oficial da Microsoft, sem mudança, "
          "com a licença dela. As bibliotecas com licença MPL-2.0 são usadas sem mudança; o código-fonte de cada uma, na "
          "versão da lista, está em crates.io.\n",
          "| Biblioteca | Versão | Licença |", "|---|---|---|"]
partes += [f"| {p['name']} | {p['version']} | {p.get('license') or 'ver texto'} |" for p in lista]
partes.append("\n## Textos das licenças\n")
for p in lista:
    pasta = Path(p["manifest_path"]).parent
    arqs = sorted(a for a in pasta.iterdir() if a.is_file() and a.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")))
    partes.append(f"### {p['name']} {p['version']}\n")
    if not arqs:
        # o pacote não traz o arquivo (achado 11 da auditoria da 1.4.2): vai o texto padrão, com os autores do pacote
        autores = ", ".join(p.get("authors") or []) or f"os autores de {p['name']}"
        if (p.get("license") or "").startswith("MIT"):
            partes.append(f"Licença: MIT. O pacote não traz o arquivo; segue o texto padrão.\n\n```\n{MIT.format(autores=autores)}\n```\n")
        elif "MPL-2.0" in (p.get("license") or ""):
            partes.append(f"Licença: MPL-2.0 ({autores}). O pacote não traz o arquivo; o texto está em "
                          "https://mozilla.org/MPL/2.0/ e o código-fonte desta versão em "
                          f"https://crates.io/crates/{p['name']}/{p['version']}.\n")
        else:
            partes.append(f"Licença: {p.get('license')} ({autores}). O pacote não traz o arquivo; vale o texto padrão dessa licença.\n")
    for a in arqs:
        partes.append(f"`{a.name}`\n\n```\n{a.read_text(encoding='utf-8', errors='replace').strip()}\n```\n")
(RAIZ / "THIRD-PARTY-NOTICES.md").write_text("\n".join(partes), encoding="utf-8", newline="\n")
print(f"ok: {len(lista)} bibliotecas em THIRD-PARTY-NOTICES.md")
