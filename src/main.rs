// Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Programa principal (Tauri 2 com o WebView2)
// Camada transparente sempre por cima de tudo, onde a tinta fica, e a barra de ferramentas. A barra executa os
// comandos do registro (web/comandos.js); este host faz o que a página não pode: janelas, mouse livre, retrato da
// tela, arquivos, o envio ao Giz Livre, a API local e o MCP (GizNaTela.exe --mcp).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod abertura;
#[cfg(feature = "api")]
mod api;
mod atualizacao;
mod captura;
mod config;
#[cfg(feature = "instalar")]
mod instalador;
#[cfg_attr(not(feature = "api"), allow(dead_code))]   // o cabeçalho HTTP só serve à API
mod leitura;
#[cfg(feature = "api")]
mod mcp;
mod sistema;

use config::{Config, Opcoes};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
#[cfg(feature = "atalho-global")]
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

pub const VERSAO: &str = env!("CARGO_PKG_VERSION");

pub struct Estado {
    pub opcoes: Opcoes,
    pub config: Mutex<Config>,
    pub token: Mutex<Option<String>>,
    pub porta_api: Mutex<u16>,
    recolhida: Mutex<bool>,
    config_mudou: AtomicBool,
    pendentes: Mutex<HashMap<u64, mpsc::Sender<Value>>>,
    proximo: AtomicU64,
    // muda a cada troca do nível dos agentes: o pedido que começou antes da troca não é mais feito (src/api.rs)
    pub epoca_agentes: AtomicU64,
}

// a barra, a camada e a ajuda falam com o host por este objeto; window.CONFIG traz o que precisam saber ao abrir
const PONTE: &str = r#"
const inv = (c, a) => window.__TAURI__.core.invoke(c, a);
window.ponte = {
  camada: (nome, valor) => inv('camada', { nome, valor: valor ?? null }),
  fixar: (sim, pedido) => inv('fixar', { sim: !!sim, pedido: pedido ?? null }),
  recolher: sim => inv('recolher', { sim: !!sim }),
  salvar: giz => inv('salvar', { giz: !!giz }),
  capturar: largura => inv('capturar', { largura }),
  congelar: () => inv('congelar'),
  estadoCamada: e => inv('estado_camada', { e }),
  tecla: k => inv('tecla', { k }),
  fim: () => inv('fim'),
  ajuda: () => inv('ajuda'),
  info: () => inv('info'),
  agentes: nivel => inv('agentes', { nivel }),
  canetaVista: () => inv('caneta_vista'),
  aberturaPronta: () => inv('abertura_pronta'),
  atalhoVale: pedido => inv('atalho_vale', { pedido }),
  guardarCopia: sim => inv('guardar_copia', { sim }),
  dicaInk: () => inv('dica_ink_mostrada'),
  preferencias: p => inv('preferencias', { p }),
  escolherCor: atual => inv('escolher_cor', { atual }),
  procurarVersao: () => inv('procurar_versao'),
  instalarVersao: versao => inv('instalar_versao', { versao }),
  comandoNaBarra: (nome, args) => inv('comando_na_barra', { nome, args: args ?? {} }),
  copiar: () => inv('copiar'),
  telas: () => inv('telas'),
  mudarTela: numero => inv('mudar_tela', { numero }),
};"#;

pub fn js(app: &AppHandle, janela: &str, codigo: &str) {
    if let Some(w) = app.get_webview_window(janela) {
        let _ = w.eval(codigo);
    }
}

// Roda `corpo` (corpo de uma função async) numa janela e espera o valor de volta pelo comando "responder".
// É assim que a API pede um comando à barra e que a barra pede um desenho à camada.
pub fn chamar(app: &AppHandle, janela: &str, corpo: &str, espera: Duration) -> Result<Value, String> {
    let estado = app.state::<Estado>();
    let id = estado.proximo.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    estado.pendentes.lock().unwrap().insert(id, tx);
    let codigo = format!("(async () => {{ {corpo} }})().then(\
        v => window.__TAURI__.core.invoke('responder', {{ id: {id}, r: {{ ok: true, valor: v ?? null }} }}),\
        e => window.__TAURI__.core.invoke('responder', {{ id: {id}, r: {{ ok: false, erro: String(e && e.message || e) }} }}))");
    let r = match app.get_webview_window(janela) {
        None => Err(format!("janela {janela} fechada")),
        Some(w) => w.eval(&codigo).map_err(|e| e.to_string())
            .and_then(|_| rx.recv_timeout(espera).map_err(|_| "o anotador não respondeu a tempo".to_string())),
    };
    estado.pendentes.lock().unwrap().remove(&id);
    let r = r?;
    if r["ok"].as_bool() == Some(true) { Ok(r["valor"].clone()) } else { Err(r["erro"].as_str().unwrap_or("erro").to_string()) }
}

#[tauri::command]
fn responder(estado: State<Estado>, id: u64, r: Value) {
    if let Some(tx) = estado.pendentes.lock().unwrap().remove(&id) {
        let _ = tx.send(r);
    }
}

// a barra só pode pedir à camada as funções desta lista; o valor vai serializado em JSON, nunca colado como código
const DA_CAMADA: [&str; 25] = ["estado", "seta", "cota", "escala", "mover", "cor", "ferramenta", "espessura", "desfazer", "refazer", "limpar", "quadro", "some",
    "someTempo", "preencher", "congelar", "ampliar", "aviso", "adicionar", "escrevendo", "tela", "botao", "selecao", "marcarEnvio", "limparEnviados"];
#[tauri::command]
async fn camada(app: AppHandle, nome: String, valor: Value) -> Result<Value, String> {
    if !DA_CAMADA.contains(&nome.as_str()) {
        return Err(format!("a camada não tem {nome}"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        chamar(&app, "camada", &format!("return await camada.{nome}({valor})"), Duration::from_secs(20))
    }).await.map_err(|e| e.to_string())?
}
// a camada conta à barra o que mudou por conta própria (traço feito à mão, tinta que sumiu, ponto do ampliar)
#[tauri::command]
fn estado_camada(app: AppHandle, e: Value) {
    js(&app, "barra", &format!("estadoCamada({e})"));
}
// atalhos teclados com o foco na camada: vão para a barra, que guarda o estado dos botões
#[tauri::command]
fn tecla(app: AppHandle, k: String) {
    js(&app, "barra", &format!("tecla({})", json!(k)));
}

// Mouse livre: o clique e a caneta passam para os programas de baixo; a tinta continua na tela
#[tauri::command]
// pedido: o número do Ctrl+Alt+F que levou a esta troca (R3-02); a troca vale só se o programa ainda não o socorreu,
// e o pedido só conta como atendido depois de o Windows aceitar a mudança. Devolve o modo de agora.
fn fixar(app: AppHandle, sim: bool, pedido: Option<u64>) -> Option<bool> {
    resposta_do_fixar(sim, pedido, || soltar_mouse(&app, sim))
}
// R5-02 da 5ª auditoria: o modo de agora, ou None quando o pedido venceu (o programa já socorreu esse Ctrl+Alt+F)
fn resposta_do_fixar(sim: bool, pedido: Option<u64>, mudar: impl FnOnce() -> bool) -> Option<bool> {
    if let Some(p) = pedido {
        // vencido: o programa já socorreu esse pedido (com sucesso ou não) e a barra já recebeu o resultado do socorro
        if !atalho_pedido_vale(p) { return None; }
    }
    let ok = mudar();
    if ok { if let Some(p) = pedido { atalho_atendido(p); } }
    Some(if ok { sim } else { !sim })
}
fn soltar_mouse(app: &AppHandle, sim: bool) -> bool {
    let Some(w) = app.get_webview_window("camada") else { return false };
    if w.set_ignore_cursor_events(sim).is_err() { return false; }
    let _ = w.eval(&format!("camada.escrevendo({})", !sim));
    // o teclado vai junto com o clique: sem isso o Espaço (pausar o vídeo) ficava na barra do Giz
    if sim { if let Ok(h) = w.hwnd() { sistema::soltar_teclado(h.0 as isize); } }
    true
}

// achado 03 da auditoria da 1.4.2: o Ctrl+Alt+F passa pela barra; se ela não responder em 1,5 s (travada), o próprio
// programa solta o mouse e o teclado, para o professor nunca ficar preso atrás da tinta
// R2-03 da 2ª auditoria: cada Ctrl+Alt+F tem número; a barra pergunta (atalho_vale) antes de agir. O que o programa
// já socorreu não vale mais quando a barra voltar a andar, para a tecla atrasada não prender o mouse de novo
static ATALHO_PEDIDO: AtomicU64 = AtomicU64::new(0);
static ATALHO_ATENDIDO: AtomicU64 = AtomicU64::new(0);
static ATALHO_SOCORRIDO: AtomicU64 = AtomicU64::new(0);
static ATALHO_OCUPADO: AtomicBool = AtomicBool::new(false);
const ATALHO_PRAZO: Duration = Duration::from_millis(1500);
fn atalho_sem_resposta(pedido: u64) -> bool { ATALHO_ATENDIDO.load(Ordering::SeqCst) < pedido }
// vale se o programa ainda não o socorreu; atendido só quando o modo mudou de fato (as pontas rodam na thread principal)
fn atalho_pedido_vale(pedido: u64) -> bool { pedido > ATALHO_SOCORRIDO.load(Ordering::SeqCst) }
fn atalho_atendido(pedido: u64) { ATALHO_ATENDIDO.fetch_max(pedido, Ordering::SeqCst); }
#[tauri::command]
fn atalho_vale(pedido: u64) -> bool { atalho_pedido_vale(pedido) }
// o socorro de um Ctrl+Alt+F que a barra não atendeu a tempo: a tecla atrasada deixa de valer (ela voltaria a alternar
// o modo), e o pedido só conta como atendido se o Windows aceitou soltar o mouse. Devolve None se a barra já atendeu,
// e senão se soltou (R4-02 da 4ª auditoria)
fn socorrer_atalho(pedido: u64, soltar: impl FnOnce() -> bool) -> Option<bool> {
    if !atalho_sem_resposta(pedido) { return None; }
    ATALHO_SOCORRIDO.fetch_max(pedido, Ordering::SeqCst);
    let soltou = soltar();
    if soltou { atalho_atendido(pedido); }
    Some(soltou)
}
// a barra pintou: a tela de abertura pode sumir
#[tauri::command]
fn abertura_pronta() { abertura::barra_pronta(); }
#[cfg_attr(not(feature = "atalho-global"), allow(dead_code))]
fn atalho_mouse_livre(app: &AppHandle) {
    let pedido = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
    js(app, "barra", &format!("atalhoF({pedido})"));
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(ATALHO_PRAZO);
        if !atalho_sem_resposta(pedido) { return; }
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(soltou) = socorrer_atalho(pedido, || soltar_mouse(&a, true)) else { return };
            // R4-02 da 4ª auditoria: "Mouse livre" só quando o Windows aceitou a troca; se não, a barra avisa e continua
            // mostrando o modo de verdade, e o próximo Ctrl+Alt+F tenta de novo
            js(&a, "barra", if soltou { "socorroMouseLivre()" } else { "socorroFalhou()" });
            anotar_linha(&a.state::<Estado>().opcoes.dados, if soltou {
                "a barra não respondeu ao Ctrl+Alt+F em 1,5 s: o programa soltou o mouse e o teclado sozinho"
            } else {
                "a barra não respondeu ao Ctrl+Alt+F em 1,5 s e o Windows recusou soltar o mouse: a camada continua escrevendo"
            });
        });
    });
}

// recolher: a barra encolhe para o botão do giz, presa à direita de onde estava; abrir faz o caminho de volta
const BARRA: (f64, f64) = (132.0, 640.0);   // fileiras das canetas prontas (com o rótulo) e de tela/copiar
const BOTAO: f64 = 56.0;
fn deslocamento_do_botao(k: f64) -> i32 { ((BARRA.0 - BOTAO) * k) as i32 }
// a barra aberta cabe na tela: numa tela baixa (notebook de 768 px com zoom) a janela encolhe e o conteúdo rola
fn barra_na_tela(m: Option<tauri::Monitor>) -> (f64, f64) {
    let alt = m.map(|m| m.size().height as f64 / m.scale_factor()).unwrap_or(BARRA.1 + 20.0);
    (BARRA.0, BARRA.1.min(alt - 20.0).max(200.0))
}
#[tauri::command]
fn recolher(app: AppHandle, sim: bool) {
    let estado = app.state::<Estado>();
    {
        let mut r = estado.recolhida.lock().unwrap();
        if *r == sim { return; }
        *r = sim;
    }
    estado.config.lock().unwrap().recolhida = sim;
    estado.config_mudou.store(true, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window("barra") {
        let k = w.scale_factor().unwrap_or(1.0);
        if let Ok(p) = w.outer_position() {
            let dx = deslocamento_do_botao(k);
            let aberta = barra_na_tela(w.current_monitor().ok().flatten());
            let (x, y, tam) = if sim { (p.x + dx, p.y, (BOTAO, BOTAO)) } else { (p.x - dx, p.y, aberta) };
            // o botão pode ter sido arrastado para perto da borda: a barra aberta não pode sair da tela
            let (x, y) = dentro_do_monitor(&w, x, y, tam, k);
            let _ = w.set_size(tauri::LogicalSize::new(tam.0, tam.1));
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        }
    }
}
fn dentro_do_monitor(w: &tauri::WebviewWindow, x: i32, y: i32, tam: (f64, f64), k: f64) -> (i32, i32) {
    let (lx, ly) = ((tam.0 * k) as i32, (tam.1 * k) as i32);
    match w.current_monitor() {
        // barra mais alta que a tela (notebook de 768 px com zoom de 125%): encosta no alto em vez de parar o programa
        // (clamp com o limite de baixo acima do de cima é erro fatal no Rust)
        Ok(Some(m)) => {
            let (p, t) = (m.position(), m.size());
            (x.min(p.x + t.width as i32 - lx).max(p.x), y.min(p.y + t.height as i32 - ly).max(p.y))
        }
        _ => (x, y),
    }
}

#[tauri::command]
async fn congelar(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (img, _) = captura::retratar(&app, &["camada", "barra", "ajuda"])?;
        Ok(captura::data_url(&captura::png(&img)?))
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
async fn salvar(app: AppHandle, giz: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || captura::salvar(&app, giz)).await.map_err(|e| e.to_string())?
}
#[tauri::command]
async fn copiar(app: AppHandle) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || captura::copiar(&app)).await.map_err(|e| e.to_string())?
}

// ---- telas (monitores): a camada fica numa tela por vez; trocar leva a camada e a barra para a outra (o projetor) ----
// a 1 é a principal; as outras seguem da esquerda para a direita, como o Windows as mostra
fn telas_em_ordem(app: &AppHandle) -> Vec<tauri::Monitor> {
    let principal = app.primary_monitor().ok().flatten().map(|m| *m.position());
    let mut v = app.available_monitors().unwrap_or_default();
    v.sort_by_key(|m| (Some(*m.position()) != principal, m.position().x, m.position().y));
    v
}
// a tela de agora é a que contém o meio da camada
fn tela_atual(app: &AppHandle, lista: &[tauri::Monitor]) -> usize {
    let meio = app.get_webview_window("camada").and_then(|w| Some((w.outer_position().ok()?, w.outer_size().ok()?)))
        .map(|(p, t)| (p.x + t.width as i32 / 2, p.y + t.height as i32 / 2));
    meio.and_then(|(x, y)| lista.iter().position(|m| {
        let (p, t) = (m.position(), m.size());
        x >= p.x && y >= p.y && x < p.x + t.width as i32 && y < p.y + t.height as i32
    })).map(|i| i + 1).unwrap_or(1)
}
fn descrever_telas(app: &AppHandle) -> Value {
    let lista = telas_em_ordem(app);
    let atual = tela_atual(app, &lista);
    json!({ "atual": atual, "telas": lista.iter().enumerate().map(|(i, m)| json!({ "numero": i + 1,
        "nome": m.name().cloned().unwrap_or_else(|| format!("tela {}", i + 1)), "largura": m.size().width,
        "altura": m.size().height, "x": m.position().x, "y": m.position().y, "escala": m.scale_factor(),
        "principal": i == 0 })).collect::<Vec<_>>() })
}
#[tauri::command]
fn telas(app: AppHandle) -> Value { descrever_telas(&app) }

// leva a camada para cobrir a tela inteira e a barra para o meio da direita dela
fn por_na_tela(app: &AppHandle, m: &tauri::Monitor) -> Result<(), String> {
    let (p, t, k) = (*m.position(), *m.size(), m.scale_factor());
    let camada = app.get_webview_window("camada").ok_or("camada fechada")?;
    // a posição primeiro: ao cruzar para uma tela de outra escala o Windows reajusta o tamanho, que vem depois
    camada.set_position(p).map_err(|e| e.to_string())?;
    camada.set_size(t).map_err(|e| e.to_string())?;
    if let Some(barra) = app.get_webview_window("barra") {
        let recolhida = *app.state::<Estado>().recolhida.lock().unwrap();
        let dx = if recolhida { deslocamento_do_botao(k) } else { 0 };
        let tam = barra_na_tela(Some(m.clone()));
        let x = p.x + t.width as i32 - (148.0 * k) as i32 + dx;
        let y = p.y + ((t.height as f64 - tam.1 * k) / 2.0).max(10.0 * k) as i32;
        barra.set_position(tauri::PhysicalPosition::new(x, y)).map_err(|e| e.to_string())?;
        if !recolhida { barra.set_size(tauri::LogicalSize::new(tam.0, tam.1)).map_err(|e| e.to_string())?; }
    }
    Ok(())
}
#[tauri::command]
fn mudar_tela(app: AppHandle, numero: usize) -> Result<Value, String> {
    let lista = telas_em_ordem(&app);
    let m = lista.get(numero.wrapping_sub(1)).ok_or(format!("não há a tela {numero} (há {})", lista.len()))?;
    por_na_tela(&app, m)?;
    let estado = app.state::<Estado>();
    estado.config.lock().unwrap().tela = m.name().cloned();
    estado.config_mudou.store(true, Ordering::Relaxed);
    let mut r = descrever_telas(&app);
    r["atual"] = json!(numero);   // a janela pode ainda estar terminando de mudar
    Ok(r)
}
#[tauri::command]
async fn capturar(app: AppHandle, largura: u32) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || captura::ler(&app, largura)).await.map_err(|e| e.to_string())?
}

// versão nova: só pela ajuda (Sobre), nunca por agente; nada é instalado sem o professor confirmar lá
#[tauri::command]
async fn procurar_versao() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(atualizacao::procurar).await.map_err(|e| e.to_string())?
}
#[tauri::command]
async fn instalar_versao(app: AppHandle, versao: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || atualizacao::instalar(&app, &versao)).await.map_err(|e| e.to_string())?
}

// R4-06 da 4ª auditoria: gravação que falhou tenta de novo sozinha (a periódica, de 1 em 1 s), sem o professor precisar
// tocar em nada; o janelas.log recebe só a primeira falha de cada série e a volta ao normal
static FALHANDO: AtomicBool = AtomicBool::new(false);
fn gravar_config(app: &AppHandle) -> bool {
    let estado = app.state::<Estado>();
    // R5-01: a cópia dos ajustes é tirada na vez de gravar (uma gravação antiga não desfaz uma escolha mais nova)
    if let Err(e) = config::gravar_atual(&estado.config, &estado.opcoes.dados) {
        if !FALHANDO.swap(true, Ordering::SeqCst) {
            anotar_linha(&estado.opcoes.dados, &format!("não gravou os ajustes ({e}); o programa tenta de novo a cada segundo"));
        }
        estado.config_mudou.store(true, Ordering::Relaxed);
        return false;
    }
    if !config::saindo() && FALHANDO.swap(false, Ordering::SeqCst) {
        anotar_linha(&estado.opcoes.dados, "os ajustes foram gravados na nova tentativa");
    }
    true
}
// responde antes de sair, para o pedido da API (ou do teste) receber a confirmação
#[tauri::command]
fn fim(app: AppHandle) {
    // grava e fecha a porta com a mesma vez de gravar (R6-01): uma escolha aceita antes vai nesta gravação; uma que
    // chegar depois é recusada com aviso. Daqui em diante nenhuma gravação começa (a periódica era cortada no meio)
    let dados = app.state::<Estado>().opcoes.dados.clone();
    if let Err(e) = config::gravar_e_sair(&app.state::<Estado>().config, &dados) {
        anotar_linha(&dados, &format!("não gravou os ajustes ao sair ({e}); ficam no config.json.tmp para a próxima abertura"));
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        // uma gravação em curso termina antes da saída
        drop(config::trava_de_gravacao());
        app.exit(0);
        // vigia: às vezes (1 em ~40 nos testes de 10/12/2026) o programa não terminava de sair depois do X. Os
        // ajustes já foram gravados acima; 3 s depois, com a trava livre, encerra o processo e anota
        std::thread::sleep(Duration::from_secs(3));
        let _livre = config::trava_de_gravacao();
        anotar_linha(&dados, "o programa não saiu 3 s depois de fechar: o vigia encerrou o processo (os ajustes já estavam gravados)");
        std::process::exit(0);
    });
}

#[tauri::command]
async fn ajuda(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("ajuda") {
        let _ = w.unminimize();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let camada = app.get_webview_window("camada").ok_or("camada fechada")?;
    WebviewWindowBuilder::new(&app, "ajuda", WebviewUrl::App("ajuda.html".into()))
        .parent(&camada).map_err(|e| e.to_string())?
        .title("Giz na Tela: ajuda e ajustes")
        .inner_size(680.0, 720.0)
        .min_inner_size(480.0, 400.0)
        .center()
        .always_on_top(true)
        .initialization_script(&iniciar_js(&app))
        .additional_browser_args(SEM_REDE)
        .build().map_err(|e| e.to_string())?;
    Ok(())
}

// o que a ajuda mostra: versão, pastas, porta e o nível dos agentes
#[tauri::command]
fn info(app: AppHandle) -> Value {
    let estado = app.state::<Estado>();
    let cfg = estado.config.lock().unwrap().clone();
    json!({ "versao": VERSAO, "agentes": cfg.agentes, "porta": *estado.porta_api.lock().unwrap(),
            "preferencias": cfg.preferencias, "guardar_copia": cfg.guardar_copia,
            "dados": estado.opcoes.dados.display().to_string(),
            "capturas": captura::pasta_capturas(&app).map(|p| p.display().to_string()).unwrap_or_default(),
            "exe": std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
            "instalado": atualizacao::modo_instalado().is_some() })
}

// liga, desliga ou muda o nível dos agentes; ligar de novo depois de desligar troca o token
#[tauri::command]
fn agentes(app: AppHandle, nivel: String) -> Result<Value, String> {
    if !config::NIVEIS.contains(&nivel.as_str()) {
        return Err("nível inválido".into());
    }
    let estado = app.state::<Estado>();
    // R6-01: a mudança e a gravação vão juntas; durante a saída a escolha é recusada, não "gravada" sem chegar ao disco
    let gravou = escolha_gravada(&app, config::mudar_e_gravar(&estado.config, &estado.opcoes.dados, |c| c.agentes = nivel.clone()))?;
    // nova época: os pedidos dos agentes que ainda não foram feitos (na API ou na fila da barra) são cancelados
    let epoca = estado.epoca_agentes.fetch_add(1, Ordering::SeqCst) + 1;
    js(&app, "barra", &format!("agentesMudaram({epoca}, {})", json!(nivel)));
    preparar_token(&estado, &nivel).map_err(|e| e.to_string())?;
    // R2-01: a ajuda avisa quando a escolha vale agora mas não foi gravada
    let mut v = info(app.clone());
    v["gravou"] = json!(gravou);
    Ok(v)
}
fn preparar_token(estado: &Estado, nivel: &str) -> std::io::Result<()> {
    let pasta = estado.opcoes.dados.join("agente");
    let arq = pasta.join("token");
    let mut token = estado.token.lock().unwrap();
    if nivel == "desligado" {
        *token = None;
        if arq.exists() { std::fs::remove_file(&arq)?; }
        return Ok(());
    }
    if token.is_none() {
        let lido = std::fs::read_to_string(&arq).ok().map(|t| t.trim().to_string()).filter(|t| t.len() == 64);
        let t = match lido { Some(t) => t, None => sistema::token_novo()? };
        std::fs::create_dir_all(&pasta)?;
        std::fs::write(&arq, &t)?;
        *token = Some(t);
    }
    Ok(())
}

// ajuda: guardar ou não a cópia das capturas mandadas ao Giz Livre (achado 04 da auditoria da 1.4.2)
#[tauri::command]
fn guardar_copia(app: AppHandle, sim: bool) -> Result<Value, String> {
    let estado = app.state::<Estado>();
    let gravou = escolha_gravada(&app, config::mudar_e_gravar(&estado.config, &estado.opcoes.dados, |c| c.guardar_copia = sim))?;
    let mut v = info(app.clone());
    v["gravou"] = json!(gravou);
    Ok(v)
}
// R6-01: aceita e gravada (true), aceita sem gravar (false: a periódica e a saída tentam de novo) ou recusada (Err)
const TARDE: &str = "o Giz na Tela está fechando: a escolha não foi aceita e nada mudou. Faça de novo depois de reabrir";
fn escolha_gravada(app: &AppHandle, m: config::Mudanca) -> Result<bool, String> {
    let dados = &app.state::<Estado>().opcoes.dados;
    match m {
        config::Mudanca::Gravada => Ok(true),
        config::Mudanca::NaoGravou(e) => {
            anotar_linha(dados, &format!("não gravou a escolha ({e}); o programa tenta de novo a cada segundo e ao sair"));
            app.state::<Estado>().config_mudou.store(true, Ordering::Relaxed);
            Ok(false)
        }
        config::Mudanca::Tarde => { anotar_linha(dados, "uma escolha chegou durante a saída e foi recusada"); Err(TARDE.into()) }
    }
}
#[tauri::command]
fn caneta_vista(app: AppHandle) {
    let estado = app.state::<Estado>();
    estado.config.lock().unwrap().caneta_vista = true;
    estado.config_mudou.store(true, Ordering::Relaxed);
}
#[tauri::command]
fn dica_ink_mostrada(app: AppHandle) {
    let estado = app.state::<Estado>();
    estado.config.lock().unwrap().dicas_ink += 1;
    estado.config_mudou.store(true, Ordering::Relaxed);
}

// a barra manda as escolhas dela a cada mudança; vão para o config.json com os outros ajustes
#[tauri::command]
fn preferencias(app: AppHandle, p: Value) {
    if p.to_string().len() > 4096 { return; }
    let estado = app.state::<Estado>();
    estado.config.lock().unwrap().preferencias = p;
    estado.config_mudou.store(true, Ordering::Relaxed);
}
// seletor de cores do Windows, por cima da barra (segundo toque numa bolinha de cor)
#[tauri::command]
async fn escolher_cor(app: AppHandle, atual: String) -> Option<String> {
    let dona = app.get_webview_window("barra").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || sistema::escolher_cor(dona, &atual)).await.ok().flatten()
}
// a ajuda só pode pedir à barra os comandos desta lista; a barra valida os parâmetros como os de qualquer botão
#[tauri::command]
fn comando_na_barra(app: AppHandle, nome: String, args: Value) {
    if ["cores.restaurar", "caneta.botao", "tinta.tempo"].contains(&nome.as_str()) && args.is_object() && args.to_string().len() < 1024 {
        js(&app, "barra", &format!("executar({}, {}, 'botao').catch(() => {{}})", json!(nome), args));
    }
}

fn iniciar_js(app: &AppHandle) -> String {
    let estado = app.state::<Estado>();
    let cfg = estado.config.lock().unwrap().clone();
    // a dica do Windows Ink aparece no máximo 3 vezes e nunca depois que uma caneta de verdade chegou
    let config = json!({ "versao": VERSAO, "recolhida": cfg.recolhida, "caneta_vista": cfg.caneta_vista, "agentes": cfg.agentes,
                         "atalho_ocupado": ATALHO_OCUPADO.load(Ordering::SeqCst),
                         "dica_ink": !cfg.caneta_vista && cfg.dicas_ink < 3, "preferencias": cfg.preferencias });
    format!("window.CONFIG = {config};{PONTE}")
}

// O WebView2 abre conexões com a Microsoft por conta própria (SmartScreen, atualização de componentes, telemetria). As
// páginas daqui não usam a rede (tudo passa pelo programa, e o "Procurar versão nova" é feito em Rust), então os
// serviços de rede dele ficam desligados, o que sobrar vai para um proxy que não existe e nenhum nome da internet
// resolve (na 1.4.0 ainda sobrava uma conexão com a Microsoft; o Giz Livre 1.17.0 zerou assim). O atualizador do Sobre
// é WinHTTP, fora do WebView2, e não passa por nada disto. As três janelas dividem o mesmo WebView2: todas precisam
// dos mesmos argumentos.
const SEM_REDE: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,AutofillServerCommunication,OptimizationHints,MediaRouter,msEdgeTranslate --disable-background-networking --disable-component-update --disable-domain-reliability --disable-sync --no-pings --disable-client-side-phishing-detection --proxy-server=http://127.0.0.1:9 --proxy-bypass-list=<-loopback> --host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE 127.0.0.1\"";

// registro das tentativas que falharam ao criar as janelas (só o detalhe técnico; a pessoa vê a mensagem em português)
fn anotar_janelas(dados: &std::path::Path, falhas: &[String]) {
    anotar_linha(dados, &format!("tentativa {} de criar as janelas falhou: {}", falhas.len(),
        falhas.last().map(String::as_str).unwrap_or("")));
}
fn anotar_linha(dados: &std::path::Path, texto: &str) {
    let t = sistema::agora();
    let linha = format!("{}-{:02}-{:02} {:02}:{:02}:{:02} versão {VERSAO}: {texto}\n",
        t.ano, t.mes, t.dia, t.hora, t.minuto, t.segundo);
    let _ = std::fs::create_dir_all(dados);
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(dados.join("janelas.log"))
        .and_then(|mut f| std::io::Write::write_all(&mut f, linha.as_bytes()));
}

// A camada e a barra. A barra nasce invisível e só aparece pronta (o setup a mostra no fim). A camada nasce visível
// (é transparente): criada escondida, o WebView2 recusa a janela com 0x80070578, em toda tentativa.
fn criar_janelas(app: &tauri::App, inicio: &str, (larg, alt): (f64, f64), aberta: (f64, f64), tam: (f64, f64))
    -> Result<(tauri::WebviewWindow, tauri::WebviewWindow), String> {
    // só na compilação de teste: GIZ_TESTE_FALHAR_JANELA=n faz as n primeiras tentativas falharem como o WebView2
    // falha às vezes (0x80070578), para o teste tests/testar_janelas.py
    #[cfg(debug_assertions)]
    {
        static FEITAS: AtomicU64 = AtomicU64::new(0);
        let falhar: u64 = std::env::var("GIZ_TESTE_FALHAR_JANELA").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        if FEITAS.fetch_add(1, Ordering::Relaxed) < falhar {
            return Err("failed to create webview: WebView2 error 0x80070578 (falha forçada pelo teste)".into());
        }
    }
    let camada = WebviewWindowBuilder::new(app, "camada", WebviewUrl::App("camada.html".into()))
        .title("Giz na Tela - camada")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .position(0.0, 0.0)
        .inner_size(larg, alt)
        .initialization_script(inicio)
        .additional_browser_args(SEM_REDE)
        .build().map_err(|e| format!("camada: {e}"))?;
    // a barra pertence à camada: o Windows mantém janela "filha" sempre na frente da dona
    let barra = WebviewWindowBuilder::new(app, "barra", WebviewUrl::App("barra.html".into()))
        .parent(&camada).map_err(|e| e.to_string())?
        .title("Giz na Tela")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .minimizable(false)   // tocar no botão da barra de tarefas não some com a barra
        .visible(false)
        .position(larg - 148.0, ((alt - aberta.1) / 2.0).max(10.0))   // no meio da altura, à direita
        .inner_size(tam.0, tam.1)
        .initialization_script(inicio)
        .additional_browser_args(SEM_REDE)
        .build().map_err(|e| format!("barra: {e}"))?;
    Ok((camada, barra))
}

fn main() {
    sistema::marcar_programa();
    // Instalar-GizNaTela-<versão>.exe, --instalar e --desinstalar: o próprio programa se instala (src/instalador.rs)
    #[cfg(feature = "instalar")]
    {
        if let Some(codigo) = instalador::pedido() {
            std::process::exit(codigo);
        }
        if atualizacao::modo_instalado().is_some() {
            instalador::conferir_instalacao();
        }
    }
    let opcoes = Opcoes::da_linha_de_comando();
    // uma parada inesperada fica anotada em <dados>\erros.txt: o programa não tem console para mostrá-la
    let pasta = opcoes.dados.clone();
    let padrao = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let t = sistema::agora();
        let linha = format!("{}-{:02}-{:02} {:02}:{:02}:{:02} versão {VERSAO}: {info}\n", t.ano, t.mes, t.dia, t.hora,
            t.minuto, t.segundo);
        let _ = std::fs::create_dir_all(&pasta);
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(pasta.join("erros.txt"))
            .and_then(|mut f| std::io::Write::write_all(&mut f, linha.as_bytes()));
        padrao(info);
    }));
    // para conferir a atualização sem instalar nada: procura a versão mais recente, ou baixa e confere o SHA-256
    if std::env::args().any(|a| a == "--procurar-versao") {
        println!("{}", atualizacao::procurar().unwrap_or_else(|e| json!({ "erro": e })));
        return;
    }
    if std::env::args().any(|a| a == "--baixar-versao") {
        match atualizacao::baixar_e_conferir(None, |_, _| {}) {
            Ok((v, arq)) => {
                // só confere: a pasta do download sai do Temp em seguida (nada é instalado)
                let apagou = arq.parent().is_some_and(|p| std::fs::remove_dir_all(p).is_ok());
                println!("{}", json!({ "versao": v, "arquivo": arq.display().to_string(), "sha256": "confere",
                    "pasta_apagada": apagou }));
            }
            Err(e) => println!("{}", json!({ "erro": e })),
        }
        return;
    }
    #[cfg(feature = "api")]
    if opcoes.mcp {
        std::process::exit(mcp::rodar(&opcoes));
    }
    // Também numa abertura comum espera um pouco: logo depois de uma queda (o exe morto à força), a trava da cópia
    // que morreu às vezes ainda não soltou, e a nova desistia calada (a falha rara do testar_queda, 1 em ~50 reaberturas,
    // pega em 18/11/2026: saiu antes de fechar o WebView2 órfão, sem erros.txt). Com outra cópia aberta de verdade,
    // só demora 3 s para sair.
    let espera = if std::env::args().any(|a| a == "--depois-de-atualizar") { 15 } else { 3 };
    if sistema::ja_aberto(&opcoes.dados.display().to_string().to_lowercase(), Duration::from_secs(espera)) {
        anotar_linha(&opcoes.dados, "outra cópia do Giz na Tela já está aberta com esta pasta de dados: esta saiu");
        return;
    }
    // pacote "para escola sem internet": o instalador do WebView2 da Microsoft ao lado do programa
    let ao_lado = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
    if !sistema::tem_webview2() && !ao_lado.is_some_and(|p| sistema::instalar_webview2_de(&p, false)) {
        sistema::avisar_sem_webview2();
        return;
    }
    // tela de abertura (padrão de 15/12/2026): nasce aqui, antes do WebView2, numa thread própria; não aparece nos
    // testes automáticos nem no MCP (instalar, desinstalar, procurar versão e a segunda cópia já saíram acima)
    if !abertura::sem_tela(&std::env::args().collect::<Vec<_>>()) {
        abertura::mostrar(None);
    }
    // o WebView2 que sobrou de uma queda segura o perfil e faria a janela falhar (já com a trava de instância única)
    sistema::fechar_webview2_orfao(&opcoes.dados);
    #[cfg(feature = "esquecer-perfil")]
    sistema::esquecer_perfil_do_webview2();
    let mut config = Config::ler(&opcoes.dados);
    // R4-01: a abertura desligou os agentes por um .tmp ilegível; e a restrição que não chegou ao principal regrava
    if let Some(m) = config.ao_abrir.take() { anotar_linha(&opcoes.dados, &m); }
    let regravar = std::mem::take(&mut config.regravar);
    let estado = Estado { config: Mutex::new(config), token: Mutex::new(None), porta_api: Mutex::new(0),
        recolhida: Mutex::new(false), config_mudou: AtomicBool::new(regravar), pendentes: Mutex::new(HashMap::new()),
        proximo: AtomicU64::new(1), epoca_agentes: AtomicU64::new(0), opcoes };
    let nivel = estado.config.lock().unwrap().agentes.clone();
    let _ = preparar_token(&estado, &nivel);
    let resultado = tauri::Builder::default()
        .manage(estado)
        .invoke_handler(tauri::generate_handler![responder, camada, estado_camada, tecla, fixar, recolher, congelar,
            salvar, capturar, fim, ajuda, info, agentes, guardar_copia, atalho_vale, abertura_pronta, caneta_vista, dica_ink_mostrada, preferencias, escolher_cor,
            comando_na_barra, copiar, telas, mudar_tela, procurar_versao, instalar_versao]);
    // Ctrl+Alt+F liga e desliga o Mouse livre de qualquer programa (com ele ligado o teclado não chega aqui)
    #[cfg(feature = "atalho-global")]
    let resultado = resultado.plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app, _atalho, ev| {
        if ev.state() == ShortcutState::Pressed {
            atalho_mouse_livre(app);
        }
    }).build());
    let resultado = resultado
        // lembra onde a barra ficou (aberta ou recolhida) para abrir no mesmo lugar da próxima vez
        .on_window_event(|w, ev| {
            if let (WindowEvent::CloseRequested { api, .. }, "camada" | "barra") = (ev, w.label()) {
                api.prevent_close();
                js(w.app_handle(), "barra", "fecharPelaJanela()");
                return;
            }
            if let (WindowEvent::Moved(p), "barra") = (ev, w.label()) {
                let estado = w.state::<Estado>();
                let recolhida = *estado.recolhida.lock().unwrap();
                let dx = if recolhida { deslocamento_do_botao(w.scale_factor().unwrap_or(1.0)) } else { 0 };
                estado.config.lock().unwrap().barra = Some((p.x - dx, p.y));
                estado.config_mudou.store(true, Ordering::Relaxed);
            }
        })
        .setup(|app| {
            #[cfg(feature = "atalho-global")]
            if let Err(e) = app.global_shortcut().register(Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyF)) {
                ATALHO_OCUPADO.store(true, Ordering::SeqCst);
                // outro programa já usa o Ctrl+Alt+F: fica anotado (o botão da barra continua valendo)
                anotar_linha(&app.state::<Estado>().opcoes.dados, &format!("não consegui registrar o Ctrl+Alt+F: {e}"));
            }
            let h = app.handle().clone();
            let tela = app.primary_monitor()?.ok_or("sem monitor")?;
            let escala = tela.scale_factor();
            let (larg, alt) = (tela.size().width as f64 / escala, tela.size().height as f64 / escala);
            let inicio = iniciar_js(&h);
            let (recolhida, salva) = {
                let c = app.state::<Estado>().config.lock().unwrap().clone();
                (c.recolhida, c.barra)
            };
            *app.state::<Estado>().recolhida.lock().unwrap() = recolhida;
            let aberta = barra_na_tela(Some(tela.clone()));
            let tam = if recolhida { (BOTAO, BOTAO) } else { aberta };
            // O WebView2 às vezes falha ao criar a janela (0x80070578, "identificador da janela inválido"), por exemplo
            // com outro programa abrindo e fechando janelas dele ao mesmo tempo. Tenta de novo; se não der, explica em
            // português e fecha sem caixa técnica. O detalhe vai para <dados>\janelas.log.
            let mut falhas: Vec<String> = Vec::new();
            let (_camada, barra) = loop {
                match criar_janelas(app, &inicio, (larg, alt), aberta, tam) {
                    Ok(j) => break j,
                    Err(e) => {
                        for rotulo in ["barra", "camada"] {
                            if let Some(w) = app.get_webview_window(rotulo) { let _ = w.destroy(); }
                        }
                        falhas.push(e);
                        anotar_janelas(&app.state::<Estado>().opcoes.dados, &falhas);
                        if falhas.len() >= 3 {
                            abertura::esconder();
                            if std::env::var_os("GIZ_TESTE_FALHAR_JANELA").is_none() {
                                sistema::avisar_erro("O Giz na Tela não conseguiu abrir a janela dele agora.\n\n\
                                    Espere alguns segundos e abra o Giz na Tela de novo. Se continuar, feche os outros \
                                    programas abertos ou reinicie o computador.");
                            }
                            std::process::exit(1);
                        }
                        std::thread::sleep(Duration::from_millis(800 * falhas.len() as u64));
                    }
                }
            };
            abertura::janelas_prontas();
            // abre na tela da última vez, se ela ainda estiver ligada (o projetor pode ter sido desligado)
            let lembrada = app.state::<Estado>().config.lock().unwrap().tela.clone();
            if let Some(m) = telas_em_ordem(&h).into_iter().skip(1).find(|m| lembrada.is_some() && m.name() == lembrada.as_ref()) {
                let _ = por_na_tela(&h, &m);
            }
            // posição salva: só vale se ainda cair numa tela que existe (o projetor pode ter sido desligado)
            if let Some((x, y)) = salva {
                let dx = if recolhida { deslocamento_do_botao(escala) } else { 0 };
                let existe = app.available_monitors()?.iter().any(|m| {
                    let (mx, my) = (m.position().x, m.position().y);
                    x + dx >= mx && y >= my && x + dx < mx + m.size().width as i32 - 20 && y < my + m.size().height as i32 - 20
                });
                if existe {
                    let (px, py) = dentro_do_monitor(&barra, x + dx, y, tam, escala);
                    barra.set_position(tauri::PhysicalPosition::new(px, py))?;
                }
            }
            barra.show()?;
            // depois do show: ao mostrar, o Tauri refaz o estilo da janela e tiraria a marca do botão
            if let Ok(h) = barra.hwnd() { sistema::botao_na_barra_de_tarefas(h.0 as isize); }
            let _ = barra.set_skip_taskbar(false);   // pede o botão à barra de tarefas (ITaskbarList::AddTab)
            // API local: sempre escutando, mas sem token (Agentes de IA desligados) recusa tudo
            #[cfg(feature = "api")]
            if let Some((ouvinte, porta)) = api::abrir(app.state::<Estado>().opcoes.porta_api) {
                let estado = app.state::<Estado>();
                *estado.porta_api.lock().unwrap() = porta;
                let pasta = estado.opcoes.dados.join("agente");
                let _ = std::fs::create_dir_all(&pasta).and_then(|_| std::fs::write(pasta.join("porta"), porta.to_string()));
                let h2 = h.clone();
                std::thread::spawn(move || api::servir(h2, ouvinte, porta));
            }
            // ajustes gravados no máximo uma vez por segundo (arrastar a barra gera muitos eventos)
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(1));
                if h.state::<Estado>().config_mudou.swap(false, Ordering::Relaxed) {
                    gravar_config(&h);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!());
    // sem console (programa de janela), um erro ao abrir só seria visto assim
    if let Err(e) = resultado {
        sistema::avisar_erro(&format!("O Giz na Tela não conseguiu abrir.\n\n{e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::SEM_REDE;

    // achado 03: o Ctrl+Alt+F conta como atendido só quando a barra chega ao fixar; um pedido antigo atendido não cobre
    // um novo
    // os testes do atalho mexem nos mesmos contadores: um de cada vez
    static ATALHO: std::sync::Mutex<()> = std::sync::Mutex::new(());

    // R4-02 da 4ª auditoria: o socorro em que o Windows recusa soltar o mouse não pode dar "Mouse livre" nem o pedido
    // por atendido; a tecla atrasada continua sem valer, e o próximo Ctrl+Alt+F vale
    #[test]
    fn socorro_recusado_nao_anuncia_mouse_livre() {
        use super::{atalho_sem_resposta, socorrer_atalho, ATALHO_PEDIDO};
        use std::sync::atomic::Ordering;
        let _vez = ATALHO.lock().unwrap_or_else(|e| e.into_inner());
        let p1 = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
        let mut tentou = 0;
        assert_eq!(socorrer_atalho(p1, || { tentou += 1; false }), Some(false), "recusado: o socorro diz que não soltou");
        assert_eq!(tentou, 1);
        assert!(atalho_sem_resposta(p1), "recusado: o pedido não conta como atendido");
        assert!(!super::atalho_pedido_vale(p1), "a tecla atrasada não volta a alternar o modo");
        let p2 = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
        assert!(super::atalho_pedido_vale(p2), "o próximo Ctrl+Alt+F tenta de novo");
        assert_eq!(socorrer_atalho(p2, || true), Some(true), "aceito: Mouse livre");
        assert!(!atalho_sem_resposta(p2), "aceito: atendido");
        // a barra respondeu a tempo: o socorro não faz nada
        let p3 = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
        super::atalho_atendido(p3);
        assert_eq!(socorrer_atalho(p3, || panic!("não devia tentar")), None);
    }

    // R5-02 da 5ª auditoria: o fixar desse mesmo pedido chega depois de um socorro que falhou. Não pode devolver
    // "Mouse livre" (a camada continua escrevendo), nem mexer na janela: a resposta é "vencido", e a barra a ignora
    #[test]
    fn fixar_atrasado_depois_do_socorro_recusado() {
        use super::{resposta_do_fixar, socorrer_atalho, ATALHO_PEDIDO};
        use std::sync::atomic::Ordering;
        let _vez = ATALHO.lock().unwrap_or_else(|e| e.into_inner());
        let p = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
        assert_eq!(socorrer_atalho(p, || false), Some(false), "o socorro falhou");
        assert_eq!(resposta_do_fixar(true, Some(p), || panic!("não deve mexer na janela")), None,
            "pedido vencido: a resposta não diz Mouse livre");
        // o botão (sem pedido) e um Ctrl+Alt+F novo continuam valendo
        assert_eq!(resposta_do_fixar(true, None, || true), Some(true));
        let p2 = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
        assert_eq!(resposta_do_fixar(true, Some(p2), || false), Some(false), "recusado: continua Escrevendo");
        assert_eq!(resposta_do_fixar(true, Some(p2), || true), Some(true));
    }

    #[test]
    fn atalho_sem_resposta_da_barra() {
        use super::{atalho_sem_resposta, ATALHO_PEDIDO};
        let _vez = ATALHO.lock().unwrap_or_else(|e| e.into_inner());
        use std::sync::atomic::Ordering;
        let p1 = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
        assert!(atalho_sem_resposta(p1), "a barra ainda não respondeu");
        // R3-02: só perguntar se vale não dá o pedido por atendido; só a troca de modo feita
        assert!(super::atalho_pedido_vale(p1));
        assert!(atalho_sem_resposta(p1), "a barra perguntou, mas o modo não mudou: o socorro continua armado");
        super::atalho_atendido(p1);   // o que o fixar faz depois de o Windows aceitar a troca
        assert!(!atalho_sem_resposta(p1), "trocou o modo: atendido");
        let p2 = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
        assert!(atalho_sem_resposta(p2), "o pedido novo ainda espera");
        // R2-03: a barra travou e o programa socorreu o p2; quando ela volta, o p2 atrasado não vale
        super::ATALHO_SOCORRIDO.fetch_max(p2, Ordering::SeqCst);
        assert!(!super::atalho_pedido_vale(p2), "pedido já socorrido não volta a alternar o modo");
        let p3 = ATALHO_PEDIDO.fetch_add(1, Ordering::SeqCst) + 1;
        assert!(super::atalho_pedido_vale(p3), "um Ctrl+Alt+F novo, depois, vale");
    }

    // toda função da camada que a barra pede tem de estar na lista do host (na 1.4.2-rc.1 o someTempo ficou de fora e
    // o tempo da tinta que some dava "a camada não tem someTempo"; só o teste com janela pegou)
    #[test]
    fn barra_so_pede_a_camada_o_que_a_lista_deixa() {
        let barra = include_str!("../web/barra.html");
        let mut faltam = Vec::new();
        for pedaco in barra.split("camada('").skip(1) {
            let nome: String = pedaco.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if !nome.is_empty() && !super::DA_CAMADA.contains(&nome.as_str()) { faltam.push(nome); }
        }
        assert!(faltam.is_empty(), "a barra pede à camada funções fora de DA_CAMADA: {faltam:?}");
    }

    // conexões da rc.4 da 1.4.0: o WebView2 ainda falava com a Microsoft; nenhum nome da internet resolve (como no
    // Giz Livre 1.17.0 e no Tarja Livre), e o proxy que não existe continua para o que vier por endereço
    #[test]
    fn webview2_sem_nomes_da_internet() {
        assert!(SEM_REDE.contains("--host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE 127.0.0.1\""));
        assert!(SEM_REDE.contains("--proxy-server=http://127.0.0.1:9"));
        assert!(SEM_REDE.contains("msSmartScreenProtection"));   // o padrão do wry continua
        assert!(!SEM_REDE.contains("  "));
    }
}
