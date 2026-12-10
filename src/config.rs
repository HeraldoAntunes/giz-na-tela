// Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Opções da linha de comando e ajustes guardados
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const PORTA_API: u16 = 8833;
pub const PORTA_GIZ: u16 = 8765;

// --dados e --capturas servem à versão portátil e aos testes (pastas temporárias, nunca as do professor);
// --porta-giz e --conexao-giz apontam para um Giz Livre de desenvolvimento (o do professor nunca é usado nem aberto)
pub struct Opcoes {
    pub dados: PathBuf,
    pub capturas: Option<PathBuf>,
    pub porta_api: u16,
    pub porta_giz: Option<u16>,
    pub conexao_giz: Option<PathBuf>,
    pub mcp: bool,
}

fn pasta_do_programa() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

impl Opcoes {
    pub fn da_linha_de_comando() -> Opcoes {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let valor = |nome: &str| args.iter().position(|a| a == nome).and_then(|i| args.get(i + 1)).cloned();
        let porta = |nome: &str| valor(nome).and_then(|v| v.parse::<u16>().ok());
        Opcoes {
            dados: valor("--dados").map(PathBuf::from).unwrap_or_else(pasta_de_dados_padrao),
            capturas: valor("--capturas").map(PathBuf::from),
            porta_api: porta("--porta-api").unwrap_or(PORTA_API),
            porta_giz: porta("--porta-giz"),
            conexao_giz: valor("--conexao-giz").map(PathBuf::from),
            mcp: args.iter().any(|a| a == "--mcp"),
        }
    }
}

// versão portátil (portatil.txt ao lado do programa): tudo na pasta "dados" junto do programa, para o pen drive;
// instalada: %APPDATA%\Giz na Tela, que só a conta do professor lê
pub fn pasta_de_dados_padrao() -> PathBuf {
    if let Some(p) = pasta_do_programa() {
        if p.join("portatil.txt").exists() {
            return p.join("dados");
        }
    }
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Giz na Tela")
}

pub const NIVEIS: [&str; 3] = ["desligado", "ler", "agir"];

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    // posição da barra ABERTA (px físicos); recolhida, o botão fica à direita de onde a barra estava
    pub barra: Option<(i32, i32)>,
    pub recolhida: bool,
    // agentes de IA pela API local e pelo MCP: desligado, ler (só consultar) ou agir
    pub agentes: String,
    pub caneta_vista: bool,
    pub dicas_ink: u32,
    // escolhas da barra que voltam ao abrir (cor, espessura, tipos de seta e de cota, cores das bolinhas)
    pub preferencias: serde_json::Value,
    // nome da tela (monitor) onde a camada ficou, para abrir de novo nela se ainda estiver ligada (o projetor)
    pub tela: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config { barra: None, recolhida: false, agentes: "desligado".into(), caneta_vista: false, dicas_ink: 0,
            preferencias: serde_json::Value::Null, tela: None }
    }
}

static GRAVANDO: std::sync::Mutex<()> = std::sync::Mutex::new(());
// Fechando: o `fim` já gravou os ajustes. Daqui em diante nenhuma gravação começa (a periódica, de 1 em 1 s, gravava
// 30 ms antes da saída e a saída podia cortá-la no meio, deixando o config.json.tmp). Quem chama não espera a trava:
// a janela principal nunca fica presa numa gravação enquanto o programa sai.
static SAINDO: AtomicBool = AtomicBool::new(false);

pub fn marcar_saida() { SAINDO.store(true, Ordering::SeqCst); }
// a saída e o vigia pegam esta trava: uma gravação em curso termina antes de o processo acabar
pub fn trava_de_gravacao() -> std::sync::MutexGuard<'static, ()> { GRAVANDO.lock().unwrap_or_else(|e| e.into_inner()) }

fn ler_arquivo(caminho: &Path) -> Option<Config> {
    std::fs::read_to_string(caminho).ok().and_then(|t| serde_json::from_str::<Config>(&t).ok())
}

impl Config {
    // config.json legível: vale ele, e um config.json.tmp que sobrou de uma gravação cortada sai. Estragado: o .tmp, se
    // for válido (é a gravação mais nova), e senão o .bak.
    pub fn ler(dados: &Path) -> Config {
        let tmp = dados.join("config.json.tmp");
        let mut c = match ler_arquivo(&dados.join("config.json")) {
            Some(c) => { let _ = std::fs::remove_file(&tmp); c }
            None => ler_arquivo(&tmp).or_else(|| ler_arquivo(&dados.join("config.json.bak"))).unwrap_or_default(),
        };
        if !NIVEIS.contains(&c.agentes.as_str()) {
            c.agentes = "desligado".into();
        }
        c
    }
    // grava num arquivo ao lado e troca: um desligamento no meio não deixa o arquivo pela metade
    // (uma gravação por vez; a versão anterior fica em config.json.bak, lida se a principal estragar). O principal só
    // vira .bak se for legível: estragado, ele apagaria o último .bak bom
    pub fn gravar(&self, dados: &Path) -> std::io::Result<()> {
        self.gravar_com(dados, &SAINDO, Duration::from_millis(100))
    }
    fn gravar_com(&self, dados: &Path, saindo: &AtomicBool, pausa: Duration) -> std::io::Result<()> {
        if saindo.load(Ordering::SeqCst) { return Ok(()); }
        let _vez = GRAVANDO.lock().unwrap_or_else(|e| e.into_inner());
        if saindo.load(Ordering::SeqCst) { return Ok(()); }
        std::fs::create_dir_all(dados)?;
        let (tmp, arq) = (dados.join("config.json.tmp"), dados.join("config.json"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default())?;
        if ler_arquivo(&arq).is_some() { let _ = std::fs::copy(&arq, dados.join("config.json.bak")); }
        // o config.json pode estar preso por um instante (antivírus, indexador): 5 tentativas, a cada 100 ms. Se não
        // der, o erro volta para quem chamou anotar no janelas.log; o .tmp fica e vale na próxima abertura
        let mut erro = None;
        for i in 0..5 {
            if i > 0 { std::thread::sleep(pausa); }
            match std::fs::rename(&tmp, &arq) {
                Ok(()) => return Ok(()),
                Err(e) => erro = Some(e),
            }
        }
        Err(erro.unwrap())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    // o principal estragou e o .bak salvou os ajustes; gravar depois não pode copiar o estragado sobre o .bak, senão a
    // segunda queda perde tudo (GNT-X05, auditoria de 30/10/2026)
    #[test]
    fn backup_bom_nao_e_trocado_pelo_principal_estragado() {
        let _guarda = crate::sistema::PastaDeTeste::nova("giz-config");
        let pasta = _guarda.0.clone();
        std::fs::create_dir_all(&pasta).unwrap();
        let bom = Config { barra: Some((111, 222)), ..Config::default() };
        std::fs::write(pasta.join("config.json.bak"), serde_json::to_vec(&bom).unwrap()).unwrap();
        std::fs::write(pasta.join("config.json"), b"{invalid interrupted data").unwrap();
        let c = Config::ler(&pasta);
        assert_eq!(c.barra, Some((111, 222)), "recuperou do .bak");
        c.gravar(&pasta).unwrap();
        std::fs::write(pasta.join("config.json"), b"{outra queda").unwrap();
        assert_eq!(Config::ler(&pasta).barra, Some((111, 222)), "o .bak continua bom depois de gravar");
    }

    // T1 (10/12/2026): fechando, nenhuma gravação começa e nenhum .tmp é criado
    #[test]
    fn saindo_nao_grava_nem_cria_tmp() {
        let g = crate::sistema::PastaDeTeste::nova("giz-config-saindo");
        let pasta = g.0.clone();
        std::fs::create_dir_all(&pasta).unwrap();
        let saindo = AtomicBool::new(true);
        Config { barra: Some((5, 6)), ..Config::default() }.gravar_com(&pasta, &saindo, Duration::ZERO).unwrap();
        assert!(!pasta.join("config.json.tmp").exists() && !pasta.join("config.json").exists());
        saindo.store(false, Ordering::SeqCst);
        Config { barra: Some((5, 6)), ..Config::default() }.gravar_com(&pasta, &saindo, Duration::ZERO).unwrap();
        assert_eq!(Config::ler(&pasta).barra, Some((5, 6)));
        assert!(!pasta.join("config.json.tmp").exists());
    }

    // o .tmp que sobrou de uma gravação cortada: sai se o principal está bom; vale se o principal estragou
    #[test]
    fn tmp_que_sobrou() {
        let g = crate::sistema::PastaDeTeste::nova("giz-config-tmp");
        let pasta = g.0.clone();
        std::fs::create_dir_all(&pasta).unwrap();
        let json = |x: i32| serde_json::to_vec(&Config { barra: Some((x, x)), ..Config::default() }).unwrap();
        std::fs::write(pasta.join("config.json"), json(1)).unwrap();
        std::fs::write(pasta.join("config.json.tmp"), json(2)).unwrap();
        assert_eq!(Config::ler(&pasta).barra, Some((1, 1)), "principal legível vale");
        assert!(!pasta.join("config.json.tmp").exists(), "e o .tmp que sobrou sai");
        std::fs::write(pasta.join("config.json"), b"{estragado").unwrap();
        std::fs::write(pasta.join("config.json.tmp"), json(2)).unwrap();
        std::fs::write(pasta.join("config.json.bak"), json(3)).unwrap();
        assert_eq!(Config::ler(&pasta).barra, Some((2, 2)), "principal estragado: o .tmp válido vale");
        assert!(pasta.join("config.json.tmp").exists(), "e fica até a próxima gravação");
        std::fs::write(pasta.join("config.json.tmp"), b"{cortado").unwrap();
        assert_eq!(Config::ler(&pasta).barra, Some((3, 3)), "os dois estragados: o .bak");
    }

    // o config.json preso por outro programa (sem compartilhar): 5 tentativas; solto no meio, grava; preso o tempo
    // todo, devolve o erro (para o janelas.log) e o .tmp fica com os ajustes novos
    #[test]
    fn gravacao_com_o_arquivo_preso() {
        use std::os::windows::fs::OpenOptionsExt;
        let g = crate::sistema::PastaDeTeste::nova("giz-config-preso");
        let pasta = g.0.clone();
        std::fs::create_dir_all(&pasta).unwrap();
        let nao = AtomicBool::new(false);
        Config { barra: Some((1, 1)), ..Config::default() }.gravar_com(&pasta, &nao, Duration::ZERO).unwrap();
        let prender = || std::fs::OpenOptions::new().read(true).share_mode(0).open(pasta.join("config.json")).unwrap();
        // solto depois de ~150 ms: a 3ª tentativa passa
        let preso = prender();
        let solta = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(150)); drop(preso); });
        Config { barra: Some((2, 2)), ..Config::default() }.gravar_com(&pasta, &nao, Duration::from_millis(100)).unwrap();
        solta.join().unwrap();
        assert_eq!(Config::ler(&pasta).barra, Some((2, 2)), "gravou depois de soltar");
        // preso o tempo todo: erro, e o .tmp guarda os ajustes novos
        let preso = prender();
        let t = std::time::Instant::now();
        let r = Config { barra: Some((3, 3)), ..Config::default() }.gravar_com(&pasta, &nao, Duration::from_millis(100));
        assert!(r.is_err(), "o erro volta para quem chamou");
        assert!(t.elapsed() >= Duration::from_millis(400), "tentou 5 vezes ({:?})", t.elapsed());
        drop(preso);
        assert_eq!(ler_arquivo(&pasta.join("config.json.tmp")).and_then(|c| c.barra), Some((3, 3)));
        std::fs::write(pasta.join("config.json"), b"{estragado").unwrap();
        assert_eq!(Config::ler(&pasta).barra, Some((3, 3)), "a próxima abertura usa o .tmp");
    }
}
