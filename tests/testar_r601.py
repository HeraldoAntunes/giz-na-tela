# Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Prova com janela do R6-01 (6ª auditoria)
"""Escolha feita no intervalo entre aceitar o fechamento e a saída (cerca de 300 ms): pelos dois caminhos (o X da barra e
o fechar da janela, WM_CLOSE) e com os dois ajustes (o botão IA da barra e a caixa da cópia das capturas na ajuda),
tocando 0, 100 e 250 ms depois de o pedido de fechar voltar. Um ajudante da UI Automation acha os controles ANTES e espera um sinal,
para o toque cair dentro do intervalo. Depois da saída, o config.json é lido por dois processos novos. Aprovado: a
que o programa confirmou está no disco nas duas leituras, e o que ele mostrou como recusado foi registrado e não mudou
nada. Reprovado: confirmou e o disco ficou com a permissão antiga (o defeito do R6-01). Um toque que o programa não
chegou a atender (já saindo) não mostra nada e não muda nada; ele aparece como "não atendida" no resumo.
Uso (só na VM de testes):  python tests/testar_r601.py --exe CAMINHO\\GizNaTela.exe"""
import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import testar_comandos as tc  # noqa: E402  (limpa as sobras de testes antigos ao importar)

AJUDANTE = r'''
param($pasta, $caminho, $ajuste, $atraso)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class J { [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l); }
"@
$A = [System.Windows.Automation.AutomationElement]; $raiz = $A::RootElement; $T = [System.Windows.Automation.TreeScope]::Descendants
function Achar($tipo, $comeco) {
  $c = New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, $tipo)
  $raiz.FindAll($T, $c) | Where-Object { $_.Current.Name -like "$comeco*" } | Select-Object -First 1
}
$CT = [System.Windows.Automation.ControlType]
$alvo = if ($ajuste -eq 'ia') { Achar $CT::Button 'Agentes de IA ligados' } else { Achar $CT::CheckBox 'Guardar cópia das capturas' }
$x = if ($caminho -eq 'x') { Achar $CT::Button 'Fechar o anotador' } else { $null }
$barra = [J]::FindWindow([NullString]::Value, 'Giz na Tela')
# os avisos aparecem na camada (barra) e na ajuda (caixa da cópia): procurados só dentro dessas janelas, para ser rápido
$TC = [System.Windows.Automation.TreeScope]::Children
$janelas = @($raiz.FindAll($TC, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like 'Giz na Tela*' })
function Avisos {
  $vistos = @()
  foreach ($j in $janelas) {
    try {
      $j.FindAll($T, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object {
        $n = $_.Current.Name
        if ($n -like '*Agentes de IA desligados*' -or $n -like '*não foi aceita*' -or $n -like '*Não deu para mudar*' -or $n -like '*Não consegui desligar*') { $vistos += $n }
      }
    } catch {}
  }
  $vistos
}
"alvo $([bool]$alvo) x $([bool]$x) barra $($barra -ne [IntPtr]::Zero)" | Set-Content -Encoding utf8 "$pasta\pronto.txt"
if (-not $alvo -or ($caminho -eq 'x' -and -not $x)) { exit 1 }
$espera = [Diagnostics.Stopwatch]::StartNew()
while (-not (Test-Path "$pasta\vai.txt")) { if ($espera.Elapsed.TotalSeconds -gt 90) { exit 2 }; Start-Sleep -Milliseconds 5 }
$sw = [Diagnostics.Stopwatch]::StartNew()
if ($caminho -eq 'x') { $x.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
else { [void][J]::PostMessage($barra, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
$fechou = $sw.ElapsedMilliseconds
while ($sw.ElapsedMilliseconds -lt $fechou + $atraso) { Start-Sleep -Milliseconds 1 }   # atraso contado da volta do pedido
$toque = 'tocou'
try {
  if ($ajuste -eq 'ia') { $alvo.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
  else { $alvo.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle() }
} catch { $toque = 'não tocou: ' + $_.Exception.Message }
$tocou_em = $sw.ElapsedMilliseconds
# o que o programa mostrou depois do toque (até 3 s ou até as janelas sumirem): confirmação, recusa ou nada
$visto = @()
while ($sw.ElapsedMilliseconds -lt $tocou_em + 3000 -and -not $visto) { $visto = @(Avisos); Start-Sleep -Milliseconds 20 }
"fechar em $fechou ms; toque em $tocou_em ms: $toque" | Set-Content -Encoding utf8 "$pasta\toque.txt"
(($visto | Select-Object -Unique) -join ' | ') | Set-Content -Encoding utf8 "$pasta\aviso.txt"
'''


def ler_texto(arquivo, tentativas=50):
    """o ajudante pode ainda estar gravando o arquivo: tenta de novo por até ~2,5 s"""
    for _ in range(tentativas):
        try:
            return arquivo.read_text(encoding="utf-8-sig").strip() if arquivo.exists() else None
        except PermissionError:
            time.sleep(0.05)
    return None


def ler_em_processo_novo(arquivo):
    r = subprocess.run([sys.executable, "-I", "-c", "import json,sys; print(json.dumps(json.load(open(sys.argv[1], encoding='utf-8'))))",
                        str(arquivo)], capture_output=True, text=True, timeout=30)
    return json.loads(r.stdout) if r.returncode == 0 else {"erro": r.stderr.strip()[-200:]}


def caso(exe, caminho, ajuste, atraso):
    nome = f"{caminho}-{ajuste}-{atraso}ms"
    print(f"== R6-01: fechar pelo {'X da barra' if caminho == 'x' else 'fechar da janela'}, {ajuste} {atraso} ms depois")
    dados, capt = Path(tc.pasta_temporaria()), tc.pasta_temporaria()
    # IA: agentes em "ler" (o caso do auditor); cópia: "agir" só para abrir a ajuda pela API
    a = tc.Anotador(exe, dados, capt, nivel="ler" if ajuste == "ia" else "agir", config_extra={"guardar_copia": True})
    ok = a.proc.poll() is None
    ajudante = None
    try:
        if ajuste == "copia":
            a.valor("ajuda.abrir")
            time.sleep(3)
        aj = dados / "ajudante"
        aj.mkdir()
        (aj / "a.ps1").write_text(AJUDANTE, encoding="utf-8-sig")
        # sem herdar a saída do teste: um ajudante preso não segura quem lê a saída
        p = subprocess.Popen(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(aj / "a.ps1"),
                              str(aj), caminho, ajuste, str(atraso)],
                             stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        ajudante = p
        for _ in range(600):
            if (aj / "pronto.txt").exists() or p.poll() is not None:
                break
            time.sleep(0.05)
        time.sleep(0.3)
        pronto = ler_texto(aj / "pronto.txt") or "nada"
        (aj / "vai.txt").write_text("vai")
        p.wait(60)
        toque = ler_texto(aj / "toque.txt") or "sem toque"
        aviso = ler_texto(aj / "aviso.txt") or ""
        try:
            a.proc.wait(15)
            saiu = True
        except subprocess.TimeoutExpired:
            saiu = False
        print(f"    ajudante: {pronto}; {toque}; o programa saiu sozinho: {saiu}")
        print(f"    aviso mostrado: {aviso or 'nenhum (o toque não chegou a ser atendido)'}")
        log = (dados / "janelas.log").read_text(encoding="utf-8", errors="replace") if (dados / "janelas.log").exists() else ""
        recusou = "chegou durante a saída e foi recusada" in log
        leituras = [ler_em_processo_novo(dados / "config.json") for _ in range(2)]
        chave, mudou = ("agentes", lambda c: c.get("agentes") == "desligado") if ajuste == "ia" else \
                       ("guardar_copia", lambda c: c.get("guardar_copia") is False)
        no_disco = all(mudou(c) for c in leituras)
        tocou = toque.split(": ")[-1] == "tocou"
        print(f"    disco: {chave} = {[c.get(chave) for c in leituras]} (duas leituras); recusa registrada: {recusou}")
        confirmou = ajuste == "ia" and "Agentes de IA desligados" in aviso
        mostrou_recusa = "não foi aceita" in aviso
        tc.confere(ok and "alvo True" in pronto and (caminho == "x" or "barra True" in pronto),
                   f"{nome}: o programa abriu e o ajudante achou os controles e a barra")
        tc.confere(saiu, f"{nome}: o programa saiu sozinho")
        # o defeito do R6-01: o programa confirmou a escolha e o disco ficou com a permissão antiga
        tc.confere(not (confirmou and not no_disco), f"{nome}: o que o programa confirmou está no disco nas duas leituras")
        tc.confere(not mostrou_recusa or (recusou and not no_disco), f"{nome}: a recusa mostrada foi registrada e nada mudou")
        tc.confere(not no_disco or not mostrou_recusa, f"{nome}: o que foi para o disco não apareceu como recusado")
        return {"caso": nome, "toque": toque, "aviso": aviso, "recusou": recusou, "disco": [c.get(chave) for c in leituras],
                "desfecho": "gravada" if no_disco else ("recusada" if recusou or mostrou_recusa else
                            ("não atendida" if tocou else "sem toque"))}
    finally:
        if ajudante is not None and ajudante.poll() is None:
            (dados / "ajudante" / "vai.txt").write_text("vai")
            try:
                ajudante.wait(10)
            except subprocess.TimeoutExpired:
                ajudante.kill()
        if a.proc.poll() is None:
            a.proc.kill()
        tc.fechar_webview_do_perfil(a.perfil)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", required=True)
    exe = str(Path(ap.parse_args().exe).resolve())
    resumo = []
    for caminho in ("x", "janela"):
        for ajuste in ("ia", "copia"):
            for atraso in (0, 100, 250):
                try:
                    resumo.append(caso(exe, caminho, ajuste, atraso))
                except Exception as e:
                    tc.confere(False, f"{caminho}-{ajuste}-{atraso}ms parou: {e.__class__.__name__}: {e}")
    print(json.dumps(resumo, ensure_ascii=False, indent=1))
    tc.fechar_webview_dos_testes()
    print(f"\n{tc.ok_total} ok, {len(tc.falhas)} falha(s)")
    for f in tc.falhas:
        print("  FALHA:", f)
    sys.exit(1 if tc.falhas else 0)


if __name__ == "__main__":
    main()
