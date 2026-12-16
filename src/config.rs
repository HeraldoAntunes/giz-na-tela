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
    // guardar em Documentos a cópia da captura mandada ao Giz Livre (desligado: só fica cópia se o envio falhar)
    pub guardar_copia: bool,
    // R4-01 da 4ª auditoria: o que a abertura fez com uma restrição pendente, para o janelas.log (não vai ao arquivo)
    #[serde(skip)]
    pub ao_abrir: Option<String>,
    // a restrição aplicada na abertura não chegou ao config.json: a gravação periódica tenta de novo
    #[serde(skip)]
    pub regravar: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { barra: None, recolhida: false, agentes: "desligado".into(), caneta_vista: false, dicas_ink: 0,
            preferencias: serde_json::Value::Null, tela: None, guardar_copia: false,
            ao_abrir: None, regravar: false }
    }
}

static GRAVANDO: std::sync::Mutex<()> = std::sync::Mutex::new(());
// Fechando: o `fim` já gravou os ajustes. Daqui em diante nenhuma gravação começa (a periódica, de 1 em 1 s, gravava
// 30 ms antes da saída e a saída podia cortá-la no meio, deixando o config.json.tmp). Quem chama não espera a trava:
// a janela principal nunca fica presa numa gravação enquanto o programa sai.
static SAINDO: AtomicBool = AtomicBool::new(false);

pub fn saindo() -> bool { SAINDO.load(Ordering::SeqCst) }
// a saída e o vigia pegam esta trava: uma gravação em curso termina antes de o processo acabar
pub fn trava_de_gravacao() -> std::sync::MutexGuard<'static, ()> { GRAVANDO.lock().unwrap_or_else(|e| e.into_inner()) }

// desligado < ler < agir; um nível desconhecido conta como desligado
fn mais_restrito<'a>(a: &'a str, b: &'a str) -> &'a str {
    let n = |x: &str| NIVEIS.iter().position(|v| *v == x).unwrap_or(0);
    if n(a) <= n(b) { a } else { b }
}

fn ler_arquivo(caminho: &Path) -> Option<Config> {
    match ler_com_motivo(caminho) { Lido::Bom(c) => Some(c), _ => None }
}
// R4-01 da 4ª auditoria: arquivo que não existe é diferente de arquivo que existe e não deu para ler (preso por outro
// programa, sem permissão ou cortado no meio)
enum Lido { Ausente, Ilegivel(String), Bom(Config) }
fn ler_com_motivo(caminho: &Path) -> Lido {
    match std::fs::read_to_string(caminho) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Lido::Ausente,
        Err(e) => Lido::Ilegivel(e.to_string()),
        Ok(t) => serde_json::from_str::<Config>(&t).map(Lido::Bom).unwrap_or_else(|e| Lido::Ilegivel(e.to_string())),
    }
}

impl Config {
    // config.json legível: vale ele, e um config.json.tmp que sobrou de uma gravação cortada sai. Estragado: o .tmp, se
    // for válido (é a gravação mais nova), e senão o .bak. Recuperado de um dos dois, os agentes de IA voltam desligados:
    // a cópia pode ser de antes de o professor desligar (achado 01 da auditoria da 1.4.2); ele religa na ajuda.
    pub fn ler(dados: &Path) -> Config {
        let tmp = dados.join("config.json.tmp");
        let c = match ler_arquivo(&dados.join("config.json")) {
            Some(mut c) => {
                // R2-01 da 2ª auditoria: um .tmp válido que sobrou é uma gravação que não chegou ao principal; se ela
                // desligava os agentes ou a cópia das capturas, o desligamento vale (vence o mais restrito)
                match ler_com_motivo(&tmp) {
                    Lido::Bom(t) => {
                        let (agentes, copia) = (mais_restrito(&c.agentes, &t.agentes).to_string(), c.guardar_copia && t.guardar_copia);
                        if agentes != c.agentes || copia != c.guardar_copia {
                            // R3-01 da 3ª auditoria: a restrição só sai do .tmp quando chegar ao principal; se a
                            // gravação falhar de novo, o .tmp (já com a restrição) fica para a próxima abertura
                            c.agentes = agentes;
                            c.guardar_copia = copia;
                            c.regravar = c.gravar(dados).is_err();
                            return c.validado();
                        }
                    }
                    // R4-01 da 4ª auditoria: há um .tmp, mas não deu para ler (preso, sem permissão ou cortado). Ele
                    // pode ser um desligamento que não chegou ao principal: os agentes e a cópia ficam desligados, o
                    // .tmp não é apagado, e a gravação (já desligada) substitui os dois. Só o professor religa
                    Lido::Ilegivel(motivo) => {
                        c.agentes = "desligado".into();
                        c.guardar_copia = false;
                        c.regravar = c.gravar(dados).is_err();
                        c.ao_abrir = Some(format!("havia um config.json.tmp que não deu para ler ({motivo}): agentes de IA \
                            e cópia das capturas desligados por segurança{}", if c.regravar { "; a gravação tenta de novo" } else { "" }));
                        return c.validado();
                    }
                    Lido::Ausente => {}
                }
                let _ = std::fs::remove_file(&tmp);
                c
            }
            None => {
                let mut c = ler_arquivo(&tmp).or_else(|| ler_arquivo(&dados.join("config.json.bak"))).unwrap_or_default();
                // recuperado: o que dá acesso à tela ou guarda imagens volta desligado (achados 01 e R2-04)
                c.agentes = "desligado".into();
                c.guardar_copia = false;
                c
            }
        };
        c.validado()
    }
    fn validado(mut self) -> Config {
        if !NIVEIS.contains(&self.agentes.as_str()) {
            self.agentes = "desligado".into();
        }
        self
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
        self.gravar_na_vez(dados, pausa)
    }
    // quem chama já tem a vez (GRAVANDO)
    fn gravar_na_vez(&self, dados: &Path, pausa: Duration) -> std::io::Result<()> {
        std::fs::create_dir_all(dados)?;
        let (tmp, arq) = (dados.join("config.json.tmp"), dados.join("config.json"));
        // R4-06: o registro distingue não criar o .tmp (aí nada novo ficou guardado) de não trocar o principal
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default())
            .map_err(|e| std::io::Error::new(e.kind(), format!("não criou o config.json.tmp: {e}")))?;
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
        let e = erro.unwrap();
        Err(std::io::Error::new(e.kind(), format!("o config.json.tmp ficou com os ajustes novos, mas não substituiu o config.json: {e}")))
    }
}

/// R5-01 da 5ª auditoria: grava o estado de AGORA dos ajustes do programa. A cópia é tirada já com a vez de gravar
/// (GRAVANDO): as gravações saem uma de cada vez, e uma que começou antes não escreve depois uma cópia vencida; a
/// última a gravar leva sempre a vontade mais nova do professor.
pub fn gravar_atual(cfg: &std::sync::Mutex<Config>, dados: &Path) -> std::io::Result<()> {
    gravar_atual_com(cfg, dados, &SAINDO, Duration::from_millis(100), || {})
}
fn gravar_atual_com(cfg: &std::sync::Mutex<Config>, dados: &Path, saindo: &AtomicBool, pausa: Duration,
                    na_vez: impl FnOnce()) -> std::io::Result<()> {
    if saindo.load(Ordering::SeqCst) { return Ok(()); }
    let _vez = GRAVANDO.lock().unwrap_or_else(|e| e.into_inner());
    if saindo.load(Ordering::SeqCst) { return Ok(()); }
    // a cópia é tirada com a vez: nenhuma outra gravação termina entre a cópia e a escrita. A trava dos ajustes fica
    // só o tempo de copiar (a interface não espera as tentativas do arquivo)
    let c = cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
    na_vez();
    c.gravar_na_vez(dados, pausa)
}

/// R6-01 da 6ª auditoria: o resultado de uma escolha do professor (agentes, cópia das capturas)
#[derive(Debug)]
pub enum Mudanca {
    /// aceita e gravada no config.json
    Gravada,
    /// aceita (vale agora), mas o arquivo não deixou gravar; a gravação periódica e a da saída tentam de novo
    NaoGravou(std::io::Error),
    /// chegou depois de a saída começar: recusada, nada mudou
    Tarde,
}
/// Muda os ajustes e grava, com a vez de gravar: ou a mudança entra antes da gravação da saída (e vai junto com ela),
/// ou chega depois e é recusada. Nunca "aceita" sem chegar ao disco.
pub fn mudar_e_gravar(cfg: &std::sync::Mutex<Config>, dados: &Path, f: impl FnOnce(&mut Config)) -> Mudanca {
    mudar_e_gravar_com(cfg, dados, &SAINDO, Duration::from_millis(100), f)
}
fn mudar_e_gravar_com(cfg: &std::sync::Mutex<Config>, dados: &Path, saindo: &AtomicBool, pausa: Duration,
                      f: impl FnOnce(&mut Config)) -> Mudanca {
    let _vez = GRAVANDO.lock().unwrap_or_else(|e| e.into_inner());
    // a porta fecha junto com a gravação da saída (gravar_e_sair, com a mesma vez): daqui não passa nada sem gravar
    if saindo.load(Ordering::SeqCst) { return Mudanca::Tarde; }
    let c = { let mut c = cfg.lock().unwrap_or_else(|e| e.into_inner()); f(&mut c); c.clone() };
    match c.gravar_na_vez(dados, pausa) { Ok(()) => Mudanca::Gravada, Err(e) => Mudanca::NaoGravou(e) }
}
/// A gravação da saída: grava o estado de agora e fecha a porta para novas mudanças (o `fim`)
pub fn gravar_e_sair(cfg: &std::sync::Mutex<Config>, dados: &Path) -> std::io::Result<()> {
    gravar_e_sair_com(cfg, dados, &SAINDO, Duration::from_millis(100))
}
fn gravar_e_sair_com(cfg: &std::sync::Mutex<Config>, dados: &Path, saindo: &AtomicBool, pausa: Duration) -> std::io::Result<()> {
    let _vez = GRAVANDO.lock().unwrap_or_else(|e| e.into_inner());
    // fecha a porta antes de soltar a vez: uma mudança aceita antes está nesta cópia; uma que vier depois é recusada
    let ja_saindo = saindo.swap(true, Ordering::SeqCst);
    if ja_saindo { return Ok(()); }
    let c = cfg.lock().unwrap_or_else(|e| e.into_inner()).clone();
    c.gravar_na_vez(dados, pausa)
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

    // R2-01 e R2-04 da 2ª auditoria: o desligamento que ficou só no .tmp (o principal estava preso) vale na abertura
    // seguinte; recuperado do .bak, a cópia das capturas volta desligada
    #[test]
    fn desligar_que_nao_chegou_ao_principal_vale() {
        let g = crate::sistema::PastaDeTeste::nova("giz-config-r201");
        let pasta = g.0.clone();
        std::fs::create_dir_all(&pasta).unwrap();
        let ligado = Config { agentes: "ler".into(), guardar_copia: true, barra: Some((7, 7)), ..Config::default() };
        std::fs::write(pasta.join("config.json"), serde_json::to_vec(&ligado).unwrap()).unwrap();
        let desligado = Config { agentes: "desligado".into(), guardar_copia: false, ..ligado.clone() };
        std::fs::write(pasta.join("config.json.tmp"), serde_json::to_vec(&desligado).unwrap()).unwrap();
        let c = Config::ler(&pasta);
        assert_eq!(c.agentes, "desligado", "o desligar do .tmp vence");
        assert!(!c.guardar_copia, "e a cópia também fica desligada");
        assert_eq!(c.barra, Some((7, 7)));
        // o contrário não: um .tmp que liga não passa por cima do principal desligado
        std::fs::write(pasta.join("config.json"), serde_json::to_vec(&desligado).unwrap()).unwrap();
        std::fs::write(pasta.join("config.json.tmp"), serde_json::to_vec(&ligado).unwrap()).unwrap();
        let c = Config::ler(&pasta);
        assert!(c.agentes == "desligado" && !c.guardar_copia);
        // recuperado do .bak que guardava imagens: volta sem guardar
        std::fs::write(pasta.join("config.json.bak"), serde_json::to_vec(&ligado).unwrap()).unwrap();
        std::fs::write(pasta.join("config.json"), b"{cortado").unwrap();
        assert!(!Config::ler(&pasta).guardar_copia);
    }

    // R3-01 da 3ª auditoria: a restrição que veio do .tmp não pode sumir numa segunda abertura sem gravação no meio,
    // nem quando o principal continua preso na primeira (o .tmp fica até o principal receber a restrição)
    #[test]
    fn segunda_abertura_mantem_o_desligamento() {
        use std::os::windows::fs::OpenOptionsExt;
        let g = crate::sistema::PastaDeTeste::nova("giz-config-r301");
        let pasta = g.0.clone();
        std::fs::create_dir_all(&pasta).unwrap();
        let ligado = Config { agentes: "agir".into(), guardar_copia: true, ..Config::default() };
        let menos = Config { agentes: "ler".into(), guardar_copia: false, ..Config::default() };
        let principal = pasta.join("config.json");
        // 1) leitura normal: a primeira abertura aplica e a segunda (sem gravação no meio) continua restrita
        std::fs::write(&principal, serde_json::to_vec(&ligado).unwrap()).unwrap();
        std::fs::write(pasta.join("config.json.tmp"), serde_json::to_vec(&menos).unwrap()).unwrap();
        let a = Config::ler(&pasta);
        assert!(a.agentes == "ler" && !a.guardar_copia, "primeira abertura: reduziu de agir para ler");
        let b = Config::ler(&pasta);
        assert!(b.agentes == "ler" && !b.guardar_copia, "segunda abertura sem gravar: continua ler e sem cópia");
        // 2) o principal preso durante a primeira abertura: o .tmp não pode ser consumido
        std::fs::write(&principal, serde_json::to_vec(&ligado).unwrap()).unwrap();
        std::fs::write(pasta.join("config.json.tmp"), serde_json::to_vec(&menos).unwrap()).unwrap();
        {
            let _preso = std::fs::OpenOptions::new().read(true).share_mode(1).open(&principal).unwrap();   // só leitura
            let a = Config::ler(&pasta);
            assert!(a.agentes == "ler" && !a.guardar_copia);
        }
        let b = Config::ler(&pasta);
        assert!(b.agentes == "ler" && !b.guardar_copia, "depois de soltar o principal, a restrição continua");
    }

    // R4-01 da 4ª auditoria: o desligamento ficou só no .tmp (principal preso) e, na abertura seguinte, o .tmp é que está
    // preso. Não pode voltar a permissão antiga, nem depois de soltar, gravar e abrir mais duas vezes
    #[test]
    fn tmp_ilegivel_nao_devolve_a_permissao() {
        use std::os::windows::fs::OpenOptionsExt;
        let g = crate::sistema::PastaDeTeste::nova("giz-config-r401");
        let pasta = g.0.clone();
        std::fs::create_dir_all(&pasta).unwrap();
        let nao = AtomicBool::new(false);
        let (principal, tmp) = (pasta.join("config.json"), pasta.join("config.json.tmp"));
        for compartilhar in [0u32, 4] {   // 0: ninguém mais abre; 4 (FILE_SHARE_DELETE): dá para apagar, não para ler
            let _ = std::fs::remove_file(&tmp);
            let ligado = Config { agentes: "ler".into(), guardar_copia: true, barra: Some((9, 9)), ..Config::default() };
            ligado.gravar_com(&pasta, &nao, Duration::ZERO).unwrap();
            {
                let _preso = std::fs::OpenOptions::new().read(true).share_mode(0).open(&principal).unwrap();
                let desligado = Config { agentes: "desligado".into(), guardar_copia: false, ..ligado.clone() };
                assert!(desligado.gravar_com(&pasta, &nao, Duration::ZERO).is_err(), "principal preso: não gravou");
            }
            assert_eq!(ler_arquivo(&tmp).map(|c| c.agentes), Some("desligado".into()), "o desligamento ficou no .tmp");
            let c = {
                let _preso = std::fs::OpenOptions::new().read(true).share_mode(compartilhar).open(&tmp).unwrap();
                Config::ler(&pasta)
            };
            assert!(c.agentes == "desligado" && !c.guardar_copia, "({compartilhar}) .tmp ilegível: nada de permissão antiga");
            assert_eq!(c.barra, Some((9, 9)), "o resto dos ajustes vem do principal");
            assert!(c.ao_abrir.is_some(), "a abertura anota o que fez");
            // soltou: gravar o que a abertura devolveu (salvar ou sair) e abrir mais duas vezes
            c.gravar_com(&pasta, &nao, Duration::ZERO).unwrap();
            for vez in 1..=2 {
                let r = Config::ler(&pasta);
                assert!(r.agentes == "desligado" && !r.guardar_copia, "({compartilhar}) reabertura {vez}: continua desligado");
            }
        }
    }

    // R5-01 da 5ª auditoria: a gravação periódica começou com os ajustes antigos (agentes em "ler", cópia ligada) e
    // parou; o professor desliga e a gravação dele termina; a periódica volta. O disco tem de ficar com o desligado
    #[test]
    fn gravacao_antiga_nao_desfaz_o_desligar() {
        let g = crate::sistema::PastaDeTeste::nova("giz-config-r501");
        let pasta = g.0.clone();
        let nao = AtomicBool::new(false);
        let cfg = std::sync::Arc::new(std::sync::Mutex::new(Config { agentes: "ler".into(), guardar_copia: true, ..Config::default() }));
        cfg.lock().unwrap().gravar_com(&pasta, &nao, Duration::ZERO).unwrap();
        let (comecou_tx, comecou) = std::sync::mpsc::channel();
        let (segue, segue_rx) = std::sync::mpsc::channel::<()>();
        let periodica = {
            let (cfg, pasta) = (cfg.clone(), pasta.clone());
            std::thread::spawn(move || {
                let nao = AtomicBool::new(false);
                gravar_atual_com(&cfg, &pasta, &nao, Duration::ZERO, || { comecou_tx.send(()).unwrap(); segue_rx.recv().unwrap(); })
            })
        };
        comecou.recv().unwrap();
        { let mut c = cfg.lock().unwrap(); c.agentes = "desligado".into(); c.guardar_copia = false; }
        let professor = {
            let (cfg, pasta) = (cfg.clone(), pasta.clone());
            std::thread::spawn(move || gravar_atual_com(&cfg, &pasta, &AtomicBool::new(false), Duration::ZERO, || {}))
        };
        std::thread::sleep(Duration::from_millis(150));   // a do professor termina (ou espera a vez) antes da periódica voltar
        segue.send(()).unwrap();
        periodica.join().unwrap().unwrap();
        professor.join().unwrap().unwrap();
        for vez in 1..=2 {
            let r = Config::ler(&pasta);
            assert!(r.agentes == "desligado" && !r.guardar_copia, "leitura {vez}: a gravação antiga desfez o desligar ({}, {})", r.agentes, r.guardar_copia);
        }
    }

    // R6-01 da 6ª auditoria: a saída já gravou e fechou a porta (os ~300 ms até o processo acabar) e o professor
    // desliga os agentes ou a cópia. Ou a mudança é recusada (Tarde), ou chega ao disco; nunca "gravada" sem chegar
    #[test]
    fn mudanca_durante_a_saida_nao_finge_que_gravou() {
        type Ajuste = fn(&mut Config);
        let casos: [(&str, Ajuste); 2] = [("agentes", |c| c.agentes = "desligado".into()), ("guardar_copia", |c| c.guardar_copia = false)];
        for (nome, ajuste) in casos {
            let g = crate::sistema::PastaDeTeste::nova(&format!("giz-config-r601-{nome}"));
            let pasta = g.0.clone();
            let saindo = AtomicBool::new(false);
            let cfg = std::sync::Mutex::new(Config { agentes: "ler".into(), guardar_copia: true, ..Config::default() });
            gravar_e_sair_com(&cfg, &pasta, &AtomicBool::new(false), Duration::ZERO).unwrap();   // ajustes de partida
            gravar_e_sair_com(&cfg, &pasta, &saindo, Duration::ZERO).unwrap();                    // o fim (janela ou X)
            let r = mudar_e_gravar_com(&cfg, &pasta, &saindo, Duration::ZERO, ajuste);
            let lidos: Vec<Config> = (0..2).map(|_| Config::ler(&pasta)).collect();
            let no_disco = lidos.iter().all(|c| if nome == "agentes" { c.agentes == "desligado" } else { !c.guardar_copia });
            match r {
                Mudanca::Tarde => assert!(!no_disco, "{nome}: recusada e o disco não mudou"),
                outra => assert!(matches!(outra, Mudanca::Gravada) && no_disco,
                    "{nome}: a barra diria que gravou, mas as duas leituras não têm a mudança ({outra:?})"),
            }
        }
    }

    // R6-01: a mudança aceita enquanto a saída grava (em paralelo) entra no disco ou é recusada, nunca se perde
    #[test]
    fn mudanca_em_paralelo_com_a_saida() {
        for _ in 0..20 {
            let g = crate::sistema::PastaDeTeste::nova("giz-config-r601-paralelo");
            let pasta = g.0.clone();
            let saindo = std::sync::Arc::new(AtomicBool::new(false));
            let cfg = std::sync::Arc::new(std::sync::Mutex::new(Config { agentes: "ler".into(), ..Config::default() }));
            gravar_e_sair_com(&cfg, &pasta, &AtomicBool::new(false), Duration::ZERO).unwrap();
            let fim = { let (cfg, pasta, saindo) = (cfg.clone(), pasta.clone(), saindo.clone());
                std::thread::spawn(move || gravar_e_sair_com(&cfg, &pasta, &saindo, Duration::ZERO)) };
            let r = mudar_e_gravar_com(&cfg, &pasta, &saindo, Duration::ZERO, |c| c.agentes = "desligado".into());
            fim.join().unwrap().unwrap();
            let desligado = Config::ler(&pasta).agentes == "desligado";
            assert!(matches!(r, Mudanca::Tarde) != desligado, "resultado {r:?} e disco desligado={desligado} não batem");
        }
    }

    // achado 04: a cópia das capturas mandadas ao Giz Livre vem desligada, também num config.json antigo sem o campo
    #[test]
    fn guardar_copia_vem_desligado() {
        assert!(!Config::default().guardar_copia);
        let antigo: Config = serde_json::from_str(r#"{"agentes":"ler","recolhida":true}"#).unwrap();
        assert!(!antigo.guardar_copia && antigo.recolhida);
        let ligado: Config = serde_json::from_str(r#"{"guardar_copia":true}"#).unwrap();
        assert!(ligado.guardar_copia);
    }

    // achado 01 da auditoria da 1.4.2: o .bak é a versão de antes; recuperar dele não pode religar os agentes que o
    // professor desligou depois (nem o .tmp, que pode ser de uma gravação que não chegou ao fim)
    #[test]
    fn recuperar_ajustes_nao_religa_os_agentes() {
        let g = crate::sistema::PastaDeTeste::nova("giz-config-agentes");
        let pasta = g.0.clone();
        std::fs::create_dir_all(&pasta).unwrap();
        let mut c = Config { barra: Some((5, 5)), agentes: "ler".into(), ..Config::default() };
        c.gravar(&pasta).unwrap();
        c.agentes = "desligado".into();
        c.gravar(&pasta).unwrap();
        assert_eq!(Config::ler(&pasta).agentes, "desligado");
        std::fs::write(pasta.join("config.json"), b"{cortado").unwrap();
        let r = Config::ler(&pasta);
        assert_eq!(r.barra, Some((5, 5)), "o resto dos ajustes volta do .bak");
        assert_eq!(r.agentes, "desligado", "recuperado do .bak: agentes desligados");
        let agir = Config { agentes: "agir".into(), ..Config::default() };
        std::fs::write(pasta.join("config.json.tmp"), serde_json::to_vec(&agir).unwrap()).unwrap();
        assert_eq!(Config::ler(&pasta).agentes, "desligado", "recuperado do .tmp: agentes desligados");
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
