# Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Lê os recursos do Windows de um exe (PE)
"""R5-05 da 5ª auditoria: confere o manifesto (RT_MANIFEST) e o VERSIONINFO (RT_VERSION) lendo a tabela de recursos do
próprio executável, não trechos de texto soltos no arquivo. Usado pelo tests/testar_versao.py e, no build, sobre o exe
de dentro de cada zip.
Uso: python tests/recursos_exe.py --exe CAMINHO | --zip ZIP [--zip ZIP ...]  (--versao X.Y.Z)"""
import argparse
import io
import struct
import sys
import xml.etree.ElementTree as ET
import zipfile

RT_VERSION, RT_MANIFEST = 16, 24


class NaoEhExe(ValueError):
    pass


def recursos(b):
    """{tipo: [bytes, ...]} da tabela de recursos de um PE; NaoEhExe se não houver cabeçalho ou tabela"""
    if len(b) < 0x40 or b[:2] != b"MZ":
        raise NaoEhExe("sem cabeçalho MZ")
    pe = struct.unpack_from("<I", b, 0x3C)[0]
    if b[pe:pe + 4] != b"PE\0\0":
        raise NaoEhExe("sem assinatura PE")
    nsec, tam_opc = struct.unpack_from("<H", b, pe + 6)[0], struct.unpack_from("<H", b, pe + 20)[0]
    opc = pe + 24
    magico = struct.unpack_from("<H", b, opc)[0]
    dirs = opc + (112 if magico == 0x20B else 96)
    rva_rec, tam_rec = struct.unpack_from("<II", b, dirs + 2 * 8)
    if not rva_rec or not tam_rec:
        raise NaoEhExe("sem tabela de recursos")
    secoes = []
    for i in range(nsec):
        s = opc + tam_opc + 40 * i
        vtam, vend, rtam, rpos = struct.unpack_from("<IIII", b, s + 8)
        secoes.append((vend, max(vtam, rtam), rpos))

    def pos(rva):
        for vend, tam, rpos in secoes:
            if vend <= rva < vend + tam:
                return rpos + rva - vend
        raise NaoEhExe(f"RVA {rva:#x} fora das seções")

    base = pos(rva_rec)

    def entradas(off):
        nomes, ids = struct.unpack_from("<HH", b, base + off + 12)
        for k in range(nomes + ids):
            nome, dado = struct.unpack_from("<II", b, base + off + 16 + 8 * k)
            yield nome, dado

    saida = {}
    for tipo, d1 in entradas(0):
        if not d1 & 0x80000000:
            continue
        for _, d2 in entradas(d1 & 0x7FFFFFFF):
            alvos = entradas(d2 & 0x7FFFFFFF) if d2 & 0x80000000 else [(0, d2)]
            for _, d3 in alvos:
                rva, tam = struct.unpack_from("<II", b, base + d3)
                p = pos(rva)
                saida.setdefault(tipo & 0xFFFF if not tipo & 0x80000000 else -1, []).append(b[p:p + tam])
    return saida


def textos_da_versao(v):
    """os pares chave/valor do StringFileInfo de um VS_VERSIONINFO"""
    pares = {}

    def bloco(i, fim, profundidade):
        while i + 6 <= fim:
            tam, tam_valor, tipo = struct.unpack_from("<HHH", v, i)
            if tam == 0:
                break
            fim_bloco = min(fim, i + tam)
            k = i + 6
            # R6-07: a chave termina dentro do bloco; se não terminar, o bloco está incompleto e a leitura para
            while k + 2 <= fim_bloco and v[k:k + 2] != b"\0\0":
                k += 2
            if k + 2 > fim_bloco:
                break
            chave = v[i + 6:k].decode("utf-16-le")
            k = (k + 2 + 3) & ~3
            n = tam_valor * 2 if tipo == 1 else tam_valor
            if profundidade == 3:   # VS_VERSION_INFO > StringFileInfo > StringTable > String
                pares[chave] = v[k:k + n].decode("utf-16-le").rstrip("\0")
            filhos = (k + n + 3) & ~3
            if profundidade < 3 and (profundidade > 0 or chave == "VS_VERSION_INFO"):
                bloco(filhos, i + tam, profundidade + 1)
            i = (i + tam + 3) & ~3

    bloco(0, len(v), 0)
    return pares


def mesma_versao(valor, versao):
    """R6-06: compara os números inteiros (1.4.3 e 1.4.3.0 são a mesma; 1.4.30 e 1.4.4 não)"""
    def partes(x):
        try:
            n = [int(p) for p in str(x).strip().split(".")]
        except ValueError:
            return None
        while len(n) > 1 and n[-1] == 0:
            n.pop()
        return n
    return valor is not None and partes(valor) is not None and partes(valor) == partes(versao)


def conferir(b, versao=None):
    """lista de falhas do manifesto e do VERSIONINFO do exe em bytes"""
    try:
        r = recursos(b)
    except (NaoEhExe, struct.error) as e:
        return [f"não é um executável com recursos ({e})"]
    falhas = []
    man = r.get(RT_MANIFEST, [])
    if len(man) != 1:
        falhas.append(f"{len(man)} manifestos (RT_MANIFEST) no exe")
    else:
        m = man[0]
        if any(x > 127 for x in m):
            falhas.append("manifesto com caractere fora do ASCII (erro 14001)")
        try:
            # o tauri-winres embute o manifesto com um espaço antes do <?xml e as quebras de linha trocadas por espaços;
            # o Windows aceita assim (o exe da rc.7 rodou a bateria toda na VM)
            raiz = ET.fromstring(m.decode("ascii", "replace").strip(" \t\r\n\0"))
        except ET.ParseError as e:
            falhas.append(f"manifesto não é XML válido ({e})")
            raiz = None
        if raiz is not None:
            def todos(nome):
                return [e for e in raiz.iter() if e.tag.rsplit("}", 1)[-1] == nome]
            if not any((e.text or "").strip() == "PerMonitorV2" for e in todos("dpiAwareness")):
                falhas.append("manifesto sem dpiAwareness PerMonitorV2")
            if not any((e.text or "").strip() == "true/pm" for e in todos("dpiAware")):
                falhas.append("manifesto sem dpiAware true/pm")
            if not any(e.get("name") == "Microsoft.Windows.Common-Controls" and e.get("version") == "6.0.0.0"
                       for e in todos("assemblyIdentity")):
                falhas.append("manifesto sem os controles comuns 6.0.0.0")
            if [e.get("level") for e in todos("requestedExecutionLevel")] != ["asInvoker"]:
                falhas.append("manifesto sem requestedExecutionLevel asInvoker")
            if not any(e.get("Id") == "{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}" for e in todos("supportedOS")):
                falhas.append("manifesto sem supportedOS do Windows 10 e 11")
    ver = r.get(RT_VERSION, [])
    if len(ver) != 1:
        falhas.append(f"{len(ver)} VERSIONINFO (RT_VERSION) no exe")
    else:
        t = textos_da_versao(ver[0])
        esperado = {"OriginalFilename": "GizNaTela.exe", "InternalName": "GizNaTela", "ProductName": "Giz na Tela"}
        for chave, valor in esperado.items():
            if t.get(chave) != valor:
                falhas.append(f"VERSIONINFO {chave} = {t.get(chave)!r}, esperado {valor!r}")
        if versao:
            for chave in ("FileVersion", "ProductVersion"):
                if not mesma_versao(t.get(chave), versao):
                    falhas.append(f"VERSIONINFO {chave} = {t.get(chave)!r}, esperado {versao}")
    return falhas


def controles():
    """os controles da 5ª auditoria: texto solto (o XML e os nomes em UTF-16) não pode passar por exe"""
    xml = (b'<assembly><dpiAwareness>PerMonitorV2</dpiAwareness><dpiAware>true/pm</dpiAware></assembly>')
    texto = xml + b"\0" * (len(xml) % 2) + "OriginalFilename InternalName GizNaTela.exe".encode("utf-16-le")
    return [conferir(b""), conferir(xml), conferir(texto), conferir(b"MZ" + b"\0" * 200)]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", action="append", default=[])
    ap.add_argument("--zip", action="append", default=[])
    ap.add_argument("--versao")
    o = ap.parse_args()
    if not o.exe and not o.zip:
        ap.error("diga --exe ou --zip")
    erros = 0
    for c in controles():
        if not c:
            print("  FALHA: um controle de texto passou por exe")
            erros += 1
    for caminho in o.exe:
        f = conferir(open(caminho, "rb").read(), o.versao)
        print(f"  {'ok  ' if not f else 'FALHA'} recursos do exe {caminho}" + "".join(f"\n    - {x}" for x in f))
        erros += len(f)
    for z in o.zip:
        with zipfile.ZipFile(z) as zz:
            exes = [n for n in zz.namelist() if n.lower().endswith(".exe") and "WebView2" not in n]
            if len(exes) != 1:
                print(f"  FALHA: {z} tem {len(exes)} exe do Giz na Tela")
                erros += 1
                continue
            f = conferir(zz.read(exes[0]), o.versao)
            print(f"  {'ok  ' if not f else 'FALHA'} recursos do {exes[0]} dentro de {z}" + "".join(f"\n    - {x}" for x in f))
            erros += len(f)
    sys.exit(1 if erros else 0)


if __name__ == "__main__":
    sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding="utf-8")
    main()
