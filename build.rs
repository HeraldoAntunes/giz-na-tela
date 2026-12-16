// Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Preparo do Tauri (ícone e permissões)
// Manifesto completo (giznatela.manifest) no lugar do mínimo do Tauri, que só traz os controles comuns 6: roda como o
// usuário (asInvoker), declara o Windows 10 e 11 e a escala por tela (PerMonitorV2) desde o início do processo. Sem
// ele, o processo só ficava ciente da escala quando o Tauri criava o laço de eventos, e a tela de abertura, que nasce
// antes, saía no tamanho de 100% e fora do centro numa tela a 150% (achado do Infantil, gestão 15/12/2026). O tao
// continua pedindo PerMonitorV2 ao criar o laço; com o manifesto o pedido só não muda nada.
// O arquivo é só ASCII: um acento dentro dele quebra a abertura do exe (erro 14001); tests/testar_versao.py confere.
fn main() {
    println!("cargo:rerun-if-changed=giznatela.manifest");
    let janelas = tauri_build::WindowsAttributes::new().app_manifest(include_str!("giznatela.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(janelas)).expect("preparo do Tauri falhou");
}
