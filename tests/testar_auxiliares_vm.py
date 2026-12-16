# Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Confere, sem janela, as esperas dos testes da VM
"""R4-04 e R4-05 da 4ª auditoria: as esperas de testar_143.py (a barra que aparece e some) e de testar_comandos.py (o
segundo Alt+F4 que confirmava a saída sem querer), com relógio, processo e barra simulados. Lê só as duas funções dos
scripts (sem importá-los: o testar_comandos limpa sobras de testes ao ser importado).
Uso: python tests/testar_auxiliares_vm.py"""
import ast
import sys
import time
from pathlib import Path

AQUI = Path(__file__).resolve().parent
falhas = 0


def confere(ok, msg):
    global falhas
    print(f"  {'ok  ' if ok else 'FALHA:'} {msg}")
    falhas += 0 if ok else 1


def funcao(arquivo, nome):
    arvore = ast.parse((AQUI / arquivo).read_text(encoding="utf-8"))
    no = next(n for n in arvore.body if isinstance(n, ast.FunctionDef) and n.name == nome)
    ns = {"time": time}
    exec(compile(ast.Module(body=[no], type_ignores=[]), arquivo, "exec"), ns)
    return ns[nome]


class Relogio:
    def __init__(self):
        self.t = 0.0

    def agora(self):
        return self.t

    def dormir(self, s):
        self.t += s


# ---------- R4-04: a barra que aparece e some durante a espera ----------
print("== R4-04: prontidão da abertura (testar_143.py)")
aguardar_pronto = funcao("testar_143.py", "aguardar_pronto")


def abrir(visivel_em, some_em=None, morre_em=None, regra=None):
    r = Relogio()
    vivo = lambda: morre_em is None or r.t < morre_em  # noqa: E731
    visivel = lambda: r.t >= visivel_em and (some_em is None or r.t < some_em)  # noqa: E731
    if regra:
        return regra(vivo, visivel, r)
    return aguardar_pronto(vivo, visivel, prazo_s=30, dormir=r.dormir, agora=r.agora)


def regra_antiga(vivo, visivel, r):
    """o que o Anotador da rc.4 fazia: guardava a visibilidade, pausava 2 s e reconferia só o processo"""
    pronto = False
    for _ in range(300):
        if not vivo():
            break
        pronto = visivel()
        if pronto:
            break
        r.dormir(0.1)
    r.dormir(2)
    return pronto and vivo()


confere(abrir(1.0), "barra estável: a abertura vale")
confere(not abrir(1.0, some_em=2.0), "a barra apareceu e sumiu na espera final: a abertura não vale")
confere(abrir(1.0, some_em=2.0, regra=regra_antiga), "controle: a regra antiga aprovava esse caso (o defeito do R4-04)")
confere(not abrir(1.0, morre_em=2.0), "o processo morreu na espera: não vale")
confere(not abrir(99.0), "a barra nunca apareceu: não vale (dentro do prazo)")

# ---------- R4-05: o segundo Alt+F4 depois de a confirmação expirar ----------
print("== R4-05: espera entre os Alt+F4 (testar_comandos.py)")
esperar = funcao("testar_comandos.py", "esperar_confirmacao_expirar")


def fechar_duas_vezes(atraso, regra=None):
    """o primeiro pedido arma a confirmação depois de `atraso` s (a consulta à camada); ela vale 3 s. Devolve se o
    segundo pedido confirmaria a saída, e o que a espera viu"""
    r = Relogio()
    armado_em = None if atraso is None else atraso
    estado = lambda: {"fechar_aguardando_confirmacao": armado_em is not None and armado_em <= r.t < armado_em + 3}  # noqa: E731
    visto = regra(r) if regra else esperar(estado, dormir=r.dormir, agora=r.agora)
    confirmaria = armado_em is not None and r.t - armado_em < 3
    return confirmaria, visto


for atraso, nome in ((0.0, "resposta rápida"), (0.8, "consulta lenta (0,8 s)"), (1.5, "consulta esgotada (1,5 s)")):
    confirmaria, (armou, expirou) = fechar_duas_vezes(atraso)
    confere(armou and expirou and not confirmaria, f"{nome}: o segundo pedido não confirma a saída")
confirmaria, (armou, expirou) = fechar_duas_vezes(None)
confere(not armou and not expirou and not confirmaria, "a barra não respondeu: a espera acaba e acusa (não aprova)")
confirmaria, _ = fechar_duas_vezes(0.8, regra=lambda r: (r.dormir(3.5), (True, True))[1])
confere(confirmaria, "controle: o intervalo fixo de 3,5 s confirmava a saída com a consulta lenta (o defeito do R4-05)")

# ---------- R5-04: o encerramento dos testes separa recusa, falha e saída travada ----------
print("== R5-04: motivo do encerramento forçado (testar_comandos.py)")
motivo = funcao("testar_comandos.py", "motivo_do_fechar")
confere(motivo((200, {"valor": {"fechou": True}}), True) == "", "aceitou e saiu: nenhum encerramento forçado")
confere(motivo((200, {"valor": {"fechou": True}}), False).startswith("TRAVOU"), "aceitou e não saiu: TRAVOU")
confere(motivo((403, {"erro": "há desenho na tela"}), False).startswith("recusa"), "recusou (desenho): recusa, não travamento")
confere(motivo(("erro", "URLError"), False).startswith("o pedido de fechar falhou"), "o pedido falhou: falha, não travamento")
confere(motivo((200, {"valor": {"fechou": False}}), False).startswith("o programa respondeu sem fechar"), "pediu confirmação: sem fechar")

# ---------- R6-05: a saída travada conta como falha da bateria ----------
print("== R6-05: saída travada reprova a bateria (testar_comandos.py)")
falha_do = funcao("testar_comandos.py", "fechar_e_falha")
confere(falha_do("TRAVOU: aceitou fechar e não saiu em 10 s"), "aceitou fechar e não saiu: falha da bateria")
confere(not falha_do(""), "saiu sozinho: não é falha")
confere(not falha_do("recusa: o programa não aceitou fechar (403 ...)"), "recusa prevista: aviso, não falha")

# ---------- R6-06 e R6-07: o leitor de recursos ----------
print("== R6-06 e R6-07: versão exata e chave incompleta (recursos_exe.py)")
sys.path.insert(0, str(AQUI))
import recursos_exe  # noqa: E402
mesma = recursos_exe.mesma_versao
confere(mesma("1.4.3", "1.4.3") and mesma("1.4.3.0", "1.4.3"), "1.4.3 e 1.4.3.0 valem por 1.4.3")
confere(not mesma("1.4.30", "1.4.3") and not mesma("1.4.4", "1.4.3") and not mesma(None, "1.4.3"), "1.4.30, 1.4.4 e vazio não valem")
import threading  # noqa: E402
exe = AQUI.parent / "target" / "release" / "GizNaTela.exe"
if exe.exists():
    bloco = recursos_exe.recursos(exe.read_bytes())[recursos_exe.RT_VERSION][0]
    resultado = {}
    t = threading.Thread(target=lambda: resultado.update(r=recursos_exe.textos_da_versao(bloco[:12])), daemon=True)
    t.start(); t.join(2)
    confere(not t.is_alive(), "chave incompleta (12 bytes): o leitor termina em menos de 2 s")
    confere(len(recursos_exe.textos_da_versao(bloco)) >= 8, "o bloco inteiro continua dando os pares de texto")
else:
    print("  AVISO: sem target/release/GizNaTela.exe: R6-07 não conferido aqui")

print(f"\n{falhas} FALHA(S)" if falhas else "\ntudo ok")
sys.exit(1 if falhas else 0)
