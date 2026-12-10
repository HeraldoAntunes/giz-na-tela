# Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Limpa o que um teste interrompido deixou para trás
"""Um teste com janela interrompido no meio (o turno parado, o processo do Python morto) não chega ao `atexit`: o
programa de teste, o WebView2 dele e as pastas no Temp ficam. Em 10/12/2026 um exe de diagnóstico (com outro nome
de arquivo, que uma busca por "GizNaTela" não acha) ficou aberto com a camada na tela do professor.

Esta limpeza acha tudo **pelo caminho**, nunca só pelo nome do processo:
- pastas no Temp com os prefixos dos testes (giz-na-tela-rodada-, giz-perfil-, giz-t1-, giz-teste-);
- processos cujo exe está dentro dessas pastas, ou cuja linha de comando aponta para elas (--dados, --user-data-dir);
- o Giz na Tela instalado (%LOCALAPPDATA%\\Programs\\Giz na Tela) e programas de outras pessoas nunca entram.
Fecha cada processo pelo PID e apaga cada pasta pelo nome, uma a uma. Roda sozinha (depois de uma interrupção) e no
começo de cada bateria (testar_comandos, testar_queda e os que importam o testar_comandos).
Uso: python tests/limpar_sobras.py [--prever]"""
import json
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

PREFIXOS = ("giz-na-tela-rodada-", "giz-perfil-", "giz-t1-", "giz-teste-")
INSTALADO = "\\programs\\giz na tela\\"


def pastas_de_teste():
    temp = Path(tempfile.gettempdir())
    # o testar_comandos troca o Temp por uma pasta da rodada: olha também a pasta de cima
    rodada = temp.name.startswith(PREFIXOS)
    raizes = {temp, temp.parent} if rodada else {temp}
    # a pasta da rodada que está começando agora (o próprio Temp, quando é uma) e o que está dentro dela não são sobras
    return sorted(p for r in raizes if r.exists() for p in r.iterdir()
                  if p.is_dir() and p.name.startswith(PREFIXOS) and p != temp and not (rodada and temp in p.parents))


def processos():
    ps = ("[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-CimInstance Win32_Process | "
          "Select-Object ProcessId, Name, ExecutablePath, CommandLine | ConvertTo-Json -Compress")
    r = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True, encoding="utf-8",
                       errors="replace")
    try:
        dados = json.loads(r.stdout or "")
    except ValueError:
        # sem a lista não dá para saber o que é sobra: para aqui, em vez de seguir como se não houvesse nada
        raise SystemExit("  limpar_sobras: não consegui listar os processos; nada foi fechado nem apagado")
    return dados if isinstance(dados, list) else [dados]


def sobras(pastas):
    nomes = [p.name.lower() for p in pastas]
    achados = []
    for p in processos():
        caminho = (p.get("ExecutablePath") or "").lower()
        linha = (p.get("CommandLine") or "").lower()
        if INSTALADO in caminho:
            continue   # o Giz na Tela do professor nunca
        if any(n in caminho or n in linha for n in nomes):
            achados.append(p)
    return achados


def limpar(prever=False):
    pastas = pastas_de_teste()
    procs = sobras(pastas)
    for p in procs:
        print(f"  {'fecharia' if prever else 'fechando'} PID {p['ProcessId']} {p['Name']}")
        if not prever:
            subprocess.run(["taskkill", "/PID", str(p["ProcessId"]), "/F"], capture_output=True)
    if procs and not prever:
        time.sleep(2)   # o WebView2 solta os arquivos
    for pasta in pastas:
        print(f"  {'apagaria' if prever else 'apagando'} {pasta.name}")
        if not prever:
            shutil.rmtree(pasta, ignore_errors=True)
            if pasta.exists():
                print(f"  AVISO: ficou (arquivo preso): {pasta}")
    if not procs and not pastas:
        print("  nada sobrou de testes anteriores")
    return len(procs) + len(pastas)


if __name__ == "__main__":
    limpar("--prever" in sys.argv)
