// Giz na Tela — © 2026 Heraldo Antunes — Licença MIT (ver LICENSE). Delete que limpa a tela, sem janela
// Roda o script da barra e o da camada no Node, com um DOM de mentira e a ponte do host simulada, e confere a
// confirmação do Delete: manter a tecla pressionada (repetição do teclado) não vale pelo segundo toque, e o Delete
// armado numa tela não limpa a outra depois de trocar de tela (achados 1 e 2 da revisão do Codex, Ordem 23). Também:
// o Espaço não é atalho (vídeo por baixo), a I escolhe a mão, e o tempo da tinta que some (2, 3, 5 e 10 s).
// Uso: node tests/testar_teclado.mjs
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const WEB = new URL('../web/', import.meta.url);
const scriptDe = (arquivo) => {
  const html = readFileSync(new URL(arquivo, WEB), 'utf8');
  return [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(m => m[1]).join('\n');
};

// elemento de mentira: aceita qualquer propriedade e qualquer chamada (o que a página desenha não importa aqui)
const coisa = () => new Proxy(function () {}, {
  get: (_, k) => (k === Symbol.toPrimitive ? () => 0 : k === 'then' ? undefined : coisa()),
  set: () => true,
  apply: () => coisa(),
});

// elemento com memória: guarda o que a página grava nele (e no style), para o teste ler depois (a lupa visível ou não)
const elemento = () => {
  const v = {};
  return new Proxy(function () {}, {
    get: (_, k) => {
      if (k in v) return v[k];
      if (k === 'style' || k === 'dataset') return (v[k] = elemento());
      return k === Symbol.toPrimitive ? () => 0 : k === 'then' ? undefined : coisa();
    },
    set: (_, k, x) => { v[k] = x; return true; },
    apply: () => coisa(),
  });
};

function pagina(arquivo, ponte, extras = '') {
  const teclas = [], porId = new Map(), intervalos = [];
  const document = new Proxy({}, {
    get: (_, k) => {
      if (k === 'getElementById') return id => (porId.has(id) ? porId : porId.set(id, elemento())).get(id);
      if (k === 'querySelectorAll') return () => [];
      if (k === 'addEventListener') return (tipo, f) => { if (tipo === 'keydown') teclas.push(f); };
      return coisa();
    },
  });
  // a página enxerga o window como o próprio global, igual no navegador
  const window = { ponte, CONFIG: {}, document, console, Date, performance, addEventListener() {}, devicePixelRatio: 1,
    innerWidth: 800, innerHeight: 600, setTimeout: () => 0, clearTimeout() {}, setInterval: f => { intervalos.push(f); return 0; }, clearInterval() {},
    requestAnimationFrame: () => 0, matchMedia: () => coisa(), PointerEvent: class {}, Image: class {} };
  window.window = window;
  const ctx = vm.createContext(window);
  vm.runInContext(readFileSync(new URL('comandos.js', WEB), 'utf8'), ctx);
  vm.runInContext(scriptDe(arquivo) + extras, ctx);
  let barrados = 0;
  return { window, intervalos, rodar: c => vm.runInContext(c, ctx), barrados: () => barrados, apertar: (key, repeat = false) => teclas.forEach(f => f({ key, repeat,
    altKey: false, ctrlKey: false, preventDefault() { barrados++; } })) };
}

const espera = () => new Promise(r => setImmediate(r));
let falhas = 0;
const confere = (ok, msg) => { console.log(`  ${ok ? 'ok  ' : 'FALHA:'} ${msg}`); if (!ok) falhas++; };

// a barra com duas telas, cada uma com a sua tinta; a ponte anota cada "limpar" e em que tela foi
function barra() {
  const tinta = { A: 3, B: 2 }, limpou = [], ferramentas = [], fixados = [], tempos = [], guardadas = [];
  let atual = 'A';
  const telas = () => ({ telas: [{ nome: 'A' }, { nome: 'B' }], atual: atual === 'A' ? 1 : 2 });
  const ponte = {
    camada: async (nome, valor) => {
      if (nome === 'tela') atual = valor;
      if (nome === 'limpar') { limpou.push(atual); tinta[atual] = 0; }
      if (nome === 'ferramenta') ferramentas.push(valor);
      if (nome === 'someTempo') tempos.push(valor);
      return { tracos: tinta[atual] };
    },
    telas: async () => telas(),
    mudarTela: async (n) => { atual = n === 1 ? 'A' : 'B'; return telas(); },
    tecla() {}, fixar: async v => { fixados.push(v); return v; }, recolher: async () => {}, preferencias: async p => { guardadas.push(p); },
  };
  const p = pagina('barra.html', ponte);
  return { ...p, limpou, ferramentas, fixados, tempos, guardadas };
}

console.log('== barra: Delete mantido pressionado');
{
  const b = barra();
  await espera(); await espera();
  b.apertar('Delete'); await espera();
  for (let i = 0; i < 5; i++) { b.apertar('Delete', true); await espera(); }
  confere(b.limpou.length === 0, `a repetição do teclado não confirma a limpeza (limpou: ${b.limpou.length})`);
  b.apertar('Delete'); await espera();
  confere(b.limpou.length === 1, 'soltar e apertar de novo limpa (o segundo toque de verdade)');
}

console.log('== barra: Delete armado numa tela e a troca de tela');
{
  const b = barra();
  await espera(); await espera();
  b.apertar('Delete'); await espera();
  b.apertar('y'); await espera(); await espera();
  b.apertar('Delete'); await espera();
  confere(!b.limpou.includes('B'), `o Delete armado na tela A não limpa a tela B (limpou: ${b.limpou.join(',') || 'nada'})`);
  b.apertar('Delete'); await espera();
  confere(b.limpou.join(',') === 'B', 'na tela B, dois toques limpam a tela B');
}

console.log('== barra: o Espaço não é atalho (pausar o vídeo de baixo) e a I escolhe a mão');
{
  const b = barra();
  await espera(); await espera();
  await b.window.executar('tela.fixar', { ligado: true }, 'botao');
  const [nf, nx] = [b.ferramentas.length, b.fixados.length];
  const antes = b.barrados();
  b.apertar(' '); await espera(); await espera();
  confere(b.ferramentas.length === nf, `o Espaço não troca a ferramenta (trocas: ${b.ferramentas.slice(nf).join(',') || 'nenhuma'})`);
  confere(b.fixados.length === nx, `o Espaço não tira do Mouse livre (fixar: ${b.fixados.slice(nx).join(',') || 'nada'})`);
  confere(b.barrados() === antes + 1, 'na barra, o Espaço não aperta o botão que tem o foco');
  b.window.tecla(' '); await espera(); await espera();
  confere(b.ferramentas.length === nf, 'o Espaço que vem da camada também não faz nada');
  confere(!Object.hasOwn(b.window.GizTela.ATALHOS, ' '), 'o Espaço não está no mapa de atalhos');
  b.apertar('i'); await espera(); await espera();
  confere(b.ferramentas.at(-1) === 'mover', `a I escolhe a mão (ferramenta: ${b.ferramentas.at(-1)})`);
  confere(b.fixados.at(-1) === false, 'escolher a mão pela I volta a escrever, como as outras ferramentas');
}

console.log('== barra: tempo da tinta que some (2, 3, 5 e 10 s), guardado nos ajustes');
{
  const b = barra();
  await espera(); await espera();
  confere(b.window.estadoPublico().tinta_some_segundos === 3, 'de fábrica, 3 segundos');
  for (const s of [2, 3, 5, 10]) {
    await b.window.executar('tinta.tempo', { segundos: s }, 'botao');
    confere(b.tempos.at(-1) === s && b.window.estadoPublico().tinta_some_segundos === s, `${s} s chega à camada e ao estado`);
    confere(b.guardadas.at(-1)?.someSegundos === s, `${s} s fica guardado nos ajustes`);
  }
  for (const ruim of [4, 0, 2.5, '3']) {
    let recusou = false;
    try { await b.window.executar('tinta.tempo', { segundos: ruim }, 'agente'); } catch { recusou = true; }
    confere(recusou, `tempo ${JSON.stringify(ruim)} é recusado`);
  }
  await b.window.aplicarPreferencias({ someSegundos: 5 });
  confere(b.window.estadoPublico().tinta_some_segundos === 5, 'abre com o tempo guardado da última vez (5 s)');
  await b.window.aplicarPreferencias({ someSegundos: 7 });
  confere(b.window.estadoPublico().tinta_some_segundos === 5, 'tempo inválido mexido à mão no arquivo não entra');
}

console.log('== camada: o traço da tinta que some dura o tempo escolhido');
{
  const ponte = new Proxy({}, { get: (o, k) => o[k] ?? (() => {}) });
  let c;
  try { c = pagina('camada.html', ponte); } catch (e) { confere(false, `a camada não rodou no Node: ${e.message}`); }
  if (c) {
    c.window.camada.some(true);
    for (const s of [2, 3, 5, 10]) {
      c.window.camada.someTempo(s);
      c.rodar("acrescentar({ pts: [[10, 10, 0.5], [20, 20, 0.5]], cor: '#2e9d4a', largura: 4 })");
      const resta = c.rodar('S.tracos.at(-1).ate - performance.now()');
      confere(Math.abs(resta - s * 1000) < 100, `${s} s: o traço some em ${(resta / 1000).toFixed(2)} s`);
    }
    c.window.camada.someTempo(7);
    c.rodar("acrescentar({ pts: [[10, 10, 0.5], [20, 20, 0.5]], cor: '#2e9d4a', largura: 4 })");
    const resta = c.rodar('S.tracos.at(-1).ate - performance.now()');
    confere(Math.abs(resta - 10000) < 100, 'tempo fora da lista (7) não muda o tempo de agora (10 s)');
  }
}

console.log('== camada: a repetição do Delete não chega à barra');
{
  const mandadas = [];
  const ponte = new Proxy({ tecla: k => mandadas.push(k) }, { get: (o, k) => o[k] ?? (() => {}) });
  let c;
  try { c = pagina('camada.html', ponte); } catch (e) { confere(false, `a camada não rodou no Node: ${e.message}`); }
  if (c) {
    c.apertar('Delete'); c.apertar('Delete', true); c.apertar('Delete', true);
    confere(mandadas.length === 1, `só o primeiro Delete vai à barra (foram ${mandadas.length})`);
  }
}

// achado 02 da auditoria da 1.4.2: com a lupa na mão, trocar de tela não pode deixar o círculo com o retrato da tela
// de antes; a lupa some e, se continua a ferramenta, retrata de novo já na tela nova
console.log('== camada: a lupa não leva a imagem de uma tela para a outra');
{
  let retratos = 0;
  const ponte = new Proxy({ congelar: async () => { retratos++; return 'data:image/png;base64,'; } },
    { get: (o, k) => o[k] ?? (() => {}) });
  let c;
  try { c = pagina('camada.html', ponte); } catch (e) { confere(false, `a camada não rodou no Node: ${e.message}`); }
  if (c) {
    c.window.camada.tela('A');
    await c.window.camada.ferramenta('lupa');
    c.rodar('moverLupa(100, 100)');
    confere(c.rodar("lupa.style.display") === 'block' && retratos === 1, 'a lupa aparece sobre o retrato da tela A');
    // o que a barra faz no tela.escolher: descongela e avisa a camada da tela nova
    await c.window.camada.congelar(false);
    await c.window.camada.tela('B');
    await espera();
    confere(c.rodar("lupa.style.display") !== 'block', 'na tela B o círculo da lupa não fica com a imagem de A');
    confere(retratos === 2, `com a lupa ainda na mão, a tela B é retratada de novo (retratos: ${retratos})`);
  }
}

// achado 07: o traço feito enquanto o envio ao Giz Livre andava não foi na imagem e não pode sumir da tela
console.log('== camada: mandar ao Giz tira só a tinta que foi na imagem');
{
  const ponte = new Proxy({}, { get: (o, k) => o[k] ?? (() => {}) });
  let c;
  try { c = pagina('camada.html', ponte); } catch (e) { confere(false, `a camada não rodou no Node: ${e.message}`); }
  if (c) {
    const traco = "acrescentar({ pts: [[10, 10, 0.5], [20, 20, 0.5]], cor: '#2e9d4a', largura: 4 })";
    c.rodar(traco);
    c.window.camada.marcarEnvio();
    c.rodar(traco);   // durante o envio
    const e = c.window.camada.limparEnviados();
    confere(e.tracos === 1, `fica na tela só o traço feito durante o envio (ficaram ${e.tracos})`);
    confere(c.window.camada.desfazer().tracos === 2, 'Ctrl+Z traz de volta o que foi enviado');
  }
}

// 2ª auditoria (R2-02, R2-03, R2-06 e R2-07)
console.log('== 2ª auditoria: fechar sem resposta, Ctrl+Alt+F socorrido, resolução cedo e lupa sem retrato');
{
  let fins = 0, fixados = [], vale = true, largura = 1920, mudou = 0;
  const telas = () => ({ telas: [{ nome: 'A', x: 0, y: 0, largura, altura: 1080, escala: 1 }], atual: 1 });
  const ponte = { camada: async n => { if (n === 'estado') throw new Error('sem resposta'); return { tracos: 0 }; },
    telas: async () => telas(), mudarTela: async () => { mudou++; return telas(); }, fim: async () => { fins++; },
    atalhoVale: async () => vale, tecla() {}, fixar: async v => { fixados.push(v); return v; }, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  for (let i = 0; i < 5; i++) await espera();
  const r = await b.rodar("executar('programa.fechar', {}, 'botao')");
  confere(fins === 0 && r.aguardando_confirmacao, 'R2-02: a camada não respondeu e o último estado era zero: pede confirmação, não fecha');
  vale = false; await b.window.atalhoF(7); for (let i = 0; i < 5; i++) await espera();
  confere(fixados.length === 0, 'R2-03: o Ctrl+Alt+F que o programa já socorreu não alterna o modo quando a barra volta');
  vale = true; await b.window.atalhoF(8); for (let i = 0; i < 5; i++) await espera();
  confere(fixados.join() === 'true', `R2-03: um Ctrl+Alt+F novo vale (fixar: ${fixados.join() || 'nada'})`);
  largura = 1440;   // mudou antes da primeira sondagem
  for (const f of b.intervalos) f(); for (let i = 0; i < 5; i++) await espera();
  confere(mudou === 1, `R2-06: a mudança antes da primeira sondagem também reposiciona (foram ${mudou})`);
}
{
  let retratos = 0, falha = false;
  const ponte = new Proxy({ congelar: async () => { retratos++; if (falha) throw new Error('não deu'); return 'data:image/png;base64,'; } },
    { get: (o, k) => o[k] ?? (() => {}) });
  const c = pagina('camada.html', ponte);
  c.window.camada.tela('A');
  await c.window.camada.ferramenta('lupa');
  await c.window.camada.congelar(false);
  await c.window.camada.tela('A');   // a mesma tela pedida de novo pela interface de comandos
  confere(retratos === 2, `R2-07: a mesma tela pedida de novo refaz o retrato da lupa (retratos: ${retratos})`);
  falha = true;
  await c.window.camada.congelar(false);
  await c.window.camada.tela('B');
  confere(c.rodar('cv.style.cursor') === 'default', 'R2-07: sem retrato, o ponteiro volta a aparecer');
}

// 3ª auditoria (R3-02, R3-04 e R3-05)
console.log('== 3ª auditoria: Ctrl+Alt+F com envio pendente, troca manual de tela e ponteiro da lupa');
{
  let soltarEnvio, fixados = [], vale = true, mudou = 0, falhaTela = false, atual = 1;
  const telas = () => ({ telas: [{ nome: 'A', x: 0, y: 0, largura: 1600, altura: 900, escala: 1 },
    { nome: 'B', x: 1600, y: 0, largura: 1600, altura: 900, escala: 1 }], atual });
  const ponte = { camada: async () => ({ tracos: 1, conteudo: 1 }), telas: async () => telas(),
    mudarTela: async n => { mudou++; if (falhaTela) throw new Error('falhou'); atual = n; return telas(); },
    salvar: () => new Promise(r => { soltarEnvio = r; }), atalhoVale: async () => { if (vale === 'erro') throw new Error('x'); return vale; },
    tecla() {}, fixar: async v => { fixados.push(v); return v; }, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  for (let i = 0; i < 5; i++) await espera();
  const envio = b.rodar("executar('captura.mandar_ao_giz', {}, 'botao')");
  for (let i = 0; i < 5; i++) await espera();
  await b.window.atalhoF(1); for (let i = 0; i < 5; i++) await espera();
  confere(fixados.join() === 'true', `R3-02: com o envio pendente, o Ctrl+Alt+F solta o mouse na hora (fixar: ${fixados.join() || 'nada'})`);
  soltarEnvio({ giz: true, mensagem: 'ok' }); await envio.catch(() => {}); for (let i = 0; i < 5; i++) await espera();
  confere(!fixados.includes(false), `R3-02: o envio terminou e o modo não voltou para Escrevendo (fixar: ${fixados.join()})`);
  vale = 'erro'; fixados = []; await b.window.atalhoF(2); for (let i = 0; i < 5; i++) await espera();
  confere(fixados.length === 0, 'R3-02: consulta que falha não troca o modo');
  // R3-04: troca manual de tela não repete o reposicionamento na sondagem seguinte
  mudou = 0; await b.rodar("executar('tela.escolher', { tela: 2 }, 'botao')").catch(() => {});
  for (const f of b.intervalos) f(); for (let i = 0; i < 5; i++) await espera();
  confere(mudou === 1, `R3-04: a troca manual reposiciona uma vez só (foram ${mudou})`);
  // falha transitória ao corrigir a camada fora da tela: tenta de novo e conta só o sucesso
  b.rodar('S.largura = 1616; S.altura = 916'); falhaTela = true; mudou = 0;
  for (const f of b.intervalos) f(); for (let i = 0; i < 5; i++) await espera();
  falhaTela = false;
  for (const f of b.intervalos) f(); for (let i = 0; i < 5; i++) await espera();
  confere(mudou === 2, `R3-04: depois de uma falha, a correção é tentada de novo (tentativas: ${mudou})`);
}
{
  let falha = true;
  const ponte = new Proxy({ congelar: async () => { if (falha) throw new Error('não deu'); return 'data:image/png;base64,'; } },
    { get: (o, k) => o[k] ?? (() => {}) });
  const c = pagina('camada.html', ponte);
  await c.window.camada.ferramenta('lupa');
  confere(c.rodar('cv.style.cursor') === 'default', 'R3-05: lupa sem retrato (captura falhou): o ponteiro fica à vista');
  falha = false;
  await c.window.camada.ferramenta('lupa');
  confere(c.rodar('cv.style.cursor') === 'none', 'R3-05: com retrato, a lupa toma o lugar do ponteiro');
  await c.window.camada.congelar(false);
  confere(c.rodar('cv.style.cursor') === 'default', 'R3-05: descongelar (Esc) devolve o ponteiro');
}

// achado 05: com os agentes ligados a barra mostra "IA"; um toque nele desliga
console.log('== barra: aviso dos agentes de IA e o toque que desliga');
{
  const pedidos = [];
  const ponte = { camada: async () => ({ tracos: 0 }), telas: async () => ({ telas: [{ nome: 'A' }], atual: 1 }),
    agentes: async n => { pedidos.push(n); return {}; }, tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  b.window.agentesMudaram(1, 'ler');
  confere(b.rodar('S.agentes') === 'ler' && /podem ver a tela/.test(b.rodar("$('ia').title")), 'ligado em Só ler: o aviso diz que veem a tela');
  await b.rodar("$('ia').onclick()");
  confere(pedidos.join() === 'desligado', `um toque no IA desliga os agentes (pedidos: ${pedidos.join() || 'nenhum'})`);
}

// achado 08: a mesma tela mudou de resolução (o nome não muda): a camada e a barra voltam a cobrir a tela inteira
console.log('== barra: resolução nova na mesma tela reposiciona');
{
  let largura = 1920, mudou = 0;
  const telas = () => ({ telas: [{ nome: 'A', x: 0, y: 0, largura, altura: 1080, escala: 1 }], atual: 1 });
  const ponte = { camada: async () => ({ tracos: 0 }), telas: async () => telas(), mudarTela: async () => { mudou++; return telas(); },
    tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  const sondar = async () => { for (const f of b.intervalos) f(); for (let i = 0; i < 5; i++) await espera(); };
  await sondar(); await sondar();
  confere(mudou === 0, 'nada muda: não reposiciona');
  largura = 1280; await sondar();
  confere(mudou === 1, `de 1920 para 1280 px na mesma tela: reposiciona uma vez (foram ${mudou})`);
  await sondar();
  confere(mudou === 1, 'e não fica repetindo');
}
{
  // a resolução mudou antes da primeira sondagem: a camada (estado) não cobre a tela, e a barra corrige uma vez
  let mudou = 0;
  const telas = () => ({ telas: [{ nome: 'A', x: 0, y: 0, largura: 1280, altura: 720, escala: 1 }], atual: 1 });
  const ponte = { camada: async () => ({ tracos: 0, largura: 1296, altura: 736 }), telas: async () => telas(),
    mudarTela: async () => { mudou++; return telas(); }, tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  b.rodar('S.largura = 1296; S.altura = 736');
  const sondar = async () => { for (const f of b.intervalos) f(); for (let i = 0; i < 5; i++) await espera(); };
  await sondar();
  confere(mudou === 1, `camada de 1296x736 numa tela de 1280x720 já na primeira sondagem: corrige (foram ${mudou})`);
  b.rodar('S.largura = 1280; S.altura = 720'); await sondar(); await sondar();
  confere(mudou === 1, `a correção se confirmou na medida seguinte: não repete (foram ${mudou})`);
}

// 4ª auditoria (R4-02, R4-03 e R4-06)
console.log('== 4ª auditoria: socorro recusado, limite das tentativas de corrigir a camada e o aviso de gravação');
{
  // R4-03: erro persistente e sucesso sem efeito; no máximo 3 tentativas por episódio, e uma série nova depois de a
  // camada voltar a caber
  let mudou = 0, falha = true;
  const telas = () => ({ telas: [{ nome: 'A', x: 0, y: 0, largura: 1280, altura: 720, escala: 1 }], atual: 1 });
  const ponte = { camada: async () => ({ tracos: 0 }), telas: async () => telas(),
    mudarTela: async () => { mudou++; if (falha) throw new Error('falhou'); return telas(); },
    tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  const sondar = async () => { for (const f of b.intervalos) f(); for (let i = 0; i < 5; i++) await espera(); };
  await sondar();
  b.rodar('S.largura = 1296; S.altura = 736');
  for (let i = 0; i < 8; i++) await sondar();
  confere(mudou === 3, `R4-03: erro persistente em 8 sondagens: 3 tentativas e para (foram ${mudou})`);
  b.rodar('S.largura = 1280; S.altura = 720'); await sondar();
  falha = false; mudou = 0; b.rodar('S.largura = 1296; S.altura = 736');
  for (let i = 0; i < 8; i++) await sondar();
  confere(mudou === 3, `R4-03: a chamada diz que deu certo, mas a camada continua fora: tenta até 3 vezes (foram ${mudou})`);
  b.rodar('S.largura = 1280; S.altura = 720'); await sondar(); mudou = 0;
  b.rodar('S.largura = 1296; S.altura = 736'); await sondar();
  confere(mudou === 1, `R4-03: a camada voltou a caber e saiu de novo: nova série (foram ${mudou})`);
}
{
  // R4-02: o Windows recusou soltar o mouse no socorro: a barra não mostra Mouse livre, avisa, e o próximo Ctrl+Alt+F
  // pede para soltar (não para voltar a escrever)
  const avisos = [], fixados = [];
  const ponte = { camada: async (n, v) => { if (n === 'aviso') avisos.push(v); return { tracos: 0 }; },
    telas: async () => ({ telas: [{ nome: 'A' }], atual: 1 }), atalhoVale: async () => true,
    tecla() {}, fixar: async v => { fixados.push(v); return v; }, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  for (let i = 0; i < 5; i++) await espera();
  let erro = '';
  try { b.window.socorroFalhou(); } catch (e) { erro = e.message; }
  confere(!erro && b.rodar('S.fixado') === false, `R4-02: socorro recusado: a barra continua em Escrevendo ${erro}`);
  confere(avisos.some(a => /recusou a troca/.test(a) && !/continua escrevendo/.test(a)), 'R4-02 e R6-04: avisa o professor sem afirmar um modo que não foi confirmado');
  await b.window.atalhoF(9); for (let i = 0; i < 5; i++) await espera();
  confere(fixados.join() === 'true', `R4-02: o Ctrl+Alt+F seguinte tenta soltar o mouse (fixar: ${fixados.join() || 'nada'})`);
}
{
  // R4-06: o aviso de gravação não pede para tocar no IA, que some ao desligar
  const avisos = [];
  const ponte = { camada: async (n, v) => { if (n === 'aviso') avisos.push(v); return { tracos: 0 }; },
    telas: async () => ({ telas: [{ nome: 'A' }], atual: 1 }), agentes: async () => ({ gravou: false }),
    tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  b.window.agentesMudaram(1, 'ler');
  await b.rodar("$('ia').onclick()");
  const a = avisos.at(-1) || '';
  confere(/não consegui gravar|ocupado/.test(a) && !/Toque em IA/.test(a), `R4-06: o aviso não manda tocar num botão que sumiu ("${a}")`);
}

{
  // R5-03 da 5ª auditoria: o nome da tela mudou (projetor) e a troca é recusada sempre: no máximo 3 tentativas
  let nome = 'A', recusar = true, escolhas = 0;
  const telas = () => ({ telas: [{ nome, x: 0, y: 0, largura: 1280, altura: 720, escala: 1 }], atual: 1 });
  const ponte = { camada: async () => ({ tracos: 0 }), telas: async () => telas(),
    mudarTela: async () => { escolhas++; if (recusar) throw new Error('recusado'); return telas(); },
    tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  for (let i = 0; i < 5; i++) await espera();
  const sondar = async () => { for (const f of b.intervalos) f(); for (let i = 0; i < 10; i++) await espera(); };
  nome = 'C';
  for (let i = 0; i < 8; i++) await sondar();
  confere(escolhas === 3, `R5-03: tela nova (C) que recusa a troca: 3 tentativas e para (foram ${escolhas})`);
}
{
  // R5-03: três tentativas esgotadas na tela A; a troca manual para B, com a camada fora, abre uma série nova em B
  let atual = 1, mudou = 0;
  const telas = () => ({ telas: [{ nome: 'A', x: 0, y: 0, largura: 1280, altura: 720, escala: 1 },
    { nome: 'B', x: 1280, y: 0, largura: 1600, altura: 900, escala: 1 }], atual });
  const ponte = { camada: async () => ({ tracos: 0 }), telas: async () => telas(),
    mudarTela: async n => { mudou++; atual = n; return telas(); },
    tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  for (let i = 0; i < 5; i++) await espera();
  const sondar = async () => { for (const f of b.intervalos) f(); for (let i = 0; i < 10; i++) await espera(); };
  await sondar();
  b.rodar('S.largura = 1296; S.altura = 736');
  for (let i = 0; i < 5; i++) await sondar();
  const emA = mudou;
  await b.rodar("executar('tela.escolher', { tela: 2 }, 'botao')").catch(() => {});
  b.rodar('S.largura = 1616; S.altura = 916'); mudou = 0;
  for (let i = 0; i < 6; i++) await sondar();
  confere(emA === 3 && mudou === 3, `R5-03: esgotou em A (${emA}); em B, com a camada fora, nova série de 3 (foram ${mudou})`);
}
{
  // R5-02 da 5ª auditoria: a resposta de um Ctrl+Alt+F vencido (já socorrido) chega como null e não muda o modo que a
  // barra mostra, nem no Mouse livre do socorro que deu certo nem no Escrevendo do que falhou
  const ponte = { camada: async () => ({ tracos: 0 }), telas: async () => ({ telas: [{ nome: 'A' }], atual: 1 }),
    atalhoVale: async () => true, fixar: async () => null, tecla() {}, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  for (let i = 0; i < 5; i++) await espera();
  b.window.socorroMouseLivre();
  await b.window.atalhoF(7); for (let i = 0; i < 5; i++) await espera();
  confere(b.rodar('S.fixado') === true, `R5-02: socorro com sucesso e a resposta vencida: continua Mouse livre (${b.rodar('S.fixado')})`);
  b.rodar('S.fixado = false'); b.window.socorroFalhou();
  await b.window.atalhoF(8); for (let i = 0; i < 5; i++) await espera();
  confere(b.rodar('S.fixado') === false, `R5-02: socorro recusado e a resposta vencida: continua Escrevendo (${b.rodar('S.fixado')})`);
}
{
  // R4-07 (parecer da rc.5): o aviso "barra pronta" recusado é repetido até chegar, e não depois disso
  let chamadas = 0;
  const ponte = { camada: async () => ({ tracos: 0 }), telas: async () => ({ telas: [{ nome: 'A' }], atual: 1 }),
    aberturaPronta: async () => { chamadas++; if (chamadas === 1) throw new Error('recusado'); },
    tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  const sondar = async () => { for (const f of b.intervalos) f(); for (let i = 0; i < 5; i++) await espera(); };
  await sondar(); await sondar(); await sondar();
  confere(chamadas === 2, `R4-07: aviso da barra pronta recusado uma vez: repetido, e para depois de chegar (chamadas: ${chamadas})`);
}

{
  // R6-01 da 6ª auditoria: a escolha que chega durante a saída é recusada pelo programa; a barra e a ajuda dizem que não
  // foi aceita (nunca "desligados" nem a caixa marcada como se tivesse valido)
  const TARDE = 'o Giz na Tela está fechando: a escolha não foi aceita e nada mudou. Faça de novo depois de reabrir';
  const avisos = [];
  const ponte = { camada: async (n, v) => { if (n === 'aviso') avisos.push(v); return { tracos: 0 }; },
    telas: async () => ({ telas: [{ nome: 'A' }], atual: 1 }), agentes: async () => { throw new Error(TARDE); },
    tecla() {}, fixar: async v => v, recolher: async () => {}, preferencias: async () => {} };
  const b = pagina('barra.html', ponte);
  b.window.agentesMudaram(1, 'ler');
  await b.rodar("$('ia').onclick()");
  const a = avisos.at(-1) || '';
  confere(/não foi aceita/.test(a) && !/Agentes de IA desligados/.test(a), `R6-01: barra, escolha recusada na saída ("${a}")`);
  const pa = { info: async () => ({ agentes: 'ler', guardar_copia: true, preferencias: {} }),
    guardarCopia: async () => { throw new Error(TARDE); }, agentes: async () => { throw new Error(TARDE); } };
  const aj = pagina('ajuda.html', pa);
  for (let i = 0; i < 5; i++) await espera();
  let erro = '';
  try { await aj.rodar("$('guardarCopia').onchange()"); } catch (e) { erro = e.message; }
  const msg = String(aj.rodar("$('copiaMsg').textContent"));
  confere(!erro && /não foi aceita/.test(msg), `R6-01: ajuda, cópia recusada na saída mostra o aviso ("${msg}"${erro ? `, erro solto: ${erro}` : ''})`);
}

console.log(falhas ? `\n${falhas} FALHA(S)` : '\ntudo ok');
process.exit(falhas ? 1 : 0);
