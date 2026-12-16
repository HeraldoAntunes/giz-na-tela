# Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Teste de "PC limpo" (Windows novo do GitHub)
# Instala o instalador em silêncio, abre o programa e o deixa vivo por 60 s, mede as conexões de rede dele e do
# WebView2, tira um retrato da tela e desinstala. Com -SemRede, o firewall bloqueia a saída de rede só do programa e
# do WebView2 antes de abrir, e o "Procurar versão nova" tem de dar uma mensagem clara. Feito para a máquina
# descartável do GitHub Actions (mexe no firewall dela); no PC do professor, só sem -SemRede.
# Uso: powershell -ExecutionPolicy Bypass -File tests\pc_limpo.ps1 -Instalador <exe> -Saida <pasta> [-SemRede]
param([Parameter(Mandatory)][string]$Instalador, [Parameter(Mandatory)][string]$Saida, [switch]$SemRede)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $Saida | Out-Null
$falhas = @()
function Confere($ok, $msg) { if ($ok) { "  ok   $msg" } else { "  FALHA: $msg"; $script:falhas += $msg } }
$pasta = "$env:LOCALAPPDATA\Programs\Giz na Tela"
$exe = "$pasta\GizNaTela.exe"
# chave do instalador próprio (o GizNaTela.exe se instala, src/instalador.rs) ou a do NSIS do Tauri
$raiz = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
# a desinstalação deixa no Temp a cópia que desinstala: com um Temp só do teste, ela sai no fim (também com erro);
# em $Saida só ficam as provas (conexoes.txt e tela.png)
$tmp = Join-Path $env:TEMP "giz-pc-limpo-$PID"
New-Item -ItemType Directory -Force $tmp | Out-Null
$tempAntes, $tmpAntes = $env:TEMP, $env:TMP
$env:TEMP = $env:TMP = $tmp
$p = $null
# as regras de firewall do -SemRede levam o PID desta rodada no nome: a limpeza tira só as dela, também com erro
$regras = "Giz na Tela sem rede $PID", "WebView2 sem rede $PID"
function Limpar {
  if ($p -and -not $p.HasExited) { Stop-Process -Id $p.Id -Force }
  if ($SemRede) { Get-NetFirewallRule -DisplayName $regras -ErrorAction SilentlyContinue | Remove-NetFirewallRule }
  $limite = (Get-Date).AddSeconds(15)
  while ((Get-CimInstance Win32_Process -Filter "Name LIKE 'GizNaTela-desinstalar-%'" | Where-Object { $_.ExecutablePath -like "$tmp\*" }) -and (Get-Date) -lt $limite) { Start-Sleep -Milliseconds 500 }
  $env:TEMP, $env:TMP = $tempAntes, $tmpAntes
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
  if (Test-Path $tmp) { "  AVISO: ficou no Temp (arquivo preso), apagar à mão: $tmp" }
}
trap { Limpar; break }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
"== Windows $([Environment]::OSVersion.Version), tela $($b.Width)x$($b.Height), administrador: $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators'))"
$wv = @('HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}',
        'HKCU:\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') |
  Where-Object { Test-Path $_ } | ForEach-Object { (Get-ItemProperty $_).pv } | Select-Object -First 1
"== WebView2 antes de instalar: $(if ($wv) { $wv } else { 'não tem' })"

"== instalar em silêncio"
$t = Measure-Command { Start-Process $Instalador -ArgumentList '/S' -Wait }
$chave = @("$raiz\GizNaTela", "$raiz\Giz na Tela") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $chave) { $chave = "$raiz\GizNaTela" }
Confere (Test-Path $exe) "instalou em $pasta ($([int]$t.TotalSeconds) s)"
Confere ((Get-ItemProperty $chave -ErrorAction SilentlyContinue).DisplayVersion) "aparece em Aplicativos instalados"
Confere (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Giz na Tela.lnk") "atalho no menu Iniciar"

if ($SemRede) {
  "== sem rede: firewall bloqueia a saída do programa e do WebView2"
  New-NetFirewallRule -DisplayName $regras[0] -Direction Outbound -Action Block -Program $exe | Out-Null
  Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application" -Recurse -Filter msedgewebview2.exe -ErrorAction SilentlyContinue |
    ForEach-Object { New-NetFirewallRule -DisplayName $regras[1] -Direction Outbound -Action Block -Program $_.FullName | Out-Null }
  $r = & $exe --procurar-versao 2>&1 | Out-String
  Confere ($r -match 'internet|GitHub') "Procurar versão nova sem rede dá mensagem clara ($($r.Trim()))"
}

"== abrir e ficar vivo 60 s"
$p = Start-Process $exe -PassThru
# interface pronta, não só a janela: o botão "Ajuda e ajustes" da barra aparece pela UI Automation (uma janela branca,
# com a página sem carregar, não tem botão nenhum)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [Windows.Automation.AutomationElement]; $T = [Windows.Automation.TreeScope]
$pronta = $false
for ($i = 0; $i -lt 120 -and -not $pronta -and -not $p.HasExited; $i++) {
  Start-Sleep -Milliseconds 250
  # a barra pertence à camada: na UI Automation ela aparece dentro da janela da camada, não como janela de cima
  foreach ($j in $A::RootElement.FindAll($T::Children, [Windows.Automation.PropertyCondition]::new($A::ProcessIdProperty, $p.Id))) {
    if ($j.FindAll($T::Descendants, [Windows.Automation.PropertyCondition]::new($A::ControlTypeProperty,
        [Windows.Automation.ControlType]::Button)) | Where-Object { $_.Current.Name -like 'Ajuda e ajustes*' }) { $pronta = $true }
  }
}
Confere $pronta "interface pronta: a barra mostra o botão Ajuda e ajustes (não é janela branca)"
function Arvore($id) {
  $todos = @($id); $fila = @($id)
  while ($fila.Count) {
    $f = @(Get-CimInstance Win32_Process -Filter "ParentProcessId=$($fila[0])" | ForEach-Object { $_.ProcessId })
    $todos += $f; $fila = @($fila | Select-Object -Skip 1) + $f
  }
  $todos
}
$conexoes = @{}
for ($s = 0; $s -lt 60; $s += 5) {
  Start-Sleep 5
  if ($p.HasExited) { break }
  Get-NetTCPConnection -OwningProcess (Arvore $p.Id) -ErrorAction SilentlyContinue |
    Where-Object { $_.RemoteAddress -notin '0.0.0.0', '::', '127.0.0.1', '::1' } |
    ForEach-Object { $conexoes["$($_.RemoteAddress):$($_.RemotePort)"] = (Get-Process -Id $_.OwningProcess).Name }
}
Confere (-not $p.HasExited) "programa vivo depois de 60 s"
if (-not $p.HasExited) {
  $mb = [int]((Get-Process -Id (Arvore $p.Id) -ErrorAction SilentlyContinue | Measure-Object WorkingSet64 -Sum).Sum / 1MB)
  "  memória do programa e do WebView2: $mb MB"
}
Confere (-not (Test-Path "$env:APPDATA\Giz na Tela\erros.txt")) "sem parada inesperada (erros.txt)"
Add-Type -Namespace Giz -Name W -MemberDefinition '[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);'
Confere ([Giz.W]::FindWindow([NullString]::Value, 'Giz na Tela') -ne [IntPtr]::Zero) "barra aberta"
"== conexões de rede em 60 s: $($conexoes.Count)"
$conexoes.GetEnumerator() | ForEach-Object { "  $($_.Value) -> $($_.Key)" }
if ($SemRede) { Confere ($conexoes.Count -eq 0) "nenhuma conexão sai com o firewall bloqueando" }
$conexoes.GetEnumerator() | ForEach-Object { "$($_.Value) $($_.Key)" } | Set-Content "$Saida\conexoes.txt"

"== retrato da tela"
$bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
[Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
$bmp.Save("$Saida\tela.png", [Drawing.Imaging.ImageFormat]::Png)
"  $Saida\tela.png"

"== desinstalar"
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
Start-Sleep 2
if ($chave -like '*\GizNaTela') { Start-Process $exe -ArgumentList '--desinstalar', '/S' -Wait }
else { Start-Process (Get-ItemProperty $chave).UninstallString.Trim('"') -ArgumentList '/S' -Wait }
Start-Sleep 5
Confere (-not (Test-Path $exe)) "desinstalou o programa"
Confere (-not (Test-Path $chave)) "saiu de Aplicativos instalados"
Limpar

""
if ($falhas.Count) { "$($falhas.Count) falha(s)"; exit 1 } else { "tudo ok" }
