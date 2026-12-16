# Mudanças do Giz na Tela

Numeração: só correções muda o terceiro número (1.0.0 → 1.0.1); recurso novo muda o segundo (1.0.x → 1.1.0).

## [1.4.3] - 2026-12-16

Correções das auditorias externas da 1.4.2 e da 1.4.3 (15 e 16/12/2026), e tela de abertura nova.

- **Tela de abertura nova:** no clique aparece um cartão com o nome, a versão e uma barra correndo, enquanto a barra do
  Giz na Tela se prepara (do clique até a barra levava cerca de 3 s). Ela segue o tema claro ou escuro do Windows, não
  toma o foco do programa que você está usando e some sozinha quando a barra está pronta.

- **Agentes de IA não religam sozinhos:** se os ajustes estragarem e o programa recuperar a cópia de segurança, os
  agentes voltam desligados, mesmo que a cópia fosse de antes de você desligar. Se o arquivo de ajustes estiver
  ocupado, desligar vale na hora e o programa tenta gravar de novo sozinho; na dúvida, abre com os agentes desligados.
- **Aviso "IA" na barra:** com os agentes ligados, a barra mostra **IA** ao lado do **?**; um toque desliga na hora e
  apaga a senha.
- **A lupa não leva a imagem de uma tela para a outra:** ao trocar de tela, o círculo some e, se a lupa continua na
  mão, retrata a tela nova.
- **Saída garantida pelo teclado:** se a barra não responder ao Ctrl+Alt+F em 1,5 s, o programa solta o mouse e o
  teclado sozinho; se o Windows recusar, a barra avisa em vez de dizer Mouse livre. Se outro programa já usa o
  Ctrl+Alt+F, isso fica anotado no registro.
- **Cópia das capturas enviadas ao Giz Livre:** nova opção "Guardar cópia das capturas enviadas" na ajuda, desligada
  de fábrica. Desligada, o envio certo não deixa cópia em Documentos; se o envio falhar, a imagem fica guardada e o
  aviso diz onde.
- **Traço feito durante o envio ao Giz Livre fica na tela:** só sai a tinta que foi para o quadro.
- **Esc não apaga o texto em edição:** o texto (ou a medida) fica, e sai com o Ctrl+Z.
- **Atualização pela ajuda instala a versão mostrada:** se a versão publicada mudar entre a procura e o toque em
  Instalar, nada é baixado; procurar de novo pede nova confirmação.
- **Resolução nova na mesma tela:** a tinta e a barra voltam a cobrir a tela inteira quando a resolução, a escala ou o
  lugar da tela mudam.
- **Barra mais acessível:** os nomes lidos pelo leitor de tela acompanham o modo e o X armado; "Escrevendo" com mais
  contraste; Ajuda e Recolher maiores.
- **Desligar vale mesmo se a gravação falhar:** se o arquivo de ajustes estiver preso, a escolha de desligar os agentes
  ou a cópia das capturas vale na abertura seguinte, e a ajuda avisa que não conseguiu gravar.
- **Fechar com dúvida pede confirmação:** se a tinta não responder a tempo, o X pede o segundo toque; o X do Windows e o
  Alt+F4 também confirmam no segundo pedido.
- **Ctrl+Alt+F de socorro não é desfeito depois:** quando o programa solta o mouse sozinho, o atalho atrasado não volta
  a prendê-lo; se outro programa usa o Ctrl+Alt+F, a barra avisa.
- **Aviso dos agentes também com a barra recolhida:** anel amarelo no botão do giz.
- **Lupa:** pedir a mesma tela de novo refaz o retrato; se não der, o ponteiro volta a aparecer.
- **Desinstalar:** oferece apagar também os ajustes e a senha dos agentes (Não por padrão; as imagens ficam).
- **Textos:** o registro no INPI diz que foi feito sobre a 1.4.1; privacidade com as exceções (WebView2, agentes);
  conferir a origem antes de passar pelo aviso do Windows; créditos de terceiros completos; origem da bandeira.

## [1.4.2] - 2026-11-19

- **O Espaço não abre nem fecha o Giz:** com um vídeo por baixo, apertar o Espaço para pausar escolhia a mão (Mover)
  e, com isso, tirava do Mouse livre: o Giz voltava a pegar o clique. O Espaço deixou de ser atalho, e a mão passou
  para a tecla **I**. Na barra, o Espaço também não aperta mais o botão que estiver com o foco.
- **No Mouse livre, o teclado vai para o programa de baixo:** quem tocava no botão da barra deixava o foco do teclado
  no Giz, e o Espaço não chegava ao vídeo. Agora, ao ir para o Mouse livre, o foco passa para a janela de baixo (se
  estava no Giz). O Ctrl+Alt+F continua voltando a escrever de qualquer programa.
- **Tinta que some com tempo ajustável:** em Ajuda e ajustes, 2, 3 (de fábrica), 5 ou 10 segundos, guardado como os
  outros ajustes (comando novo `tinta.tempo`). O fim continua com o apagar suave de 0,7 s.
- **Lista de Aplicativos instalados sem a versão antiga:** num PC com instalações à mão, uma chave antiga do
  instalador de antes da 1.4.0, sem o desinstalador no lugar, ficava na lista com a versão velha. Agora o instalador e
  cada abertura da cópia instalada tiram só essa chave órfã; a que tem desinstalador continua sendo tirada por ele.
- **Sem sobras no Temp:** a pasta da atualização baixada, a cópia que desinstala e a cópia do instalador da migração
  saem na abertura seguinte da cópia instalada (só esses nomes, só os de mais de 10 minutos); o `--baixar-versao`
  apaga a pasta depois de conferir, e um download que falha ao abrir o zip também não deixa nada.
- **Texto da conexão do WebView2 corrigido:** a 1.4.1 medida no computador de uso do autor teve uma conexão em cada uma
  das 5 aberturas de 10 minutos (no Windows de testes, nenhuma). A ajuda, o README e o SECURITY dizem os dois números.
- **Reabrir logo depois de uma queda:** às vezes (1 em cerca de 50 reaberturas no teste) a cópia nova achava ainda
  presa a trava da cópia que tinha morrido e saía calada, sem abrir. Agora ela espera até 3 segundos pela trava e, se
  desistir, anota o motivo no `janelas.log`.
- **Registro no INPI** (BR 51 2026 010708-3) no README e no Sobre.

## [1.4.1] - 2026-11-03

- **Delete mantido pressionado não limpa a tela:** a repetição do teclado contava como o segundo toque de
  confirmação. Agora só um segundo toque de verdade limpa (achado da revisão do Codex, Ordem 23).
- **A confirmação de limpar vale só para a mesma tela:** com duas telas, o Delete apertado numa tela e o seguinte
  apertado na outra, depois de trocar, limpava a outra tela. Trocar de tela desarma a confirmação.
- **O WebView2 não acha os endereços da internet:** além dos serviços de rede desligados e do proxy que não existe, o
  componente passa a não resolver nenhum nome da internet (como no Giz Livre 1.17.0). O "Procurar versão nova" usa o
  WinHTTP do Windows, fora do WebView2, e não muda. A ajuda conta o que foi medido na 1.4.0 (5 de 5 aberturas de 10
  minutos com uma conexão).

## [1.4.0] - 2026-10-30

- **Tentativa de evitar a conexão do WebView2 com a Microsoft:** o componente abria sozinho uma conexão quando o perfil dele
  já estava registrado. O programa apaga só o arquivo `Local State` do próprio perfil antes de abrir (se nenhuma outra
  cópia o estiver usando), como achou o pesquisador da gestão. Medido por PID: sem o remédio, 4 de 4 aberturas
  conectaram; com ele, 9 de 12 medições de 90 a 180 s ficaram sem conexão, mas em 5 aberturas de 10 minutos só 2
  ficaram sem conexão (as outras 3 tiveram uma, aos 0,5, 2,9 e 8,8 minutos).
  No exe publicado, instalado, as 5 aberturas de 10 minutos medidas tiveram a conexão, nos primeiros segundos: nesta
  versão o remédio não se mostrou eficaz.
- **Correções da auditoria de 29/10** (`docs/AUDITORIA-2026-10-29-RESPOSTA.md`): fechar com desenho noutra tela ou
  com texto em edição pede confirmação; a Mão não apaga o Refazer; toque único desenha o ponto; um segundo dedo não
  emenda o traço; pressão zero sai fina; tinta que some não conta depois de sumir; limite do cabeçalho da API local.
- **Exe sem compressão interna** (a brotli do Tauri): com ela, o instalador levava 1 alerta de 75 no VirusTotal.
- **O instalador vai dentro de um zip** (`Instalar-GizNaTela-1.4.0.zip`): o .exe solto leva um alerta de um
  antivírus só, de causa não confirmada (o mesmo acusa a 1.3.2 publicada e até um programa Tauri mínimo); os zips dão zero. O Sobre da 1.4.0 em
  diante baixa o zip, confere o SHA-256 e o abre com o tar do Windows. O da 1.3.x não acha o instalador no zip: quem
  tem a 1.3.x baixa o zip na página e instala por cima.
- **Mais firme ao abrir:** o WebView2 às vezes falha ao criar a janela (0x80070578), por exemplo com outro programa
  abrindo e fechando janelas dele ao mesmo tempo. A barra nasce invisível e só aparece pronta; se a criação
  falhar, o programa tenta de novo (até 3 vezes) e, se não der, explica em português o que fazer, sem caixa técnica.
  O detalhe fica em `janelas.log`, na pasta dos ajustes.
- **Atualizar não fecha mais à força um Giz na Tela aberto:** o desinstalador da 1.3.x fechava todo GizNaTela.exe da
  conta, até uma cópia portátil com desenho. O instalador novo pede que cada cópia se feche como pelo X (com desenho,
  ela pede confirmação) e espera; a desinstalação também.
- **Na dúvida, não fecha:** se a camada não responde ou o estado vem vazio, o X e o pedido de um agente tratam a tela
  como tendo desenho e pedem confirmação, em vez de fechar e perder a tinta.
- **Troca do programa com volta atrás:** se o antigo já saiu do lugar e o novo não consegue entrar, o antigo volta, e o
  programa nunca fica sem o exe.
- **WebView2 que sobrou de uma queda:** uma consulta que falha não conta mais como "programa dono morto", e só conta
  como fechado o processo que saiu de fato. O perfil é lido argumento por argumento (com as regras do Windows): o
  texto dentro do valor de outro argumento não conta, duas chaves são ambíguas, e o processo conferido é o mesmo que
  fecha (um handle só).
- **A cópia de segurança dos ajustes não se perde:** o `config.json` estragado não é mais copiado por cima do
  `config.json.bak` bom.
- **Ajustes mexidos à mão:** uma espessura com nome que não existe (como `__proto__`) não entra, nem nas canetas prontas.
- **API local mais estrita:** cabeçalho que só pode vir uma vez (Content-Length, Host, token) repetido e o corpo em
  pedaços são recusados; desligar ou mudar o nível dos agentes cancela os pedidos que ainda não foram feitos.
- **Versão nova:** a soma publicada tem de ser 64 dígitos hexadecimais (o arquivo baixado já era conferido).
- **Sem caminhos deste computador dentro do exe:** a compilação troca as pastas da conta e do projeto por nomes curtos e
  liga o modo de produção do Tauri.
- **O zip do instalador leva um LEIA-ME curto:** extrair e abrir o exe.

- **Instalador próprio** (protótipo, decisão do professor de 29/10: sem assinatura paga, sem Inno, NSIS nem MSI):
  o `GizNaTela.exe`, baixado com o nome `Instalar-GizNaTela-<versão>.exe` (ou aberto com `--instalar`), se instala
  na conta, sem administrador. Ele:
  - se copia para a mesma pasta de antes;
  - cria os atalhos com o ID da barra de tarefas e aparece em Aplicativos instalados;
  - tira a instalação antiga do Inno;
  - aceita os argumentos que o Sobre da 1.3.x manda (`/S /reabrir=1`);
  - desinstala por uma cópia na pasta temporária (os ajustes e as imagens ficam).

  Teste: `tests/instalador_proprio.ps1`, também no workflow "PC limpo".
- **Menos conexões do WebView2:** o componente da Microsoft que desenha as janelas abria conexões com servidores da
  Microsoft por conta própria (SmartScreen, atualização de componentes, telemetria). O programa agora desliga esses
  serviços e manda o resto para um proxy que não existe, como o Bancada Livre. Medido por 4 minutos: de 3 conexões
  para 1, que o próprio componente abre e só o firewall bloquearia. A privacidade (README e ajuda) agora diz isso.
- **Duas contas no mesmo PC (laboratório):** o "Mandar ao Giz Livre" lê a porta e o código no arquivo da própria
  conta (`%LOCALAPPDATA%\Giz Livre\conexao.json`, combinado com a equipe do Giz Livre). Com o Giz Livre de outra conta
  aberto, abre o desta conta em vez de entregar lá. O Giz Livre antigo, que dá o código pelo `/api/info`, continua
  funcionando.
- **Instalador NSIS do próprio Tauri** (candidato, ao lado do Inno, até o VirusTotal decidir):
  - instala na mesma pasta das versões do Inno e tira a instalação antiga (os ajustes e as imagens ficam);
  - os atalhos levam o mesmo ID da barra de tarefas;
  - aceita o /SILENT e o /reabrir=1 que o "Instalar" do Sobre das versões até a 1.3.2 manda;
  - o Sobre passa a mandar /S /reabrir=1;
  - a instalação para todos (Arquivos de Programas) passa a mostrar a página em vez de se atualizar.

## [1.3.2] - 2026-10-28

Delete que limpa a tela.

- **Delete sem nada escolhido limpa a tela:** como no Giz Livre. O primeiro Delete avisa, o segundo (em até 3
  segundos) apaga toda a tinta; Ctrl+Z desfaz. Com o laço, o Delete continua apagando só o grupo.

## [1.3.1] - 2026-10-28

Fixar na barra de tarefas e texto de privacidade mais claro.

- **Fixar na barra de tarefas:** a barra de ferramentas ganhou botão próprio na barra de tarefas, com o ícone e o mesmo
  ID dos atalhos do instalador; dá para fixar o Giz na Tela ali. A camada de desenho continua sem botão, e tocar no
  botão não esconde a barra.
- **Privacidade:** o texto do README e da ajuda agora diz que, ao mandar instalar, o programa baixa o instalador e
  confere o arquivo, e que os agentes usam um código de acesso criado pelo programa (não uma senha).

## [1.3.0] - 2026-10-28

Atualizar pelo próprio programa e correções da revisão de código.

- **Atualizar pelo próprio programa:** na ajuda (Sobre), **Procurar versão nova** consulta o GitHub só quando você
  clica e diz se há versão nova, com as novidades. **Instalar** (com um segundo toque para confirmar) baixa o
  instalador da página de versões, confere o SHA-256 publicado junto e instala por cima; o Giz na Tela fecha e abre de
  novo sozinho. O instalador anota o que fez em `Documentos\Giz na Tela\atualizacao.log`. A versão portátil só mostra
  o endereço para baixar. Quem tem a 1.2.1 ou anterior instala esta versão à mão uma vez; dali em diante, pelo Sobre.
- Se o programa parar de repente, a causa fica anotada no arquivo `erros.txt`, na pasta de ajustes dele.
- **Alt+F4** na tela ou na barra agora passa pelo X: com desenho na tela, pede o segundo toque. Antes fechava sem
  perguntar (e a tinta se perdia) ou fechava só a barra, deixando a tela coberta sem controles.
- Um agente de IA não fecha mais o Giz na Tela com desenho na tela.
- Os ajustes ganham uma cópia de segurança: se o arquivo estragar, o programa usa a cópia em vez de voltar tudo ao
  de fábrica.
- Leitores de tela: os botões dizem se estão ligados, as bolinhas dizem o nome da cor, e as abas da ajuda são
  anunciadas como abas.
- Textos corrigidos (a dica do Salvar citava a pasta de outro programa).

## [1.2.1] - 2026-10-27

Versão pequena, só a correção abaixo.

- **Correção importante:** em tela baixa (notebook de 768 px com zoom de 125%), a barra nova é mais alta que a tela e
  o programa podia fechar sozinho ao abrir a barra recolhida ou ao abrir de novo. Agora a barra encolhe para caber e
  rola, sem esconder Desfazer, Salvar e o X.

## [1.2.0] - 2026-10-27

Pacote de melhorias. Quem já tem a 1.1.x ou a 1.0.x pode instalar por cima: os ajustes e as imagens ficam.

- **Projetor e outras telas:** com o projetor no modo estender, o botão de tela (tecla Y) leva a tinta e a barra para
  a outra tela, e traz de volta. Cada tela guarda a sua tinta. O programa abre na tela da última vez, se ela ainda
  estiver ligada. Salvar, copiar, congelar e a lupa usam a tela onde a tinta está.
- **Canetas prontas:** três bolinhas embaixo das espessuras, como três canetas na mesa: cada uma tem a sua cor, a
  sua espessura e é caneta ou marca-texto. Um toque (ou F2, F3 e F4) pega a caneta; com ela na mão, mudar a cor ou a
  espessura muda a própria caneta. "Voltar às cores de fábrica", na ajuda, volta também as canetas.
- **Laço** (tecla W, botão novo ao lado da mão; o Congelar passou para a fileira do quadro): contorne vários
  traços, formas e textos; depois arraste o grupo, toque numa cor para pintá-lo ou aperte Delete para apagar. Esc solta o grupo.
- **Copiar a tela** (Ctrl+C, botão novo): a tela com a tinta vai para a área de transferência, para colar num
  documento ou numa prova.
- **Botão lateral da caneta** (experimental, na ajuda, aba Mesa digitalizadora): enquanto apertado, vale a borracha,
  o marca-texto, a reta, a mão ou o laço; ao soltar, volta a ferramenta de antes. De fábrica, desligado. Com o
  mouse, vale o botão direito.
- **Shift na caneta e no marca-texto** deixa o traço reto (de 15 em 15 graus), como na reta.
- A ajuda (Sobre) dizia que o retrato da tela usava uma biblioteca que saiu na 1.1.1; agora diz o certo.

## [1.1.1] - 2026-10-27

Sem mudança no uso.

- **Retrato da tela com código próprio do Windows** (Congelar, Lupa, Ampliar, Salvar, Mandar ao Giz e o retrato pedido
  pelos agentes): sai uma biblioteca grande de captura e, com ela, os avisos de segurança das partes dela que nem
  entravam no programa. O programa fica menor por dentro.
- `osv-scanner.toml` explica os três avisos que sobram: são da parte Linux do Tauri ou só de compilação e não entram
  no programa do Windows.

## [1.1.0] - 2026-10-27

- **Setas mais nítidas:** a ponta vem aberta, em V, grande o bastante para ler de longe, e a haste ficou um quarto
  mais fina que o traço escolhido.
- **Seta dupla:** cada toque a mais no botão da seta (ou S de novo) passa pelos tipos: simples com ponta aberta,
  simples com ponta cheia, dupla com ponta aberta e dupla com ponta cheia. O ícone do botão mostra o tipo.
- **Cota** (botão novo, tecla K): arraste de uma ponta à outra do que quer medir; ao soltar, digite a medida (ou só
  Enter para deixar sem), que entra no meio da linha, sempre de pé para ler. O segundo toque troca as setas pelos
  tracinhos de arquitetura.
- **Medir** (botão da régua, tecla J): arraste e a medida aparece sozinha, em pixels da tela. Uma Cota com a medida
  digitada com unidade (ex.: 10 cm) sobre algo de tamanho conhecido vira a régua, e o Medir passa a dar cm.
- **Mover** (a mão, tecla Espaço): toque num traço, forma, texto ou carimbo e arraste; o Ctrl+Z devolve ao lugar.
- **Verde como cor de início**, na primeira bolinha (tecla 1). Tocar de novo na bolinha escolhida troca aquela cor pelo
  seletor de cores do Windows; a ajuda tem "Voltar às cores de fábrica".
- **Bandeira do Brasil** ao lado do nome, no topo da ajuda (Sobre).
- **O programa lembra as escolhas:** cor, espessura, tipos de seta e de cota, preenchimento e as cores das bolinhas
  voltam como estavam ao abrir de novo.

## [1.0.1] - 2026-10-27

Versão pequena, sem mudança no uso.

- **Ajuda → Sobre** mostra o endereço do código-fonte e das versões novas (github.com/HeraldoAntunes/giz-na-tela). O
  programa continua sem consultar a internet sozinho.
- Publicada também para o arquivo permanente do código no Zenodo, que dá ao Giz na Tela um identificador para
  citação (DOI).

## [1.0.0] - 2026-10-26

Primeira versão. Uma camada transparente por cima de qualquer programa, para escrever com a mesa digitalizadora, o
mouse ou a tela de toque.

- **Ferramentas:** caneta com pressão, marca-texto, borracha, reta, seta, retângulo, elipse (com preenchimento
  translúcido ou cheio), texto, numeração, visto e X, holofote e lupa; seis cores e três espessuras.
- **Tela:** quadro branco ou negro por cima de tudo, congelar a tela, ampliar um ponto para escrever em cima, tinta
  que some sozinha em 3 segundos.
- **Modo em palavras:** "Escrevendo" ou "Mouse livre" (o clique vai para os outros programas e a tinta fica);
  Ctrl+Alt+F volta a escrever de qualquer programa. Esc volta um passo e nunca fecha.
- **Barra recolhível** num botão verde que se arrasta; o programa lembra a posição e se estava recolhida.
- **Fechar com desenho na tela** pede um segundo toque no X.
- **Guardar:** salvar a tela com a tinta como imagem; mandar ao Giz Livre como quadro novo (abre o Giz se estiver
  fechado).
- **Dica do Windows Ink** quando a mesa chega como mouse (sem pressão), no máximo três vezes.
- **Comandos para tudo:** cada ação da barra é um comando nomeado, o mesmo para botão, atalho, agente de IA e teste.
- **Agentes de IA (opcional, desligado de fábrica):** API local com senha e servidor MCP (`GizNaTela.exe --mcp`), nos
  níveis "só ler" e "agir"; cada ação de agente mostra "Agente: ..." e sai com um Ctrl+Z.
- **Ajuda em português** (F1 ou o "?" da barra), com os atalhos tirados do próprio registro de comandos.
