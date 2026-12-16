# Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Teste do instalador próprio (src/instalador.rs)
# O GizNaTela.exe, com o nome Instalar-GizNaTela-<versão>.exe, se instala em silêncio: confere a pasta, a chave de
# Aplicativos instalados, os atalhos (com o AppUserModelID), a migração do Inno, a reinstalação por cima e a
# desinstalação (os ajustes ficam). Com -Inno <instalador antigo>, instala antes a versão do Inno para testar a
# migração. Com -Abrir, testa também a atualização pelo Sobre (/S /reabrir=1 com o programa aberto): ABRE O PROGRAMA
# NA TELA. Mexe na instalação da conta: no PC do professor, reinstalar depois a versão publicada.
# Uso: powershell -ExecutionPolicy Bypass -File tests\instalador_proprio.ps1 -Programa target\release\GizNaTela.exe [-Inno <exe>] [-Abrir]
param([Parameter(Mandatory)][string]$Programa, [string]$Inno, [switch]$Abrir)
$ErrorActionPreference = 'Stop'
$falhas = @()
function Confere($ok, $msg) { if ($ok) { "  ok   $msg" } else { "  FALHA: $msg"; $script:falhas += $msg } }
$pasta = "$env:LOCALAPPDATA\Programs\Giz na Tela"
$exe = "$pasta\GizNaTela.exe"
$raiz = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$chave = "$raiz\GizNaTela"
$chaveInno = "$raiz\{4BB282B2-1BF2-444F-BCB1-0F6E51B46035}_is1"
$menu = [Environment]::GetFolderPath('Programs')
$mesa = [Environment]::GetFolderPath('Desktop')
$dados = "$env:APPDATA\Giz na Tela"
function Id($lnk) {   # AppUserModelID gravado no atalho
  $d = Split-Path $lnk; $f = Split-Path $lnk -Leaf
  (New-Object -ComObject Shell.Application).Namespace($d).ParseName($f).ExtendedProperty('System.AppUserModel.ID')
}
function DoPrograma { @(Get-CimInstance Win32_Process -Filter "Name='GizNaTela.exe'" | Where-Object { $_.ExecutablePath -eq $exe }) }

$versao = (Select-String -Path (Join-Path $PSScriptRoot '..\Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$tmp = Join-Path $env:TEMP "giz-instalador-teste-$PID"
New-Item -ItemType Directory -Force $tmp, "$tmp\temp" | Out-Null
# o programa grava no Temp a cópia que desinstala e, ao atualizar, a cópia do instalador: com o Temp do teste dentro
# de $tmp, sai tudo junto no fim, também quando o teste para com erro
$tempAntes, $tmpAntes = $env:TEMP, $env:TMP
$env:TEMP = $env:TMP = "$tmp\temp"
$outro = $null
function Limpar {
  # a cópia que desinstala ainda pode estar terminando: espera ela sair antes de apagar
  $limite = (Get-Date).AddSeconds(15)
  while ((Get-CimInstance Win32_Process -Filter "Name LIKE 'GizNaTela-desinstalar-%'" | Where-Object { $_.ExecutablePath -like "$tmp\*" -or ($outro -and $_.ExecutablePath -like "$($outro.Root)giz-teste-temp-$PID\*") }) -and (Get-Date) -lt $limite) { Start-Sleep -Milliseconds 500 }
  $env:TEMP, $env:TMP = $tempAntes, $tmpAntes
  if ($outro) { Remove-Item (Join-Path $outro.Root "giz-teste-temp-$PID") -Recurse -Force -ErrorAction SilentlyContinue }
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
  if (Test-Path $tmp) { "  AVISO: ficou no Temp (arquivo preso), apagar à mão: $tmp" }
}
trap { Limpar; break }
$instalador = "$tmp\Instalar-GizNaTela-$versao.exe"
Copy-Item $Programa $instalador
$hash = (Get-FileHash $Programa).Hash

if ($Inno) {
  "== versão antiga pelo Inno Setup"
  Start-Process $Inno -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER' -Wait
  Confere (Test-Path $chaveInno) "Inno instalado ($((Get-ItemProperty $chaveInno).DisplayVersion))"
}
$tinhaInno = Test-Path $chaveInno
$primeira = -not (Test-Path $exe)
$tinhaMesa = Test-Path "$mesa\Giz na Tela.lnk"
$tinhaDados = Test-Path $dados
# imagens salvas: o mesmo hash de cada arquivo antes e depois de tudo; ajustes: os mesmos arquivos (o programa
# aberto no teste pode gravar a posição da barra, então o conteúdo pode mudar)
function Retrato {
  # erros.txt e janelas.log são registros: a 1.3.x que cai ao abrir grava o primeiro, e a 1.4.0 anota no segundo o
  # WebView2 órfão que fecha depois dessa queda
  if (Test-Path $dados) { Get-ChildItem $dados -Recurse -File | Where-Object Name -notin 'erros.txt', 'janelas.log' |
    ForEach-Object { $_.FullName } }
  $doc = "$([Environment]::GetFolderPath('MyDocuments'))\Giz na Tela"
  if (Test-Path $doc) { Get-ChildItem $doc -Recurse -File | Where-Object Name -notlike '*.log' |
    ForEach-Object { "$($_.FullName) $((Get-FileHash $_.FullName).Hash)" } } }
$retrato = (Retrato) -join "`n"

if ($Abrir) {
  "== atualização pelo Sobre da versão instalada: o instalador com os argumentos dela, com ela aberta (abre na tela)"
  # a 1.3.x às vezes cai ao abrir (0x80070578, sem nova tentativa; a 1.4.0 tenta de novo): sem ela aberta de verdade,
  # o "fechou a aberta" abaixo passaria por engano, então tenta abrir até 3 vezes e confere
  for ($i = 1; $i -le 3; $i++) {
    $antigo = Start-Process $exe -PassThru
    Start-Sleep 6
    if (-not $antigo.HasExited) { break }
    "  (a versão instalada caiu ao abrir, tentativa $i)"
  }
  Confere (-not $antigo.HasExited) "a versão instalada está aberta antes de atualizar (pid $($antigo.Id))"
  # sem -Wait: ele esperaria também o programa reaberto, que fica aberto
  # exatamente o que o Sobre da 1.3.2 (Inno) manda ao instalador baixado
  $p = Start-Process $instalador -ArgumentList '/SILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/reabrir=1', "/LOG=$tmp\atualizacao.log" -PassThru
  $p.WaitForExit()
  Start-Sleep 4
  $novo = @(DoPrograma)
  Confere ($p.ExitCode -eq 0 -and $antigo.HasExited) "o aberto foi fechado e a instalação terminou"
  Confere ($novo.Count -ge 1) "o programa reabriu sozinho (pid $($novo.ProcessId -join ','))"
  $novo | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
  Start-Sleep 2
  Confere (-not (Test-Path "$pasta\GizNaTela.old")) "sem sobra GizNaTela.old"
  Confere ((Get-Item $exe).VersionInfo.ProductVersion -eq $versao) "a cópia instalada é a $versao (o Sobre mostra esta)"
}


"== instalar em silêncio (/S)"
$t = Measure-Command { $p = Start-Process $instalador -ArgumentList '/S' -Wait -PassThru }
Confere ($p.ExitCode -eq 0) "terminou com código 0 ($($p.ExitCode), $([int]$t.TotalSeconds) s)"
Confere ((Test-Path $exe) -and (Get-FileHash $exe).Hash -eq $hash) "programa copiado igual para $pasta"
Confere (Test-Path "$pasta\LICENSE") "LICENSE ao lado"
$r = Get-ItemProperty $chave -ErrorAction SilentlyContinue
Confere ($r.DisplayVersion -eq $versao -and $r.UninstallString -eq "`"$exe`" --desinstalar") "Aplicativos instalados: $($r.DisplayName) $($r.DisplayVersion)"
if ($tinhaInno) { Confere (-not (Test-Path $chaveInno)) "a instalação do Inno foi tirada" }
Confere (-not (Test-Path "$raiz\Giz na Tela")) "sem a chave do NSIS"
foreach ($n in 'Giz na Tela', 'Desinstalar o Giz na Tela', 'Giz na Tela - imagens salvas') {
  Confere (Test-Path "$menu\$n.lnk") "atalho no menu Iniciar: $n"
}
Confere ((Id "$menu\Giz na Tela.lnk") -eq 'GizNaTela') "atalho do menu com o AppUserModelID GizNaTela"
if ($primeira -or $tinhaMesa) {
  Confere ((Test-Path "$mesa\Giz na Tela.lnk") -and (Id "$mesa\Giz na Tela.lnk") -eq 'GizNaTela') "atalho na Área de Trabalho"
} else { Confere (-not (Test-Path "$mesa\Giz na Tela.lnk")) "sem atalho na Área de Trabalho (não havia)" }

"== instalar de novo por cima"
$p = Start-Process $instalador -ArgumentList '/VERYSILENT' -Wait -PassThru
Confere ($p.ExitCode -eq 0 -and (Get-FileHash $exe).Hash -eq $hash) "reinstalou por cima (código $($p.ExitCode))"

# a pasta temporária noutro volume (achado da auditoria no Tarja): a cópia que desinstala vai para lá
$outro = Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Root -ne "$($env:SystemDrive)\" -and $_.Free -gt 100MB } | Select-Object -First 1
if ($outro) { $env:TEMP = $env:TMP = Join-Path $outro.Root "giz-teste-temp-$PID"; New-Item -ItemType Directory -Force $env:TEMP | Out-Null }
"== pasta temporária da desinstalação: $env:TEMP"

"== desinstalar com o programa em uso (arquivo travado): desiste sem tirar nada"
$trava = [IO.File]::Open($exe, 'Open', 'Read', 'Read')   # sem compartilhar a exclusão: ninguém apaga o exe
Start-Process $exe -ArgumentList '--desinstalar', '/S' -Wait
Start-Sleep 14   # a cópia tenta por 10 s
Confere ((Test-Path $chave) -and (Test-Path $exe) -and (Test-Path "$menu\Giz na Tela.lnk") -and (Test-Path "$menu\Desinstalar o Giz na Tela.lnk")) "com o exe em uso, a chave, o programa e os atalhos ficam como estavam"
$trava.Close()

"== desinstalar em silêncio (QuietUninstallString)"
$q = (Get-ItemProperty $chave).QuietUninstallString
Start-Process $exe -ArgumentList '--desinstalar', '/S' -Wait
$limite = (Get-Date).AddSeconds(20)
while (((Test-Path $chave) -or (Test-Path $pasta)) -and (Get-Date) -lt $limite) { Start-Sleep -Milliseconds 500 }
Confere ($q -eq "`"$exe`" --desinstalar /S") "QuietUninstallString certa"
Confere (-not (Test-Path $chave)) "saiu de Aplicativos instalados"
Confere (-not (Test-Path $pasta)) "pasta do programa apagada"
foreach ($n in 'Giz na Tela', 'Desinstalar o Giz na Tela', 'Giz na Tela - imagens salvas') {
  Confere (-not (Test-Path "$menu\$n.lnk")) "atalho apagado: $n"
}
Confere (-not (Test-Path "$mesa\Giz na Tela.lnk")) "atalho da Área de Trabalho apagado"
if ($tinhaDados) { Confere (Test-Path $dados) "os ajustes ficaram ($dados)" }
Confere (((Retrato) -join "`n") -eq $retrato) "ajustes e imagens salvas iguais, arquivo por arquivo"

Limpar
if ($falhas.Count) { "`n$($falhas.Count) FALHA(S)"; exit 1 } else { "`ntudo ok" }
