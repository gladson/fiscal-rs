'use strict'
// Testes da NFS-e Via no binding compilado. Rode depois de `napi build`:
//   node --test test/nfse-via.test.js
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { test, before } = require('node:test')
const zlib = require('node:zlib')

const via = require('../index.js')
const { criarCertificados, subir } = require('./ambiente-falso.js')

const DH = '2026-12-27T10:00:00-03:00'
let certificados
let assinante

before(() => {
  certificados = criarCertificados()
  assinante = via.loadCertificate(certificados.pfx, certificados.senha)
})

const entrada = () => ({
  vServ: 3000,
  modPagamento: '1',
  pAliqIssqn: 175,
  aliquotasIbscbs: { pAliqEfetUf: 10, pAliqEfetMun: 0, pAliqCbs: 90 },
})

/** Nota fictícia: nenhum dado é de uma concessionária ou passagem real. */
const nota = (mudar = () => {}) => {
  const n = {
    tpAmb: '2',
    verAplic: 'teste-1.0',
    cStat: '100',
    dhEmi: '2026-12-27T10:05:00-03:00',
    dhCompet: DH,
    fornec: { cnpj: '11222333000181', xNome: 'CONCESSIONÁRIA FICTÍCIA S.A.', cMun: '3106200' },
    serv: {
      cLocOper: '0000100',
      xLocOper: 'TRECHO DE TESTE',
      cPracaEmi: '0000001',
      xPracaEmi: 'PRAÇA DE TESTE',
      kmPracaEmi: 10500000,
      cLocEmi: '3106200',
      xLocEmi: 'BELO HORIZONTE',
      nNfseVia: 1,
      serie: '001',
      explVia: {
        categVeic: '01',
        sentido: 90,
        placa: 'ABC1D23',
        codAcessoPed: 'ACESSO00000000001',
        modPassagem: '1',
        codContrato: '0001',
      },
    },
    valores: via.calcularNfseVia(entrada(), DH),
  }
  mudar(n)
  return n
}

const evento = (chNfseVia, detalhe) => ({
  tpAmb: '2',
  verAplic: 'teste-1.0',
  dhEvento: '2026-12-27T11:00:00-03:00',
  chNfseVia,
  detalhe,
})

const gerar = (n = nota()) => via.buildNfseViaXml(n, 1, 1234567)
const assinar = (funcao, xml) => via[funcao](xml, assinante.privateKey, assinante.certificate, 'sha1')
const assinarNota = (xml) => assinar('signNfseViaXmlWithAlgorithm', xml)
const assinarEvento = (xml) => assinar('signNfseViaEventoXmlWithAlgorithm', xml)
const abrir = (base64) => zlib.gunzipSync(Buffer.from(base64, 'base64')).toString('utf8')

const recebido = [200, { sucesso: true, dados: { protocolo: 'PROTOCOLO1' }, notificacoes: [] }]

const configurar = (url, extra = {}) => ({
  ambiente: '2',
  urlBase: url,
  caAdicionalPem: certificados.ca,
  tempoTotalMs: 10000,
  ...extra,
})
const cliente = (url, extra) =>
  new via.NfseViaClient(certificados.pfx, certificados.senha, configurar(url, extra))

/** Sobe o servidor falso, executa e devolve o resultado com os pedidos feitos. */
async function com(responder, executar, extra) {
  const servidor = await subir(certificados, responder)
  try {
    const resultado = await executar(cliente(servidor.url, extra))
    return { resultado, pedidos: servidor.pedidos }
  } finally {
    await servidor.parar()
  }
}

/** Confere um erro lançado ou uma promessa rejeitada. */
async function falha(executar, esperado) {
  let erro
  try {
    await executar()
  } catch (e) {
    erro = e
  }
  assert.ok(erro instanceof Error, 'esperado um Error')
  for (const [campo, valor] of Object.entries(esperado)) {
    if (valor instanceof RegExp) assert.match(erro[campo], valor)
    else assert.deepEqual(erro[campo], valor, `${campo}: ${erro.message}`)
  }
  return erro
}

test('calcula os tributos em centavos', () => {
  assert.deepEqual(via.calcularNfseVia(entrada(), DH), {
    vServ: 3000,
    modPagamento: '1',
    issqn: { vBc: 3000, pAliq: 175, vIssqn: 53 },
    ibscbs: {
      vBc: 2947,
      vLiq: 2947,
      vTotNf: 2977,
      vIbsTot: 3,
      pAliqEfetUf: 10,
      vIbsUf: 3,
      pAliqEfetMun: 0,
      vIbsMun: 0,
      pAliqCbs: 90,
      vCbs: 27,
    },
  })
})

test('gera a nota com a chave e os dados informados', () => {
  const { xml, chave } = gerar()
  assert.match(chave, /^0000100111222333000181\d{28}$/)
  assert.ok(xml.includes(` id="VIA${chave}"`))
  for (const trecho of [
    '<vServ>30.00</vServ>',
    '<vISSQN>0.53</vISSQN>',
    '<xNome>CONCESSIONÁRIA FICTÍCIA S.A.</xNome>',
    '<placa>ABC1D23</placa>',
  ]) {
    assert.ok(xml.includes(trecho), `falta ${trecho}`)
  }
})

test('gera os quatro eventos', () => {
  const { chave } = gerar()
  const substituta = gerar(nota((n) => { n.serv.nNfseVia = 2 })).chave
  const adquirente = { documento: { cnpj: '11222333000181' }, xRazaoSocial: 'EMPRESA DE TESTE' }
  for (const [codigo, detalhe] of [
    ['101101', { cancelamento: { xMotivo: 'Serviço não prestado' } }],
    ['105102', { cancelamentoPorSubstituicao: { chSubstituta: substituta } }],
    ['203202', { manifestacaoAceite: { adquirente } }],
    ['203204', { manifestacaoRejeicao: { adquirente, cCodMotivoRejeicao: '2' } }],
  ]) {
    const xml = via.buildNfseViaEventoXml(evento(chave, detalhe))
    assert.ok(xml.includes(` id="EVT${chave}${codigo}001"`), xml)
    assert.ok(xml.includes(`<e${codigo}>`), xml)
  }
})

test('assina a nota e o evento', () => {
  const { xml, chave } = gerar()
  const cancelamento = via.buildNfseViaEventoXml(
    evento(chave, { cancelamento: { xMotivo: 'Serviço não prestado' } }),
  )
  for (const [assinado, id] of [
    [assinarNota(xml), `VIA${chave}`],
    [assinarEvento(cancelamento), `EVT${chave}101101001`],
  ]) {
    assert.ok(assinado.includes(`<Reference URI="#${id}">`))
    assert.match(assinado, /<SignatureValue>[A-Za-z0-9+/=]{344}<\/SignatureValue>/)
  }
  assert.throws(() => assinarNota(assinarNota(xml)))
  assert.throws(() => via.signNfseViaXmlWithAlgorithm(xml, assinante.privateKey, assinante.certificate, 'md5'))
})

test('dados errados são recusados com o nome do campo', async () => {
  const ENTRADA = { code: 'ENTRADA_INVALIDA' }
  // Reais no lugar de centavos.
  await falha(() => via.calcularNfseVia({ ...entrada(), vServ: 30.5 }, DH), { ...ENTRADA, campo: 'vServ' })
  // Um desconto com nome errado não pode sumir em silêncio.
  await falha(() => via.calcularNfseVia({ ...entrada(), vDescIncon: 100 }, DH), {
    ...ENTRADA,
    message: /vDescIncon/,
  })
  await falha(() => via.calcularNfseVia(entrada(), '27/12/2026'), { ...ENTRADA, campo: 'dhCompet' })
  await falha(() => gerar(nota((n) => { n.serv.explVia.sentido = '90' })), {
    ...ENTRADA,
    campo: 'serv.explVia.sentido',
  })
  await falha(() => gerar(nota((n) => { delete n.fornec.cMun })), { ...ENTRADA, message: /cMun/ })
  await falha(() => gerar(nota((n) => { n.fornec.cnpj = '11222333000180' })), {
    ...ENTRADA,
    campo: 'fornec.cnpj',
  })
  await falha(() => gerar(nota((n) => { n.serv.nNfseVia = -1 })), { ...ENTRADA, campo: 'serv.nNfseVia' })
  await falha(() => via.buildNfseViaXml(nota(), 1, 1.5), { ...ENTRADA, campo: 'codigoNumerico' })
  const { chave } = gerar()
  const cancelamento = { xMotivo: 'Serviço não prestado' }
  await falha(() => via.buildNfseViaEventoXml(evento(chave, {})), { ...ENTRADA, campo: 'detalhe' })
  await falha(
    () => via.buildNfseViaEventoXml(
      evento(chave, { cancelamento, cancelamentoPorSubstituicao: { chSubstituta: chave } }),
    ),
    ENTRADA,
  )
})

test('os códigos do index.d.ts são os aceitos pelo binding', async () => {
  const tipos = fs.readFileSync(path.join(__dirname, '..', 'index.d.ts'), 'utf8')
  const declarados = (tipo, campo) => {
    const corpo = tipos.split(`export interface ${tipo} {`)[1].split('\n}')[0]
    const linha = corpo.split('\n').find((l) => l.trim().startsWith(`${campo}:`))
    return linha.match(/'\w+'/g).map((c) => c.slice(1, -1))
  }
  const { chave } = gerar()
  const adquirente = { documento: { cpf: '12345678909' }, xRazaoSocial: 'PESSOA DE TESTE' }
  const naNota = (mudar) => () => gerar(nota(mudar))
  for (const [tipo, campo, executar] of [
    ['NfseVia', 'tpAmb', naNota((n) => { n.tpAmb = 'zz' })],
    ['NfseVia', 'cStat', naNota((n) => { n.cStat = 'zz' })],
    ['NfseViaSubstituicao', 'cMotivo', naNota((n) => { n.subst = { chSubstda: chave, cMotivo: 'zz' } })],
    ['NfseViaExploracao', 'categVeic', naNota((n) => { n.serv.explVia.categVeic = 'zz' })],
    ['NfseViaExploracao', 'modPassagem', naNota((n) => { n.serv.explVia.modPassagem = 'zz' })],
    ['NfseViaValores', 'modPagamento', naNota((n) => { n.valores.modPagamento = 'zz' })],
    ['NfseViaPisCofins', 'cst', naNota((n) => { n.valores.piscofins = { cst: 'zz' } })],
    ['NfseViaEntradaCalculo', 'modPagamento', () => via.calcularNfseVia({ ...entrada(), modPagamento: 'zz' }, DH)],
    ['NfseViaEvento', 'tpAmb', () => via.buildNfseViaEventoXml({ ...evento(chave, { cancelamento: { xMotivo: 'x' } }), tpAmb: 'zz' })],
    ['NfseViaManifestacaoRejeicao', 'cCodMotivoRejeicao', () => via.buildNfseViaEventoXml(
      evento(chave, { manifestacaoRejeicao: { adquirente, cCodMotivoRejeicao: 'zz' } }))],
    ['NfseViaConfiguracao', 'ambiente', () => cliente('https://localhost', { ambiente: 'zz' })],
  ]) {
    const erro = await falha(executar, { code: 'ENTRADA_INVALIDA', campo: new RegExp(`${campo}$`) })
    const aceitos = erro.message.split('expected')[1].match(/`\w+`/g).map((c) => c.slice(1, -1))
    assert.deepEqual(declarados(tipo, campo), aceitos, `${tipo}.${campo}`)
  }
})

test('envia a nota com autenticação mútua', async () => {
  const { xml, chave } = gerar()
  const assinado = assinarNota(xml)
  const { resultado, pedidos } = await com(() => recebido, (c) => c.enviarNota(chave, assinado))
  assert.equal(resultado.protocolo, 'PROTOCOLO1')
  assert.deepEqual(resultado.notificacoes, [])
  assert.deepEqual(resultado.resposta, recebido[1])
  assert.equal(pedidos.length, 1)
  const [{ metodo, rota, corpo, cliente: nome }] = pedidos
  assert.deepEqual([metodo, rota, nome], ['POST', '/recepcao/nfsev', 'cliente'])
  assert.equal(corpo.cnpj, '11222333000181')
  assert.equal(corpo.chaveAcesso, chave)
  assert.equal(abrir(corpo.notaFiscalViaXmlGZipBase64), assinado)
})

test('envia o cancelamento e a substituição', async () => {
  const { chave } = gerar()
  const cancelamento = assinarEvento(
    via.buildNfseViaEventoXml(evento(chave, { cancelamento: { xMotivo: 'Serviço não prestado' } })),
  )
  const nova = gerar(nota((n) => {
    n.cStat = '101'
    n.serv.nNfseVia = 2
    n.subst = { chSubstda: chave, cMotivo: '07' }
  }))
  const envio = {
    chaveSubstituida: chave,
    chaveSubstituta: nova.chave,
    nota: assinarNota(nova.xml),
    evento: assinarEvento(
      via.buildNfseViaEventoXml(evento(chave, { cancelamentoPorSubstituicao: { chSubstituta: nova.chave } })),
    ),
  }
  const { pedidos } = await com(() => recebido, async (c) => {
    await c.cancelar(chave, cancelamento)
    await c.substituir(envio)
  })
  assert.deepEqual(pedidos.map((p) => p.rota), ['/recepcao/cancelamento', '/recepcao/substituicao'])
  assert.equal(abrir(pedidos[0].corpo.eventoViaXmlGZipBase64), cancelamento)
  assert.equal(abrir(pedidos[1].corpo.notaFiscalViaXmlGZipBase64), envio.nota)
  assert.equal(abrir(pedidos[1].corpo.eventoViaXmlGZipBase64), envio.evento)
})

test('consulta e distingue os quatro resultados', async () => {
  const { chave } = gerar()
  const validada = 'Documento validado com sucesso no Ambiente Nacional da NFS-e Via'
  const respostas = [
    [200, { sucesso: true, dados: { descricao: validada }, notificacoes: [] }],
    [200, { sucesso: false, dados: { protocolo: 'P1' }, notificacoes: [{ tipoNotificacao: 0, codigo: '1133', mensagem: 'Ambiente' }] }],
    [200, { sucesso: true, dados: { descricao: 'Em processamento' }, notificacoes: [] }],
    [200, { sucesso: true, dados: null, notificacoes: [] }],
  ]
  const { resultado, pedidos } = await com(() => respostas.shift(), async (c) => [
    await c.consultarProtocolo('P1'),
    await c.consultarChave(chave),
    await c.consultarEvento(chave, '101101'),
    await c.consultarChave(chave),
  ])
  assert.deepEqual(resultado.map((r) => r.situacao), ['validado', 'rejeitado', 'semConclusao', 'semRegistro'])
  assert.deepEqual(resultado[1].notificacoes, [{ codigo: '1133', mensagem: 'Ambiente' }])
  assert.equal(resultado[3].resposta, undefined)
  assert.deepEqual(pedidos.map((p) => p.metodo), ['GET', 'GET', 'GET', 'GET'])
  assert.ok(pedidos[0].rota.endsWith('?protocolo=P1'))
  assert.ok(pedidos[1].rota.endsWith(`?chaveAcesso=${chave}`))
  assert.ok(pedidos[2].rota.endsWith(`?chaveAcesso=EVT${chave}101101001`))
})

test('rotas e campos podem ser trocados sem nova versão', async () => {
  const { xml, chave } = gerar()
  const contrato = { rotaNota: '/v2/notas', pedidoCnpj: '/emitente/cnpj', respostaProtocolo: '/recibo' }
  const { resultado, pedidos } = await com(
    () => [200, { sucesso: true, recibo: 'R1' }],
    (c) => c.enviarNota(chave, assinarNota(xml)),
    { contrato },
  )
  assert.equal(resultado.protocolo, 'R1')
  assert.equal(pedidos[0].rota, '/v2/notas')
  assert.deepEqual(pedidos[0].corpo.emitente, { cnpj: '11222333000181' })
})

test('envio sem resposta conclusiva não se repete e traz o identificador', async () => {
  const { xml, chave } = gerar()
  const assinado = assinarNota(xml)
  for (const responder of [() => null, () => [500, {}], () => [200, 'isto não é JSON']]) {
    const { pedidos } = await com(
      responder,
      (c) => falha(() => c.enviarNota(chave, assinado), { code: 'ENVIO_INCERTO', identificador: chave }),
      { tempoTotalMs: 1500 },
    )
    assert.equal(pedidos.length, 1)
  }
})

test('rejeição traz os motivos', async () => {
  const { xml, chave } = gerar()
  const notificacoes = [{ tipoNotificacao: 0, codigo: '1133', mensagem: 'Ambiente divergente' }]
  await com(
    () => [400, { sucesso: false, dados: null, notificacoes }],
    (c) => falha(() => c.enviarNota(chave, assinarNota(xml)), {
      code: 'REJEICAO',
      http: 400,
      notificacoes: [{ codigo: '1133', mensagem: 'Ambiente divergente' }],
      message: /Ambiente divergente/,
    }),
  )
  await com(() => [404, 'nada aqui'], (c) => falha(() => c.consultarChave(chave), {
    code: 'HTTP_INESPERADO',
    http: 404,
  }))
})

test('nada é enviado quando a conexão ou o documento não serve', async () => {
  const { xml, chave } = gerar()
  const assinado = assinarNota(xml)
  const { pedidos } = await com(() => recebido, async (c) => {
    await falha(() => c.enviarNota(chave, xml), { code: 'ENTRADA_INVALIDA', campo: 'Signature' })
    await falha(() => c.enviarNota('123', assinado), { code: 'ENTRADA_INVALIDA' })
    await falha(() => c.consultarEvento(chave, 'zz'), { code: 'ENTRADA_INVALIDA', campo: 'tipo' })
  })
  assert.equal(pedidos.length, 0)
  // Servidor com certificado de uma CA desconhecida.
  const estranho = await com(
    () => recebido,
    (c) => falha(() => c.enviarNota(chave, assinado), { code: 'SEM_CONEXAO' }),
    { caAdicionalPem: undefined },
  )
  assert.equal(estranho.pedidos.length, 0)
  // Ninguém escutando.
  const servidor = await subir(certificados, () => recebido)
  await servidor.parar()
  await falha(() => cliente(servidor.url).enviarNota(chave, assinado), { code: 'SEM_CONEXAO' })
})

test('configuração errada é recusada ao criar o cliente', async () => {
  const url = 'https://localhost'
  await falha(() => new via.NfseViaClient(certificados.pfx, 'outra', configurar(url)), { code: 'CERTIFICADO' })
  await falha(() => cliente('http://localhost'), { code: 'ENTRADA_INVALIDA' })
  await falha(() => cliente(url, { tempoTotalMs: -1 }), { code: 'ENTRADA_INVALIDA', campo: 'tempoTotalMs' })
  await falha(() => cliente(url, { contrato: { rotaNotas: '/x' } }), { code: 'ENTRADA_INVALIDA', message: /rotaNotas/ })
  await falha(() => new via.NfseViaClient(certificados.pfx, certificados.senha, {}), {
    code: 'ENTRADA_INVALIDA',
    message: /ambiente/,
  })
})
