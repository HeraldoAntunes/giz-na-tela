# Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Prova com janela da 1.4.3 (auditoria da 1.4.2)
"""Abre o programa (pastas e perfil temporários) e confere, pela API e pela UI Automation do Windows:
04 envio ao Giz Livre com e sem a cópia guardada, e com o envio falhando (Giz Livre de mentira nesta máquina);
01 ajustes recuperados voltam com os agentes desligados; 05 o aviso IA na barra e o toque que desliga;
14 o nome lido pelo leitor de tela acompanha o modo; 08 resolução nova na mesma tela (muda e devolve a resolução,
por isso só numa VM de testes); 09 tempo de redesenho com 100 a 3000 traços.
Uso (só na VM de testes):  python tests/testar_143.py --exe CAMINHO\\GizNaTela.exe [--sem-resolucao]"""
import argparse
import ctypes
import http.server
import json
import subprocess
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import testar_comandos as tc  # noqa: E402  (limpa as sobras de testes antigos ao importar)

confere = tc.confere


def barra_visivel(pid):
    """a barra ("Giz na Tela") desta instância está visível: prova de que o programa abriu de verdade (R3-06)"""
    u = ctypes.windll.user32
    achou = []
    CADA = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)

    def cada(h, _):
        dono = ctypes.c_ulong()
        u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(dono))
        if dono.value == pid and u.IsWindowVisible(ctypes.c_void_p(h)):
            buf = ctypes.create_unicode_buffer(64)
            u.GetWindowTextW(ctypes.c_void_p(h), buf, 64)
            if buf.value == "Giz na Tela":
                achou.append(h)
        return True
    u.EnumWindows(CADA(cada), 0)
    return bool(achou)


def aguardar_pronto(vivo, visivel, prazo_s=90.0, pausa_s=2.0, dormir=time.sleep, agora=time.monotonic):
    """R4-04 da 4ª auditoria: espera a barra desta instância aparecer, deixa as páginas terminarem de carregar e confere
    DE NOVO, na hora; se ela sumiu, espera voltar dentro do prazo, e se não voltar a abertura não vale"""
    fim = agora() + prazo_s
    while agora() < fim:
        if not vivo():
            return False
        if visivel():
            dormir(pausa_s)
            if vivo() and visivel():
                return True
        else:
            dormir(0.1)
    return False


def pronto_agora(a):
    """o processo desta instância vivo e a barra dela visível, consultados agora (não o valor guardado)"""
    return a.proc.poll() is None and barra_visivel(a.proc.pid)


class Anotador(tc.Anotador):
    """o mesmo do testar_comandos, mas espera até 90 s pela API: na VM, com o WebView2 frio, a abertura passou de 20 s
    (tanto com a 1.4.2 quanto com a 1.4.3-rc.1)"""
    def __init__(self, exe, dados, capturas, **k):
        super().__init__(exe, dados, capturas, **k)
        porta = Path(dados) / "agente" / "porta"
        api = lambda: porta.exists() or k.get("nivel") == "desligado" or k.get("config_extra", {}) is None  # noqa: E731
        self.pronto = aguardar_pronto(lambda: self.proc.poll() is None,
                                      lambda: barra_visivel(self.proc.pid) and api())
        tok = Path(dados) / "agente" / "token"
        self.token = tok.read_text().strip() if tok.exists() else ""


tc.Anotador = Anotador


class GizDeMentira(http.server.BaseHTTPRequestHandler):
    """Giz Livre antigo de mentira: dá o código em /api/info e aceita a imagem e o quadro"""
    recebidos = []

    def responder(self, corpo, s=200):
        dados = json.dumps(corpo).encode()
        self.send_response(s); self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(dados))); self.end_headers(); self.wfile.write(dados)

    def ler(self):
        return self.rfile.read(int(self.headers.get("Content-Length") or 0))

    def do_GET(self):
        self.responder({"versao": "1.15.0", "token": "codigo-de-teste"})

    def do_POST(self):
        self.ler(); GizDeMentira.recebidos.append(self.path); self.responder({"url": "/assets/teste.png"})

    def do_PUT(self):
        self.ler(); GizDeMentira.recebidos.append(self.path); self.responder({"ok": True})

    def log_message(self, *_):
        pass


def capturas_em(pasta):
    return sorted(Path(pasta).glob("*.png")) if Path(pasta).exists() else []


def t_envio(exe):
    print("== 04: envio ao Giz Livre e a cópia em Documentos")
    porta = tc.porta_livre()
    srv = http.server.HTTPServer(("127.0.0.1", porta), GizDeMentira)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    try:
        for copia in (False, True):
            dados, capt = tc.pasta_temporaria(), tc.pasta_temporaria()
            a = tc.Anotador(exe, dados, capt, porta_giz=porta, config_extra={"guardar_copia": copia})
            try:
                a.valor("texto.escrever", texto="envio", x=200, y=200)
                r = a.valor("captura.mandar_ao_giz")
                if copia:
                    confere(r["giz"] and r.get("arquivo") and Path(r["arquivo"]).exists() and "cópia" in r["mensagem"],
                            "com a opção ligada: vai ao Giz e a cópia fica na pasta de capturas")
                else:
                    confere(r["giz"] and not r.get("arquivo") and not capturas_em(capt),
                            "de fábrica: vai ao Giz e nada fica na pasta de capturas")
            finally:
                a.fechar()
    finally:
        srv.shutdown(); srv.server_close()
    # o Giz Livre não responde: a imagem fica guardada para não se perder
    dados, capt = tc.pasta_temporaria(), tc.pasta_temporaria()
    a = tc.Anotador(exe, dados, capt, porta_giz=tc.porta_livre())
    try:
        a.valor("texto.escrever", texto="falhou", x=200, y=200)
        r = a.valor("captura.mandar_ao_giz")
        confere(not r["giz"] and r.get("arquivo") and Path(r["arquivo"]).exists() and "não perder" in r["mensagem"],
                f"envio que falha: a imagem fica guardada e o aviso diz onde ({r['mensagem'][:80]})")
    finally:
        a.fechar()


def t_recuperar(exe):
    print("== 01: ajustes recuperados voltam com os agentes desligados")
    dados, capt = Path(tc.pasta_temporaria()), tc.pasta_temporaria()
    dados.mkdir(parents=True, exist_ok=True)
    (dados / "config.json.bak").write_text(json.dumps({"agentes": "agir", "recolhida": False}), encoding="utf-8")
    (dados / "config.json").write_bytes(b"{cortado")
    a = tc.Anotador(exe, dados, capt, config_extra=None)
    try:
        # R3-06: só vale se o programa abriu de verdade (processo vivo e barra visível desta instância)
        confere(a.pronto, "o programa abriu (processo vivo e barra visível) com o config.json estragado")
        # R4-04: na hora de aprovar, a barra desta instância ainda está visível (consultada de novo, não o valor guardado)
        confere(a.pronto and pronto_agora(a) and not (dados / "agente" / "token").exists() and a.token == "",
                "com o config.json estragado e o .bak em 'agir', o programa abre sem senha de agente")
    finally:
        a.proc.terminate(); a.proc.wait(10); tc.fechar_webview_do_perfil(a.perfil)   # sem agentes, a API não fecha


def uia(script):
    """roda um trecho de PowerShell com a UI Automation e devolve a saída"""
    cab = ("Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes;"
           "$raiz = [System.Windows.Automation.AutomationElement]::RootElement;"
           "$bt = New-Object System.Windows.Automation.PropertyCondition("
           "[System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button);"
           "$todos = $raiz.FindAll([System.Windows.Automation.TreeScope]::Descendants, $bt);")
    r = subprocess.run(["powershell", "-NoProfile", "-Command", cab + script], capture_output=True, text=True,
                       encoding="utf-8", errors="replace", timeout=120)
    return r.stdout.strip()


def nomes_dos_botoes():
    return uia("$todos | ForEach-Object { $_.Current.Name }").splitlines()


def t_acessivel_e_ia(exe):
    print("== 14 e 05: nome lido pelo leitor de tela e o aviso IA")
    dados, capt = tc.pasta_temporaria(), tc.pasta_temporaria()
    a = tc.Anotador(exe, dados, capt, nivel="agir")
    try:
        nomes = nomes_dos_botoes()
        print(f"  (UI Automation: {len(nomes)} botões; com 'Escrev' ou 'Agentes': {[n for n in nomes if 'Escrev' in n or 'Agentes' in n][:4]})")
        confere(any(n.startswith("Escrevendo") for n in nomes), "escrevendo: o botão de modo se chama Escrevendo")
        ia = [n for n in nomes if n.startswith("Agentes de IA ligados")]
        confere(len(ia) == 1, f"agentes ligados: a barra mostra o aviso IA ({ia[:1]})")
        a.valor("tela.fixar", ligado=True)
        time.sleep(0.5)
        nomes = nomes_dos_botoes()
        confere(any(n.startswith("Mouse livre") for n in nomes) and not any(n.startswith("Escrevendo") for n in nomes),
                "mouse livre: o leitor de tela lê Mouse livre, não Escrevendo")
        a.valor("tela.fixar", ligado=False)
        # um toque no IA (Invoke da UI Automation) desliga os agentes
        uia("$ia = $todos | Where-Object { $_.Current.Name -like 'Agentes de IA ligados*' } | Select-Object -First 1;"
            "if ($ia) { $ia.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }")
        time.sleep(1.5)
        confere(not (Path(dados) / "agente" / "token").exists(), "o toque no IA desligou os agentes (a senha saiu)")
        confere(not any(n.startswith("Agentes de IA ligados") for n in nomes_dos_botoes()), "e o aviso IA sumiu da barra")
    finally:
        a.token = ""   # desligado: o fechar pela API não vale mais; fecha pelo processo
        a.proc.terminate(); a.proc.wait(10); tc.fechar_webview_do_perfil(a.perfil)


class DEVMODE(ctypes.Structure):
    _fields_ = [("nome", ctypes.c_wchar * 32), ("ver", ctypes.c_ushort), ("ver2", ctypes.c_ushort),
                ("tam", ctypes.c_ushort), ("extra", ctypes.c_ushort), ("campos", ctypes.c_ulong),
                ("pos", ctypes.c_long * 2), ("orient", ctypes.c_ulong), ("fixo", ctypes.c_ulong),
                ("cor", ctypes.c_short), ("duplex", ctypes.c_short), ("yres", ctypes.c_short),
                ("ttopt", ctypes.c_short), ("collate", ctypes.c_short), ("form", ctypes.c_wchar * 32),
                ("logpix", ctypes.c_ushort), ("bits", ctypes.c_ulong), ("largura", ctypes.c_ulong),
                ("altura", ctypes.c_ulong), ("flags", ctypes.c_ulong), ("freq", ctypes.c_ulong),
                ("resto", ctypes.c_ulong * 8)]


def resolucao():
    d = DEVMODE(); d.tam = ctypes.sizeof(DEVMODE)
    ctypes.windll.user32.EnumDisplaySettingsW(None, -1, ctypes.byref(d))
    return d


def mudar_resolucao(largura, altura):
    d = resolucao(); d.largura, d.altura, d.campos = largura, altura, 0x80000 | 0x100000
    return ctypes.windll.user32.ChangeDisplaySettingsW(ctypes.byref(d), 0)


def t_resolucao(exe):
    print("== 08: resolução nova na mesma tela")
    antes = resolucao()
    l0, h0 = antes.largura, antes.altura
    nova = (1280, 720) if l0 != 1280 else (1024, 768)
    dados, capt = tc.pasta_temporaria(), tc.pasta_temporaria()
    a = tc.Anotador(exe, dados, capt)
    try:
        confere(a.estado()["tela"]["largura"] == l0, f"antes: a camada cobre {l0} px")
        r = mudar_resolucao(*nova)
        confere(r == 0, f"a VM aceitou {nova[0]}x{nova[1]} (código {r})")
        time.sleep(8)   # a sondagem da barra é de 3 em 3 s
        e = a.estado()["tela"]
        confere(e["largura"] == nova[0] and e["altura"] == nova[1],
                f"depois: a camada cobre a tela nova ({e['largura']}x{e['altura']})")
    finally:
        mudar_resolucao(l0, h0)
        time.sleep(3)
        a.fechar()


def t_redesenho(exe):
    print("== 09: tempo de desfazer e refazer (redesenho) com muitos traços")
    dados, capt = tc.pasta_temporaria(), tc.pasta_temporaria()
    a = tc.Anotador(exe, dados, capt)
    try:
        total = 0
        for alvo in (100, 500, 1500, 3000):
            while total < alvo:
                itens = [{"tipo": "traco", "pontos": [[100 + (total + i) % 900 + k * 3, 100 + (k * 7) % 500]
                                                      for k in range(24)]} for i in range(100)]
                a.valor("desenho.adicionar", itens=itens)
                total += 100
            tempos = []
            for _ in range(5):
                t0 = time.perf_counter(); a.valor("desenho.desfazer"); a.valor("desenho.refazer")
                tempos.append((time.perf_counter() - t0) * 1000 / 2)
            tempos.sort()
            print(f"  {alvo:5d} traços: desfazer/refazer, mediana {tempos[2]:.1f} ms por comando (com a API)")
        confere(tempos[2] < 1000, f"com 3000 traços, cada redesenho fica abaixo de 1 s ({tempos[2]:.0f} ms)")
    finally:
        a.fechar()


def t_reabrir(exe):
    print("== diagnóstico: abrir, fechar e abrir de novo com a mesma pasta de dados")
    dados, capt = tc.pasta_temporaria(), tc.pasta_temporaria()
    for vez in (1, 2, 3):
        a = tc.Anotador(exe, dados, capt)
        vivo = a.proc.poll() is None
        try:
            s = a.estado() and "ok"
        except Exception as e:
            s = f"{e.__class__.__name__}"
        print(f"  vez {vez}: processo vivo={vivo} saída={a.proc.poll()} API={s}")
        t0 = time.time(); a.fechar(); print(f"    fechou em {time.time() - t0:.1f} s, código {a.proc.poll()}")
        log = Path(dados) / "janelas.log"
        if log.exists():
            print("    janelas.log: " + log.read_text(encoding="utf-8", errors="replace").strip().replace("\n", " | ")[-400:])
        erros = Path(dados) / "erros.txt"
        if erros.exists():
            print("    erros.txt: " + erros.read_text(encoding="utf-8", errors="replace")[-400:])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    ap.add_argument("--sem-resolucao", action="store_true")
    o = ap.parse_args()
    exe = str(Path(o.exe).resolve())
    for t in (t_envio, t_recuperar, t_acessivel_e_ia, t_redesenho):
        try:
            t(exe)
        except Exception as e:
            confere(False, f"{t.__name__} parou: {e.__class__.__name__}: {e}")
    if not o.sem_resolucao:
        try:
            t_resolucao(exe)
        except Exception as e:
            confere(False, f"t_resolucao parou: {e}")
    tc.fechar_webview_dos_testes()
    print(f"\n{tc.ok_total} ok, {len(tc.falhas)} falha(s)")
    for f in tc.falhas:
        print("  FALHA:", f)
    sys.exit(1 if tc.falhas else 0)


if __name__ == "__main__":
    main()
