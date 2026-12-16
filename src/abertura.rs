// Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE)
// SPDX-FileCopyrightText: 2026 Heraldo Antunes
// SPDX-License-Identifier: MIT
//
// tela de abertura nativa (padrão dos Programas Livres de 15/12/2026; a medida do clique até a barra deu 2,9 s).
// Aparece no clique, antes do WebView2, numa thread própria: uma janela Win32 pura desenhada com o GDI, sem WebView e
// sem crate nova (a técnica do Giz Livre e do MC Livre; o desenho é do Giz na Tela). Cartão de cantos redondos com o
// ícone, o nome, uma linha de descrição, a versão discreta, a etapa ("Preparando a tinta…", "Abrindo a barra…"), uma
// barra fina que corre sem fim e, ao fundo, riscos de giz inclinados sumindo para a esquerda. Segue o tema claro ou
// escuro do Windows. Não toma o foco nem aparece na barra de tarefas. Some num fade quando as janelas foram criadas e a
// barra pintou (main.rs); se a abertura falhar, some na hora (o aviso em português é o do main.rs).
// As contas do desenho (cores, barra, fade, posição, etapa) são funções puras, testadas sem janela no fim do arquivo.
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub const ETAPA_JANELAS: &str = "Preparando a tinta…";
pub const ETAPA_BARRA: &str = "Abrindo a barra…";
pub const DESCRICAO: &str = "Escreva e desenhe por cima de qualquer programa";
/// Tamanho do cartão em pixels lógicos (96 dpi).
pub const LARGURA: i32 = 460;
pub const ALTURA: i32 = 252;
/// Duração do fade de saída, em ms.
pub const FADE_MS: u32 = 220;
/// Uma volta da barra, em ms.
pub const VOLTA_MS: u32 = 1600;
/// Segurança: a tela nunca fica mais que isto (a janela principal já está por baixo).
pub const LIMITE_MS: u32 = 25_000;

static JANELA: AtomicIsize = AtomicIsize::new(0);
static ESCALA: AtomicU32 = AtomicU32::new(96);
static JANELAS_PRONTAS: AtomicBool = AtomicBool::new(false);
static BARRA_PRONTA: AtomicBool = AtomicBool::new(false);
static SUMIR: AtomicBool = AtomicBool::new(false);
static ESCURO: AtomicBool = AtomicBool::new(false);
static INICIO: OnceLock<Instant> = OnceLock::new();
static FADE: Mutex<Option<Instant>> = Mutex::new(None);

const CLASSE: &str = "GizNaTelaAbertura";
const WM_DESTROY: u32 = 0x0002;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_TIMER: u32 = 0x0113;
const WM_APP_ETAPA: u32 = 0x8001;
const WM_APP_SUMIR: u32 = 0x8002;

// ---------------------------------------------------------------- contas puras (testadas sem janela)

/// Cor em 0x00BBGGRR (COLORREF) a partir de #RRGGBB.
pub const fn rgb(hex: u32) -> u32 { ((hex & 0xFF) << 16) | (hex & 0xFF00) | ((hex >> 16) & 0xFF) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cores { pub fundo: u32, pub borda: u32, pub texto: u32, pub texto2: u32, pub texto3: u32, pub grade: u32,
    pub trilho: u32, pub destaque: u32 }

/// Claro: papel quase branco e o verde do ícone do Giz na Tela. Escuro: superfície #202020 do Windows 11 e um verde
/// mais claro. A `grade` é a cor dos riscos de giz do fundo.
pub fn cores(escuro: bool) -> Cores {
    if escuro {
        Cores { fundo: rgb(0x202020), borda: rgb(0x3a3a3a), texto: rgb(0xf3f3f3), texto2: rgb(0xc5c5c5),
            texto3: rgb(0x9a9a9a), grade: rgb(0x33443a), trilho: rgb(0x333333), destaque: rgb(0x6cc497) }
    } else {
        Cores { fundo: rgb(0xfdfdfb), borda: rgb(0xdcdcd6), texto: rgb(0x1d1d1b), texto2: rgb(0x55554f),
            texto3: rgb(0x6f6f68), grade: rgb(0xd3e5da), trilho: rgb(0xebebe6), destaque: rgb(0x1f6b45) }
    }
}

/// AppsUseLightTheme do registro: 0 é o tema escuro; sem o valor, claro.
pub fn tema_escuro(apps_claros: Option<u32>) -> bool { apps_claros == Some(0) }

/// Mistura duas cores COLORREF: `f` = 0 dá `a`, 1 dá `b`.
pub fn misturar(a: u32, b: u32, f: f64) -> u32 {
    let f = f.clamp(0.0, 1.0);
    let canal = |s: u32| {
        let (x, y) = (((a >> s) & 0xFF) as f64, ((b >> s) & 0xFF) as f64);
        ((x + (y - x) * f).round() as u32) << s
    };
    canal(0) | canal(8) | canal(16)
}

/// Luminância relativa (WCAG) de uma cor COLORREF, para os testes de contraste.
#[cfg(test)]
pub fn luminancia(c: u32) -> f64 {
    let lin = |v: u32| { let s = v as f64 / 255.0; if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) } };
    0.2126 * lin(c & 0xFF) + 0.7152 * lin((c >> 8) & 0xFF) + 0.0722 * lin((c >> 16) & 0xFF)
}
#[cfg(test)]
pub fn contraste(a: u32, b: u32) -> f64 {
    let (x, y) = (luminancia(a), luminancia(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Barra sem fim conhecido: o trecho aceso no instante `t_ms`, de 0 a `largura` (início e fim; vazio quando iguais).
/// O trecho entra pela esquerda, acelera e freia no meio, e sai pela direita, como as barras do Windows 11.
pub fn trecho_da_barra(t_ms: u32, largura: i32) -> (i32, i32) {
    let p = (t_ms % VOLTA_MS) as f64 / VOLTA_MS as f64;
    let suave = if p < 0.5 { 4.0 * p * p * p } else { 1.0 - (-2.0 * p + 2.0).powi(3) / 2.0 };
    let l = largura as f64;
    let trecho = l * 0.38;
    let cabeca = suave * (l + trecho);
    let (e, d) = ((cabeca - trecho).max(0.0), cabeca.min(l));
    (e.round() as i32, d.round().max(e.round()) as i32)
}

/// Opacidade no fade de saída, `t_ms` depois de começar: 255 até 0.
pub fn alfa_do_fade(t_ms: u32) -> u8 {
    if t_ms >= FADE_MS { return 0; }
    let p = t_ms as f64 / FADE_MS as f64;
    (255.0 * (1.0 - p * p)).round() as u8
}

/// A etapa que aparece: as janelas primeiro; com elas criadas, a barra.
pub fn etapa_atual(janelas_prontas: bool) -> &'static str { if janelas_prontas { ETAPA_BARRA } else { ETAPA_JANELAS } }

/// A tela sai quando as duas coisas ficaram prontas (as janelas foram criadas e a barra pintou).
pub fn pode_sumir(janelas_prontas: bool, barra_pronta: bool) -> bool { janelas_prontas && barra_pronta }
/// Passo do temporizador da animação, em ms.
pub const PASSO_MS: u32 = 16;
/// R4-07 da 4ª auditoria: com `ms` desde o clique, já é hora de começar a sumir por causa do limite (sem os sinais)?
pub fn hora_do_limite(ms: u32) -> bool { ms >= LIMITE_MS - FADE_MS - 2 * PASSO_MS }

/// A tela não aparece nas execuções sem tela própria: testes automáticos (que passam `--dados` ou `--porta-api`) e o
/// modo MCP. Instalar, desinstalar, procurar versão e a segunda cópia saem antes de chamar `mostrar` (main.rs).
pub fn sem_tela(args: &[String]) -> bool {
    args.iter().any(|a| matches!(a.as_str(), "--dados" | "--porta-api" | "--capturas" | "--mcp"))
}

/// Canto de cima à esquerda do cartão de `l` x `a`, centrado em (`cx`, `cy`) e inteiro dentro da área de trabalho.
pub fn posicao(area: (i32, i32, i32, i32), centro: Option<(i32, i32)>, l: i32, a: i32) -> (i32, i32) {
    let (e, t, d, b) = area;
    let (cx, cy) = centro.unwrap_or(((e + d) / 2, (t + b) / 2));
    let x = (cx - l / 2).clamp(e, (d - l).max(e));
    let y = (cy - a / 2).clamp(t, (b - a).max(t));
    (x, y)
}

// ---------------------------------------------------------------- a janela (Windows)

#[repr(C)]
struct ClasseJanela { tam: u32, estilo: u32, proc_: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
    extra_classe: i32, extra_janela: i32, instancia: isize, icone: isize, cursor: isize, fundo: isize,
    menu: *const u16, nome: *const u16, icone_pequeno: isize }
#[repr(C)]
struct Mensagem { hwnd: isize, msg: u32, w: usize, l: isize, tempo: u32, x: i32, y: i32, privado: u32 }
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Retangulo { esq: i32, topo: i32, dir: i32, baixo: i32 }
#[repr(C)]
struct Pintura { hdc: isize, apagar: i32, rc: Retangulo, restaurar: i32, incremento: i32, reservado: [u8; 32] }
#[repr(C)]
struct InfoMonitor { tam: u32, monitor: Retangulo, trabalho: Retangulo, flags: u32 }
#[repr(C)]
struct Ponto { x: i32, y: i32 }

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(c: *const ClasseJanela) -> u16;
    fn CreateWindowExW(ex: u32, classe: *const u16, titulo: *const u16, estilo: u32, x: i32, y: i32, l: i32, a: i32,
        pai: isize, menu: isize, inst: isize, p: *const c_void) -> isize;
    fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Mensagem, h: isize, min: u32, max: u32) -> i32;
    fn TranslateMessage(m: *const Mensagem) -> i32;
    fn DispatchMessageW(m: *const Mensagem) -> isize;
    fn PostMessageW(h: isize, m: u32, w: usize, l: isize) -> i32;
    fn DestroyWindow(h: isize) -> i32;
    fn PostQuitMessage(c: i32);
    fn ShowWindow(h: isize, c: i32) -> i32;
    fn UpdateWindow(h: isize) -> i32;
    fn BeginPaint(h: isize, p: *mut Pintura) -> isize;
    fn EndPaint(h: isize, p: *const Pintura) -> i32;
    fn FillRect(hdc: isize, r: *const Retangulo, pincel: isize) -> i32;
    fn DrawTextW(hdc: isize, t: *const u16, n: i32, r: *mut Retangulo, f: u32) -> i32;
    fn SetTimer(h: isize, id: usize, ms: u32, f: *const c_void) -> usize;
    fn KillTimer(h: isize, id: usize) -> i32;
    fn InvalidateRect(h: isize, r: *const Retangulo, apagar: i32) -> i32;
    fn LoadImageW(inst: isize, nome: *const u16, tipo: u32, l: i32, a: i32, f: u32) -> isize;
    fn DrawIconEx(hdc: isize, x: i32, y: i32, icone: isize, l: i32, a: i32, passo: u32, pincel: isize, f: u32) -> i32;
    fn DestroyIcon(i: isize) -> i32;
    fn GetDpiForSystem() -> u32;
    fn MonitorFromPoint(p: Ponto, f: u32) -> isize;
    fn GetMonitorInfoW(m: isize, i: *mut InfoMonitor) -> i32;
    fn GetClientRect(h: isize, r: *mut Retangulo) -> i32;
    fn LoadCursorW(inst: isize, nome: *const u16) -> isize;
    fn GetWindowLongW(h: isize, i: i32) -> i32;
    fn SetWindowLongW(h: isize, i: i32, v: i32) -> i32;
    fn SetLayeredWindowAttributes(h: isize, cor: u32, alfa: u8, f: u32) -> i32;
    fn SetWindowRgn(h: isize, rgn: isize, redesenhar: i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(cor: u32) -> isize;
    fn DeleteObject(o: isize) -> i32;
    fn SelectObject(hdc: isize, o: isize) -> isize;
    fn GetStockObject(i: i32) -> isize;
    fn SetBkMode(hdc: isize, m: i32) -> i32;
    fn SetTextColor(hdc: isize, c: u32) -> u32;
    fn CreateFontW(a: i32, l: i32, esc: i32, ori: i32, peso: i32, it: u32, sub: u32, ris: u32, cs: u32, prec: u32,
        clip: u32, qual: u32, fam: u32, nome: *const u16) -> isize;
    fn CreateCompatibleDC(hdc: isize) -> isize;
    fn CreateCompatibleBitmap(hdc: isize, l: i32, a: i32) -> isize;
    fn BitBlt(d: isize, x: i32, y: i32, l: i32, a: i32, o: isize, ox: i32, oy: i32, op: u32) -> i32;
    fn DeleteDC(hdc: isize) -> i32;
    fn RoundRect(hdc: isize, e: i32, t: i32, d: i32, b: i32, l: i32, a: i32) -> i32;
    fn CreateRoundRectRgn(e: i32, t: i32, d: i32, b: i32, l: i32, a: i32) -> isize;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(nome: *const u16) -> isize;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(chave: isize, sub: *const u16, valor: *const u16, f: u32, tipo: *mut u32, dados: *mut u16,
        tam: *mut u32) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(h: isize, atributo: u32, valor: *const c_void, tam: u32) -> i32;
}
#[link(name = "shcore")]
extern "system" {
    fn GetDpiForMonitor(m: isize, tipo: u32, x: *mut u32, y: *mut u32) -> i32;
}

fn largo(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
fn px(v: i32) -> i32 { v * ESCALA.load(Ordering::Relaxed) as i32 / 96 }
fn ms_desde(i: Instant) -> u32 { i.elapsed().as_millis().min(u32::MAX as u128) as u32 }

/// O tema dos aplicativos no Windows (Configurações → Personalização → Cores).
fn windows_no_escuro() -> bool {
    let mut v: u32 = 1;
    let mut tam = 4u32;
    let r = unsafe { RegGetValueW(0x8000_0001u32 as i32 as isize /* HKEY_CURRENT_USER */,
        largo("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
        largo("AppsUseLightTheme").as_ptr(), 0x10 /* RRF_RT_REG_DWORD */, std::ptr::null_mut(),
        &mut v as *mut u32 as *mut u16, &mut tam) };
    tema_escuro(if r == 0 { Some(v) } else { None })
}

/// Mostra a tela de abertura numa thread própria, centrada em `centro` (o meio de onde a folha vai nascer) ou na tela
/// principal.
pub fn mostrar(centro: Option<(i32, i32)>) {
    let _ = INICIO.set(Instant::now());
    std::thread::spawn(move || unsafe { laco(centro) });
    // R4-07: o teto de 25 s não depende dos pulsos do temporizador da animação
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(LIMITE_MS as u64)); esconder(); });
}

/// A camada e a barra foram criadas: a etapa passa para a barra.
pub fn janelas_prontas() {
    JANELAS_PRONTAS.store(true, Ordering::SeqCst);
    avisar_janela(WM_APP_ETAPA);
    talvez_sumir();
}

/// A barra pintou (a página chamou `abertura_pronta`).
pub fn barra_pronta() {
    BARRA_PRONTA.store(true, Ordering::SeqCst);
    talvez_sumir();
}

fn talvez_sumir() {
    if pode_sumir(JANELAS_PRONTAS.load(Ordering::SeqCst), BARRA_PRONTA.load(Ordering::SeqCst)) { sumir(); }
}

/// Começa o fade de saída. Pode ser chamada de qualquer thread, e mais de uma vez.
pub fn sumir() {
    let primeira = !SUMIR.swap(true, Ordering::SeqCst);
    avisar_janela(WM_APP_SUMIR);
    // R4-07: se os pulsos da animação pararem, a tela fecha mesmo assim logo depois do tempo do fade
    if primeira {
        std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis((FADE_MS + 10 * PASSO_MS) as u64)); esconder(); });
    }
}

/// A abertura falhou: a tela some na hora, sem fade (o aviso em português é o do main.rs).
pub fn esconder() {
    SUMIR.store(true, Ordering::SeqCst);
    let h = JANELA.swap(0, Ordering::SeqCst);
    if h != 0 { unsafe { PostMessageW(h, WM_CLOSE, 0, 0); } }
}

fn avisar_janela(m: u32) {
    let h = JANELA.load(Ordering::SeqCst);
    if h != 0 { unsafe { PostMessageW(h, m, 0, 0); } }
}

unsafe fn laco(centro: Option<(i32, i32)>) {
    let inst = GetModuleHandleW(std::ptr::null());
    ESCURO.store(windows_no_escuro(), Ordering::Relaxed);
    let nome = largo(CLASSE);
    let c = ClasseJanela { tam: std::mem::size_of::<ClasseJanela>() as u32, estilo: 0x0002_0000 /* CS_DROPSHADOW */,
        proc_: processar, extra_classe: 0, extra_janela: 0, instancia: inst, icone: 0,
        cursor: LoadCursorW(0, 32650 as *const u16 /* IDC_APPSTARTING */), fundo: 0, menu: std::ptr::null(),
        nome: nome.as_ptr(), icone_pequeno: 0 };
    RegisterClassExW(&c);
    // a tela mais perto do centro pedido (MONITOR_DEFAULTTONEAREST) ou a principal (MONITOR_DEFAULTTOPRIMARY)
    let (cx, cy) = centro.unwrap_or((0, 0));
    let m = MonitorFromPoint(Ponto { x: cx, y: cy }, if centro.is_some() { 2 } else { 1 });
    let (mut dx, mut dy) = (0u32, 0u32);
    let dpi = if GetDpiForMonitor(m, 0 /* MDT_EFFECTIVE_DPI */, &mut dx, &mut dy) == 0 && dx > 0 { dx } else { GetDpiForSystem() };
    ESCALA.store(dpi.max(96), Ordering::Relaxed);
    let mut info = InfoMonitor { tam: std::mem::size_of::<InfoMonitor>() as u32, monitor: Retangulo::default(), trabalho: Retangulo::default(), flags: 0 };
    let t = if GetMonitorInfoW(m, &mut info) != 0 { info.trabalho } else { Retangulo { esq: 0, topo: 0, dir: 1280, baixo: 800 } };
    let (l, a) = (px(LARGURA), px(ALTURA));
    let (x, y) = posicao((t.esq, t.topo, t.dir, t.baixo), centro, l, a);
    // WS_POPUP; WS_EX_TOPMOST (por cima enquanto a barra carrega), WS_EX_TOOLWINDOW (sem botão na barra de tarefas)
    // e WS_EX_NOACTIVATE (não tira o foco do programa que o professor está usando)
    let h = CreateWindowExW(0x0000_0008 | 0x0000_0080 | 0x0800_0000, nome.as_ptr(), largo("Giz na Tela").as_ptr(), 0x8000_0000,
        x, y, l, a, 0, 0, inst, std::ptr::null());
    if h == 0 { return; }
    // cantos redondos do Windows 11 (DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND) e a borda na cor do tema; no
    // Windows 10 o atributo não existe e o recorte é feito aqui
    let redondo: u32 = 2;
    if DwmSetWindowAttribute(h, 33, &redondo as *const u32 as *const c_void, 4) == 0 {
        let borda = cores(ESCURO.load(Ordering::Relaxed)).borda;
        DwmSetWindowAttribute(h, 34, &borda as *const u32 as *const c_void, 4);
    } else {
        SetWindowRgn(h, CreateRoundRectRgn(0, 0, l + 1, a + 1, px(16), px(16)), 0);
    }
    JANELA.store(h, Ordering::SeqCst);
    if SUMIR.load(Ordering::SeqCst) {
        // a barra ficou pronta antes de a tela nascer: não aparece
        JANELA.store(0, Ordering::SeqCst);
        DestroyWindow(h);
        return;
    }
    ShowWindow(h, 4 /* SW_SHOWNOACTIVATE */);
    UpdateWindow(h);
    // R4-07: sem o temporizador não há animação nem fade; a tela sai na hora e o Giz continua abrindo
    if SetTimer(h, 1, PASSO_MS, std::ptr::null()) == 0 {
        JANELA.store(0, Ordering::SeqCst);
        DestroyWindow(h);
        return;
    }
    let mut msg: Mensagem = std::mem::zeroed();
    while GetMessageW(&mut msg, 0, 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

unsafe extern "system" fn processar(h: isize, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_ERASEBKGND => 1,
        WM_PAINT => { pintar(h); 0 }
        WM_TIMER => {
            let inicio = *INICIO.get_or_init(Instant::now);
            if hora_do_limite(ms_desde(inicio)) { sumir(); }
            let fade = *FADE.lock().unwrap();
            if let Some(f) = fade {
                let alfa = alfa_do_fade(ms_desde(f));
                SetLayeredWindowAttributes(h, 0, alfa, 0x2 /* LWA_ALPHA */);
                if alfa == 0 { PostMessageW(h, WM_CLOSE, 0, 0); return 0; }
            }
            InvalidateRect(h, std::ptr::null(), 0);
            0
        }
        WM_APP_ETAPA => { InvalidateRect(h, std::ptr::null(), 0); 0 }
        WM_APP_SUMIR => {
            let mut f = FADE.lock().unwrap();
            if f.is_none() {
                // GWL_EXSTYLE | WS_EX_LAYERED: só agora, para os cantos redondos do Windows valerem até o fade
                SetWindowLongW(h, -20, GetWindowLongW(h, -20) | 0x0008_0000);
                SetLayeredWindowAttributes(h, 0, 255, 0x2);
                *f = Some(Instant::now());
            }
            0
        }
        WM_CLOSE => { KillTimer(h, 1); let _ = JANELA.compare_exchange(h, 0, Ordering::SeqCst, Ordering::SeqCst); DestroyWindow(h); 0 }
        WM_DESTROY => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe fn retangulo(hdc: isize, r: Retangulo, cor: u32) {
    let p = CreateSolidBrush(cor);
    FillRect(hdc, &r, p);
    DeleteObject(p);
}

unsafe fn pilula(hdc: isize, r: Retangulo, cor: u32) {
    if r.dir <= r.esq { return; }
    let p = CreateSolidBrush(cor);
    let (pa, pp) = (SelectObject(hdc, p), SelectObject(hdc, GetStockObject(8 /* NULL_PEN */)));
    let alt = r.baixo - r.topo;
    RoundRect(hdc, r.esq, r.topo, r.dir + 1, r.baixo + 1, alt, alt);
    SelectObject(hdc, pa);
    SelectObject(hdc, pp);
    DeleteObject(p);
}

unsafe fn texto(hdc: isize, t: &str, r: Retangulo, tam: i32, peso: i32, cor: u32, direita: bool) {
    let f = CreateFontW(-px(tam), 0, 0, 0, peso, 0, 0, 0, 1, 0, 0, 5 /* CLEARTYPE */, 0, largo("Segoe UI").as_ptr());
    let antiga = SelectObject(hdc, f);
    SetTextColor(hdc, cor);
    let mut r = r;
    let w = largo(t);
    // SINGLELINE | VCENTER | END_ELLIPSIS | NOPREFIX (RIGHT para a versão)
    let alinhar = if direita { 0x0000_0002 } else { 0 };
    DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut r, 0x20 | 0x04 | 0x8000 | 0x0800 | alinhar);
    SelectObject(hdc, antiga);
    DeleteObject(f);
}

unsafe fn pintar(h: isize) {
    let mut ps: Pintura = std::mem::zeroed();
    let tela = BeginPaint(h, &mut ps);
    let mut rc = Retangulo::default();
    GetClientRect(h, &mut rc);
    let (l, a) = (rc.dir, rc.baixo);
    let c = cores(ESCURO.load(Ordering::Relaxed));
    // desenha numa imagem e copia de uma vez (sem piscar)
    let dc = CreateCompatibleDC(tela);
    let bmp = CreateCompatibleBitmap(tela, l, a);
    let antiga = SelectObject(dc, bmp);
    retangulo(dc, rc, c.fundo);
    // riscos de giz inclinados, à direita, sumindo para a esquerda (cada risco é uma fileira de pontinhos de 2 px)
    let passo = px(22).max(10);
    let inicio_giz = l * 2 / 5;
    let grosso = px(2).max(2);
    let mut x0 = inicio_giz;
    while x0 < l + a / 2 {
        let mut y = a;
        while y > 0 {
            let x = x0 - (a - y) / 2;
            if x > inicio_giz && x < l {
                let f = (x - inicio_giz) as f64 / (l - inicio_giz) as f64;
                let cor = misturar(c.fundo, c.grade, f * f);
                retangulo(dc, Retangulo { esq: x, topo: y - grosso, dir: x + grosso, baixo: y }, cor);
            }
            y -= grosso;
        }
        x0 += passo;
    }
    SetBkMode(dc, 1 /* TRANSPARENT */);
    // o ícone do programa (recurso 32512 que o Tauri põe no exe), o nome e a descrição
    let lado = px(60);
    let (mx, my) = (px(36), px(44));
    let icone = LoadImageW(GetModuleHandleW(std::ptr::null()), 32512 as *const u16, 1 /* IMAGE_ICON */, lado, lado, 0);
    if icone != 0 { DrawIconEx(dc, mx, my, icone, lado, lado, 0, 0, 3 /* DI_NORMAL */); DestroyIcon(icone); }
    let tx = mx + lado + px(20);
    texto(dc, "Giz na Tela", Retangulo { esq: tx, topo: my - px(2), dir: l - px(28), baixo: my + px(36) }, 30, 600, c.texto, false);
    texto(dc, DESCRICAO, Retangulo { esq: tx, topo: my + px(36), dir: l - px(28), baixo: my + px(60) }, 14, 400, c.texto2, false);
    // embaixo: a etapa à esquerda, a versão discreta à direita e a barra fina
    let base = a - px(38);
    let etapa = etapa_atual(JANELAS_PRONTAS.load(Ordering::SeqCst));
    texto(dc, etapa, Retangulo { esq: mx, topo: base - px(28), dir: l - px(120), baixo: base - px(6) }, 12, 400, c.texto2, false);
    texto(dc, &format!("versão {}", env!("CARGO_PKG_VERSION")),
        Retangulo { esq: l - px(150), topo: base - px(28), dir: l - mx, baixo: base - px(6) }, 11, 400, c.texto3, true);
    let (bx, bl, ba) = (mx, l - 2 * mx, px(3).max(2));
    pilula(dc, Retangulo { esq: bx, topo: base, dir: bx + bl, baixo: base + ba }, c.trilho);
    let (e, d) = trecho_da_barra(ms_desde(*INICIO.get_or_init(Instant::now)), bl);
    pilula(dc, Retangulo { esq: bx + e, topo: base, dir: bx + d, baixo: base + ba }, c.destaque);
    BitBlt(tela, 0, 0, l, a, dc, 0, 0, 0x00CC_0020 /* SRCCOPY */);
    SelectObject(dc, antiga);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(h, &ps);
}

#[cfg(test)]
mod testes {
    // a tela de abertura nasce antes do laço do Tauri: a escala por tela tem de vir do manifesto (gestão, 15/12/2026)
    #[test]
    fn manifesto_com_escala_por_tela_e_so_ascii() {
        let m = include_str!("../giznatela.manifest");
        assert!(m.is_ascii(), "um acento no manifesto impede o exe de abrir (erro 14001)");
        for k in ["PerMonitorV2", "true/pm", "Microsoft.Windows.Common-Controls", "version=\"6.0.0.0\"", "level=\"asInvoker\"",
                  "{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"] {
            assert!(m.contains(k), "falta no manifesto: {k}");
        }
    }

    // R4-07 da 4ª auditoria: sem os sinais, o fade (e um passo do temporizador de folga) termina dentro dos 25 s
    #[test]
    fn limite_inclui_o_fade() {
        use super::*;
        let comeca = (0..=LIMITE_MS).step_by(PASSO_MS as usize).find(|&t| hora_do_limite(t)).expect("começa a sumir");
        assert!(comeca + FADE_MS + PASSO_MS <= LIMITE_MS, "começa aos {comeca} ms e só some aos {} ms", comeca + FADE_MS + PASSO_MS);
        assert!(!hora_do_limite(1000), "não some cedo");
    }

    use super::*;

    #[test]
    fn cor_no_formato_do_windows() {
        assert_eq!(rgb(0x2e5e48), 0x00485e2e);
        assert_eq!(misturar(rgb(0x000000), rgb(0xffffff), 0.0), 0);
        assert_eq!(misturar(rgb(0x000000), rgb(0xffffff), 1.0), 0x00ffffff);
        assert_eq!(misturar(rgb(0x000000), rgb(0xffffff), 2.0), 0x00ffffff);
    }

    #[test]
    fn tema_segue_o_windows() {
        assert!(tema_escuro(Some(0)));
        assert!(!tema_escuro(Some(1)));
        assert!(!tema_escuro(None));
        assert_ne!(cores(true), cores(false));
    }

    #[test]
    fn texto_legivel_nos_dois_temas() {
        for escuro in [false, true] {
            let c = cores(escuro);
            assert!(contraste(c.texto, c.fundo) >= 7.0, "nome, tema escuro={escuro}");
            assert!(contraste(c.texto2, c.fundo) >= 4.5, "etapa, tema escuro={escuro}");
            assert!(contraste(c.texto3, c.fundo) >= 4.5, "versão, tema escuro={escuro}");
            assert!(contraste(c.destaque, c.trilho) >= 3.0, "barra, tema escuro={escuro}");
            // os riscos de giz são enfeite: ficam perto do fundo
            assert!(contraste(c.grade, c.fundo) < 1.6, "grade, tema escuro={escuro}");
        }
        // a cor de destaque no claro é o verde do ícone (scripts/gerar_icone.py: 31, 107, 69)
        assert_eq!(cores(false).destaque, rgb(0x1f6b45));
    }

    #[test]
    fn barra_anda_dentro_do_trilho() {
        let l = 400;
        let mut vistos = std::collections::BTreeSet::new();
        for t in (0..VOLTA_MS * 2).step_by(16) {
            let (e, d) = trecho_da_barra(t, l);
            assert!(0 <= e && e <= d && d <= l, "t={t}: {e}..{d}");
            vistos.insert(e);
        }
        assert!(vistos.len() > 30, "a barra precisa andar");
        // começa e termina a volta fora do trilho (vazia) e passa cheia pelo meio
        let (e0, d0) = trecho_da_barra(0, l);
        assert_eq!(e0, d0);
        let (e, d) = trecho_da_barra(VOLTA_MS / 2, l);
        assert!(d - e > l / 4);
        assert_eq!(trecho_da_barra(123, l), trecho_da_barra(123 + VOLTA_MS, l));
    }

    #[test]
    fn fade_vai_de_inteiro_a_nada() {
        assert_eq!(alfa_do_fade(0), 255);
        assert!(alfa_do_fade(FADE_MS / 2) < 255 && alfa_do_fade(FADE_MS / 2) > 0);
        assert_eq!(alfa_do_fade(FADE_MS), 0);
        assert_eq!(alfa_do_fade(10_000), 0);
        let mut antes = 255;
        for t in 0..=FADE_MS { let a = alfa_do_fade(t); assert!(a <= antes); antes = a; }
        assert!(FADE_MS <= 300, "fade curto");
    }

    #[test]
    fn etapas_e_quando_sumir() {
        assert_eq!(etapa_atual(false), "Preparando a tinta…");
        assert_eq!(etapa_atual(true), "Abrindo a barra…");
        assert!(!pode_sumir(false, true));
        assert!(!pode_sumir(true, false));
        assert!(pode_sumir(true, true));
    }

    #[test]
    fn cartao_centrado_e_dentro_da_tela() {
        let area = (0, 0, 1920, 1040);
        assert_eq!(posicao(area, None, 460, 252), (730, 394));
        assert_eq!(posicao(area, Some((100, 100)), 460, 252), (0, 0));
        assert_eq!(posicao(area, Some((1900, 1030)), 460, 252), (1460, 788));
        // segunda tela à esquerda, coordenadas negativas
        assert_eq!(posicao((-1280, 0, 0, 1000), None, 460, 252), (-870, 374));
    }

    #[test]
    fn nao_aparece_nos_testes_nem_no_mcp() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(!sem_tela(&a(&["GizNaTela.exe"])), "clique comum: aparece");
        assert!(!sem_tela(&a(&["GizNaTela.exe", "--depois-de-atualizar"])));
        for teste in ["--dados", "--porta-api", "--capturas", "--mcp"] {
            assert!(sem_tela(&a(&["GizNaTela.exe", teste, "x"])), "{teste}: não aparece");
        }
    }

    #[test]
    fn cabe_em_1280x720_na_escala_150() {
        // o cartão em pixels físicos a 150% (144 dpi) cabe numa tela de 1280 x 720
        let (l, a) = (LARGURA * 144 / 96, ALTURA * 144 / 96);
        assert!(l <= 1280 && a <= 720, "{l} x {a}");
        assert_eq!(posicao((0, 0, 1280, 680), None, l, a), ((1280 - l) / 2, (680 - a) / 2));
    }

    #[test]
    fn textos_em_portugues_sem_travessao() {
        for t in [ETAPA_JANELAS, ETAPA_BARRA, DESCRICAO] {
            assert!(!t.contains('—') && !t.contains('–'), "travessão em {t}");
            assert!(!t.contains("  "), "espaço duplo em {t}");
        }
        assert!(ETAPA_JANELAS.ends_with('…') && ETAPA_BARRA.ends_with('…'));
    }
}
