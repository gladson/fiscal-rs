'use strict'
// Testes da NFS-e Nacional no binding compilado. Rode depois de `napi build`:
//   node --test test/nfse-nacional.test.js
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { test, before } = require('node:test')
const zlib = require('node:zlib')

const nfse = require('../index.js')
const { criarCertificados, subir } = require('./ambiente-falso.js')

const CHAVE = '35503082212345678000190000000000000126121234567890'
const ID_DPS = 'DPS355030821234567800019000001000000000000001'
let certificados
let assinante

before(() => {
  certificados = criarCertificados()
  assinante = nfse.loadCertificate(certificados.pfx, certificados.senha)
})

/** DPS fictícia: nenhum dado é de uma empresa ou serviço real. */
const dps = (mudar = () => {}) => {
  const d = {
    ide: {
      tpAmb: '2',
      dhEmi: '2026-12-20T10:00:00-03:00',
      verAplic: 'teste-1.0',
      serie: '1',
      nDps: 1,
      dCompet: '2026-12-20',
      tpEmit: '1',
      finNfse: '0',
      cLocEmi: '3550308',
    },
    prest: {
      doc: { cnpj: '12345678000190' },
      xNome: 'PRESTADOR FICTÍCIO',
      regTrib: { opSimpNac: '1', regEspTrib: '0' },
    },
    indDest: '0',
    serv: { cLocPrestacao: '3550308', cTribNac: '010101', xDescServ: 'Serviço de teste' },
    valores: {
      vServ: '100.00',
      trib: { tribMun: { tribIssqn: '1', tpRetIssqn: '1', pAliq: '5.00' }, indTotTrib: '0' },
    },
  }
  mudar(d)
  return d
}

const evento = (detalhe, mudar = {}) => ({
  tpAmb: '2',
  verAplic: 'teste-1.0',
  dhEvento: '2026-12-21T11:00:00-03:00',
  autor: { cnpj: '12345678000190' },
  chNfse: CHAVE,
  detalhe,
  ...mudar,
})
const cancelamento = { cancelamento: { cMotivo: '2', xMotivo: 'Serviço não prestado' } }

const gerar = (mudar, substituicao) => nfse.buildNfseNacionalDpsXml(dps(mudar), substituicao)
const assinar = (funcao, xml, algoritmo = 'sha1') =>
  nfse[funcao](xml, assinante.privateKey, assinante.certificate, algoritmo)
const assinarDps = (xml, algoritmo) => assinar('signNfseNacionalDpsXmlWithAlgorithm', xml, algoritmo)
const assinarEvento = (xml, algoritmo) => assinar('signNfseNacionalEventoXmlWithAlgorithm', xml, algoritmo)
const dpsAssinada = () => assinarDps(gerar().xml)
const eventoAssinado = () => assinarEvento(nfse.buildNfseNacionalEventoXml(evento(cancelamento)))

const compactar = (xml) => zlib.gzipSync(xml).toString('base64')
const abrir = (base64) => zlib.gunzipSync(Buffer.from(base64, 'base64')).toString('utf8')
const NOTA = `<NFSe><infNFSe Id="NFS${CHAVE}"><xLocEmi>São Paulo</xLocEmi></infNFSe></NFSe>`
const EVENTO = `<evento><infEvento Id="EVT${CHAVE}101101001"/></evento>`
const emitida = [201, { idDps: ID_DPS, chaveAcesso: CHAVE, nfseXmlGZipB64: compactar(NOTA) }]

const configurar = (url, extra = {}) => ({
  ambiente: '2',
  urlBase: url,
  caAdicionalPem: certificados.ca,
  tempoTotalMs: 10000,
  ...extra,
})
const criar = (classe, url, extra) =>
  new nfse[classe](certificados.pfx, certificados.senha, configurar(url, extra))

/** Sobe o servidor falso, executa e devolve o resultado com os pedidos feitos. */
async function com(classe, responder, executar, extra) {
  const servidor = await subir(certificados, responder)
  try {
    const resultado = await executar(criar(classe, servidor.url, extra))
    return { resultado, pedidos: servidor.pedidos }
  } finally {
    await servidor.parar()
  }
}
const sefin = (...args) => com('NfseNacionalClient', ...args)
const adn = (...args) => com('NfseAdnClient', ...args)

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

test('gera a DPS com o identificador e os dados informados', () => {
  const { xml, id } = gerar((d) => {
    d.toma = { doc: { cpf: '12345678909' }, xNome: 'TOMADOR & FILHOS' }
    d.ibscbs = {
      indFinal: '0', cIndOp: '010101', cst: '000', cClassTrib: '000001',
      gIbscbs: { cstReg: '000', cClassTribReg: '000001' },
    }
  })
  assert.equal(id, ID_DPS)
  for (const trecho of [
    'versao="1.02"',
    `Id="${ID_DPS}"`,
    '<vServ>100.00</vServ>',
    '<CPF>12345678909</CPF><xNome>TOMADOR &amp; FILHOS</xNome>',
    '<gTribRegular><CSTReg>000</CSTReg><cClassTribReg>000001</cClassTribReg></gTribRegular>',
  ]) {
    assert.ok(xml.includes(trecho), `falta ${trecho}`)
  }
  assert.ok(!xml.includes('<subst>'))
  // Número acima de 32 bits, que cabe no leiaute.
  assert.ok(gerar((d) => { d.ide.nDps = 123456789012345 }).xml.includes('<nDPS>123456789012345</nDPS>'))
})

test('endereço no exterior e valor abaixo de 1 seguem o leiaute', () => {
  const comEndereco = (mudar = () => {}) =>
    gerar((d) => {
      const exterior = { cPais: 'PT', cEnd: '1200-093', xCidade: 'Lisboa', xEst: 'Lisboa' }
      mudar(exterior)
      d.toma = {
        doc: { nif: 'PT501442600' },
        xNome: 'CLIENTE DO EXTERIOR',
        end: { exterior, xLgr: 'Rua do Carmo', nro: '8', xBairro: 'Chiado' },
      }
      d.valores.vServ = '0.50'
    }).xml
  const xml = comEndereco()
  assert.ok(
    xml.includes(
      '<endExt><cPais>PT</cPais><cEndPost>1200-093</cEndPost><xCidade>Lisboa</xCidade>' +
        '<xEstProvReg>Lisboa</xEstProvReg></endExt>',
    ),
  )
  assert.ok(xml.includes('<vServ>0.50</vServ>'))
  assert.throws(() => comEndereco((e) => delete e.cEnd), /cEndPost/)
})

test('gera a DPS que substitui outra nota', async () => {
  const { xml } = gerar(undefined, { chSubstda: CHAVE, cMotivo: '99', xMotivo: 'Erro na descrição' })
  assert.ok(xml.includes(
    `<subst><chSubstda>${CHAVE}</chSubstda><cMotivo>99</cMotivo><xMotivo>Erro na descrição</xMotivo></subst>`,
  ))
  await falha(() => gerar(undefined, { chSubstda: CHAVE, cMotivo: '99' }), {
    code: 'ENTRADA_INVALIDA',
    campo: 'xMotivo',
  })
})

test('gera os oito eventos do contribuinte', () => {
  const papeis = [['prestador', '202201', '202205'], ['tomador', '203202', '203206'], ['intermediario', '204203', '204207']]
  for (const [codigo, detalhe] of [
    ['101101', cancelamento],
    ['101103', { solicitacaoAnaliseFiscal: cancelamento.cancelamento }],
    ...papeis.map(([papel, codigo]) => [codigo, { confirmacao: { papel } }]),
    ...papeis.map(([papel, , codigo]) => [codigo, { rejeicao: { papel, cMotivo: '1' } }]),
  ]) {
    const xml = nfse.buildNfseNacionalEventoXml(evento(detalhe))
    assert.ok(xml.includes(`Id="PRE${CHAVE}${codigo}"`), xml)
    assert.ok(xml.includes(`<e${codigo}>`), xml)
  }
})

test('assina a DPS e o evento com os dois algoritmos', () => {
  const { xml } = gerar()
  const pedido = nfse.buildNfseNacionalEventoXml(evento(cancelamento))
  for (const algoritmo of ['sha1', 'sha256']) {
    for (const [assinado, id] of [
      [assinarDps(xml, algoritmo), ID_DPS],
      [assinarEvento(pedido, algoritmo), `PRE${CHAVE}101101`],
    ]) {
      assert.ok(assinado.includes(`<Reference URI="#${id}">`))
      assert.ok(assinado.includes(`rsa-${algoritmo}"`))
    }
  }
  assert.throws(() => assinarDps(xml, 'md5'))
  assert.throws(() => assinarEvento(xml))
})

test('dados errados são recusados com o nome do campo', async () => {
  const code = 'ENTRADA_INVALIDA'
  // Centavos no lugar do texto decimal.
  await falha(() => gerar((d) => { d.valores.vServ = 10000 }), { code, campo: 'valores.vServ' })
  await falha(() => gerar((d) => { d.valores.vServ = '100,00' }), { code, campo: 'valores.vServ' })
  await falha(() => gerar((d) => { d.valores.trib.tribMun.pAliq = '5.5' }), { code, campo: 'valores.trib.tribMun.pAliq' })
  // Um campo com nome errado não pode sumir em silêncio.
  await falha(() => gerar((d) => { d.valores.vDesc = '1.00' }), { code, message: /vDesc/ })
  await falha(() => gerar((d) => { d.ide.nDps = 1.5 }), { code, campo: 'ide.nDps' })
  await falha(() => gerar((d) => { d.ide.nDps = -1 }), { code, campo: 'ide.nDps' })
  await falha(() => gerar((d) => { d.ide.dhEmi = '20/12/2026' }), { code, campo: 'ide.dhEmi' })
  await falha(() => gerar((d) => { delete d.prest.regTrib }), { code, message: /regTrib/ })
  await falha(() => gerar((d) => { d.prest.doc = {} }), { code, campo: 'prest.doc' })
  await falha(() => gerar((d) => { d.prest.doc = { cnpj: '12345678000190', cpf: '12345678909' } }), { code })
  await falha(() => nfse.buildNfseNacionalEventoXml(evento({})), { code, campo: 'detalhe' })
  await falha(() => nfse.buildNfseNacionalEventoXml(evento({ ...cancelamento, confirmacao: { papel: 'tomador' } })), { code })
  await falha(() => nfse.buildNfseNacionalEventoXml(evento(cancelamento, { chNfse: '1' })), { code, campo: 'chNfse' })
})

test('os códigos do index.d.ts são aceitos e os outros não', async () => {
  const tipos = fs.readFileSync(path.join(__dirname, '..', 'index.d.ts'), 'utf8')
  const declarados = (tipo, campo) => {
    const corpo = tipos.split(`export interface ${tipo} {`)[1].split('\n}')[0]
    const linha = corpo.split('\n').find((l) => new RegExp(`^${campo}\\??:`).test(l.trim()))
    return linha.match(/'\w+'/g).map((c) => c.slice(1, -1))
  }
  const naDps = (mudar) => (v) => gerar((d) => mudar(d, v))
  const noEvento = (detalhe, mudar) => (v) => nfse.buildNfseNacionalEventoXml(evento(detalhe(v), mudar?.(v)))
  const xMotivo = 'Descrição do motivo'
  for (const [tipo, campo, executar] of [
    ['NfseNacionalIde', 'tpAmb', naDps((d, v) => { d.ide.tpAmb = v })],
    ['NfseNacionalIde', 'tpEmit', naDps((d, v) => { d.ide.tpEmit = v })],
    ['NfseNacionalIde', 'finNfse', naDps((d, v) => { d.ide.finNfse = v })],
    ['NfseNacionalDps', 'indDest', naDps((d, v) => { d.indDest = v })],
    ['NfseNacionalSubstituicao', 'cMotivo', (v) => gerar(undefined, { chSubstda: CHAVE, cMotivo: v, xMotivo })],
    ['NfseNacionalEvento', 'tpAmb', noEvento(() => cancelamento, (tpAmb) => ({ tpAmb }))],
    ['NfseNacionalMotivoCancelamento', 'cMotivo', noEvento((cMotivo) => ({ cancelamento: { cMotivo, xMotivo } }))],
    ['NfseNacionalConfirmacao', 'papel', noEvento((papel) => ({ confirmacao: { papel } }))],
    ['NfseNacionalRejeicao', 'papel', noEvento((papel) => ({ rejeicao: { papel, cMotivo: '1' } }))],
    ['NfseNacionalRejeicao', 'cMotivo', noEvento((cMotivo) => ({ rejeicao: { papel: 'tomador', cMotivo, xMotivo } }))],
    ['NfseNacionalConfiguracao', 'ambiente', (ambiente) => criar('NfseNacionalClient', 'https://localhost', { ambiente })],
  ]) {
    for (const codigo of declarados(tipo, campo)) assert.ok(executar(codigo), `${tipo}.${campo} ${codigo}`)
    await falha(() => executar('zz'), { code: 'ENTRADA_INVALIDA' })
  }
})

test('emite a DPS com autenticação mútua', async () => {
  const xml = dpsAssinada()
  const { resultado, pedidos } = await sefin(() => emitida, (c) => c.emitirDps(xml))
  assert.deepEqual(resultado, { chave: CHAVE, xml: NOTA, alertas: [], resposta: emitida[1] })
  assert.equal(pedidos.length, 1)
  const [{ metodo, rota, corpo, cliente }] = pedidos
  assert.deepEqual([metodo, rota, cliente], ['POST', '/nfse', 'cliente'])
  assert.equal(abrir(corpo.dpsXmlGZipB64), xml)
})

test('registra e consulta o evento', async () => {
  const xml = eventoAssinado()
  const { resultado, pedidos } = await sefin(
    () => [200, { eventoXmlGZipB64: compactar(EVENTO) }],
    async (c) => [
      await c.registrarEvento(xml),
      await c.consultarEvento(CHAVE, '101101'),
      await c.consultarEvento(CHAVE, '101101', 1),
    ],
  )
  for (const { xml: recebido } of resultado) assert.equal(recebido, EVENTO)
  assert.deepEqual(pedidos.map((p) => `${p.metodo} ${p.rota}`), [
    `POST /nfse/${CHAVE}/eventos`,
    `GET /nfse/${CHAVE}/eventos/101101/1`,
    `GET /nfse/${CHAVE}/eventos/101101/1`,
  ])
  assert.equal(abrir(pedidos[0].corpo.pedidoRegistroEventoXmlGZipB64), xml)
})

test('consulta a nota e a DPS, e devolve null quando não existem', async () => {
  const consultar = async (c) => [
    await c.consultarNfse(CHAVE),
    await c.consultarDps(ID_DPS),
    await c.dpsGerouNfse(ID_DPS),
  ]
  const achou = await sefin(() => [200, emitida[1]], consultar)
  assert.equal(achou.resultado[0].xml, NOTA)
  assert.equal(achou.resultado[1].chave, CHAVE)
  assert.equal(achou.resultado[2], true)
  assert.deepEqual(achou.pedidos.map((p) => `${p.metodo} ${p.rota}`), [
    `GET /nfse/${CHAVE}`,
    `GET /dps/${ID_DPS}`,
    `HEAD /dps/${ID_DPS}`,
  ])
  const vazio = await sefin(() => [404, { erro: { codigo: 'E1', descricao: 'Não localizada' } }], consultar)
  assert.deepEqual(vazio.resultado, [null, null, false])
  // Um 404 sem motivo pode ser um endereço errado.
  await sefin(() => [404, {}], (c) => falha(() => c.consultarDps(ID_DPS), { code: 'HTTP_INESPERADO', http: 404 }))
})

test('envio sem resposta conclusiva não se repete e traz o identificador', async () => {
  const xml = dpsAssinada()
  for (const responder of [() => null, () => [500, {}], () => [201, 'isto não é JSON'], () => [201, '']]) {
    const { pedidos } = await sefin(
      responder,
      (c) => falha(() => c.emitirDps(xml), { code: 'ENVIO_INCERTO', identificador: ID_DPS }),
      { tempoTotalMs: 1500 },
    )
    assert.equal(pedidos.length, 1)
  }
  const id = `PRE${CHAVE}101101`
  await sefin(() => [503, ''], (c) =>
    falha(() => c.registrarEvento(eventoAssinado()), { code: 'ENVIO_INCERTO', identificador: id }))
})

test('rejeição traz os motivos e a resposta', async () => {
  const corpo = {
    idDPS: ID_DPS,
    erros: [
      { Codigo: 'E0714', Descricao: 'Erro na assinatura', Complemento: 'detalhe' },
      { codigo: 'E1235', descricao: 'Falha no esquema' },
    ],
  }
  await sefin(() => [400, corpo], (c) => falha(() => c.emitirDps(dpsAssinada()), {
    code: 'REJEICAO',
    http: 400,
    mensagens: [
      { codigo: 'E0714', descricao: 'Erro na assinatura', complemento: 'detalhe' },
      { codigo: 'E1235', descricao: 'Falha no esquema' },
    ],
    resposta: corpo,
    message: /E0714 Erro na assinatura/,
  }))
})

test('consultas com falha têm códigos diferentes', async () => {
  const consultar = (esperado) => (c) => falha(() => c.consultarNfse(CHAVE), esperado)
  await sefin(() => [503, { aviso: 'manutenção' }], consultar({
    code: 'HTTP_INESPERADO',
    http: 503,
    resposta: { aviso: 'manutenção' },
  }))
  await sefin(() => [200, 'isto não é JSON'], consultar({ code: 'RESPOSTA_ILEGIVEL' }))
  await sefin(() => [200, emitida[1]], consultar({ code: 'LIMITE_RESPOSTA' }), { limiteResposta: 50 })
  await sefin(() => null, consultar({ code: 'SEM_RESPOSTA' }), { tempoTotalMs: 700 })
})

test('recebe os documentos do ADN', async () => {
  const lote = {
    StatusProcessamento: 'DOCUMENTOS_LOCALIZADOS',
    TipoConsulta: 'CnpjBase',
    LoteDFe: [
      { NSU: 7, ChaveAcesso: CHAVE, TipoDocumento: 'NFSE', ArquivoXml: compactar(NOTA) },
      { NSU: 5000000000, ChaveAcesso: CHAVE, TipoDocumento: 'EVENTO', TipoEvento: 'CANCELAMENTO', ArquivoXml: compactar(EVENTO) },
    ],
  }
  const { resultado, pedidos } = await adn(() => [200, lote], async (c) => [
    await c.distribuirDfe(0),
    await c.distribuirDfe(5000000000, { cnpj: '12345678000190', lote: false }),
    await c.eventosDaNfse(CHAVE),
  ])
  const [recebido] = resultado
  assert.equal(recebido.ultimoNsu, 5000000000)
  assert.equal(recebido.tipoConsulta, 'CnpjBase')
  assert.deepEqual(recebido.documentos.map((d) => [d.nsu, d.tipo, d.xml]), [
    [7, 'NFSE', NOTA],
    [5000000000, 'EVENTO', EVENTO],
  ])
  assert.deepEqual(pedidos.map((p) => p.rota), [
    '/DFe/0',
    '/DFe/5000000000?cnpjConsulta=12345678000190&lote=false',
    `/NFSe/${CHAVE}/Eventos`,
  ])
})

test('ADN sem documentos, com recusa e com o primeiro NSU do dia', async () => {
  const vazio = {
    StatusProcessamento: 'NENHUM_DOCUMENTO_LOCALIZADO',
    Erros: [{ Codigo: 'E2220', Descricao: 'Nenhum documento localizado' }],
  }
  const { resultado } = await adn(() => [404, vazio], async (c) => [await c.distribuirDfe(9), await c.primeiroNsu('2026-12-20')])
  assert.deepEqual(resultado[0].documentos, [])
  assert.equal(resultado[0].ultimoNsu, undefined)
  assert.equal(resultado[0].mensagens[0].codigo, 'E2220')
  assert.equal(resultado[1], null)

  const primeiro = { StatusProcessamento: 'DOCUMENTOS_LOCALIZADOS', PrimeiroNSU: 42 }
  const dia = await adn(() => [200, primeiro], (c) => c.primeiroNsu('2026-12-20'))
  assert.equal(dia.resultado, 42)
  assert.equal(dia.pedidos[0].rota, '/DFe/PrimeiroNSU/2026-12-20')

  const recusa = { StatusProcessamento: 'REJEICAO', Erros: [{ Codigo: 'E2245', Descricao: 'Sem procuração' }] }
  await adn(() => [400, recusa], (c) => falha(() => c.distribuirDfe(1), {
    code: 'REJEICAO',
    mensagens: [{ codigo: 'E2245', descricao: 'Sem procuração' }],
  }))
})

test('rotas e campos podem ser trocados sem nova versão', async () => {
  const contrato = { rotaEmissao: '/v3/notas', pedidoDps: '/envio/dps', respostaChave: '/dados/chave', respostaNfse: '/dados/nota' }
  const { resultado, pedidos } = await sefin(
    () => [200, { dados: { chave: CHAVE, nota: compactar(NOTA) } }],
    (c) => c.emitirDps(dpsAssinada()),
    { contrato },
  )
  assert.equal(resultado.chave, CHAVE)
  assert.equal(pedidos[0].rota, '/v3/notas')
  assert.equal(typeof pedidos[0].corpo.envio.dps, 'string')
})

test('nada é enviado quando a conexão, o documento ou o parâmetro não serve', async () => {
  const code = 'ENTRADA_INVALIDA'
  const { pedidos } = await sefin(() => emitida, async (c) => {
    await falha(() => c.emitirDps(gerar().xml), { code, campo: 'Signature' })
    await falha(() => c.emitirDps(assinarDps(gerar((d) => { d.ide.tpAmb = '1' }).xml)), { code, campo: 'tpAmb' })
    await falha(() => c.registrarEvento(dpsAssinada()), { code })
    await falha(() => c.consultarNfse('123'), { code, campo: 'chave' })
    await falha(() => c.consultarEvento(CHAVE, '101101', -1), { code, campo: 'sequencia' })
  })
  assert.equal(pedidos.length, 0)
  const doAdn = await adn(() => emitida, async (c) => {
    await falha(() => c.distribuirDfe(-1), { code, campo: 'nsu' })
    await falha(() => c.distribuirDfe(1.5), { code, campo: 'nsu' })
    await falha(() => c.distribuirDfe(1, { cnpjj: '1' }), { code, message: /cnpjj/ })
    await falha(() => c.distribuirDfe(1, { cnpj: '1' }), { code, campo: 'cnpj' })
    await falha(() => c.primeiroNsu('20/12/2026'), { code, campo: 'data' })
  })
  assert.equal(doAdn.pedidos.length, 0)
  // Servidor com certificado de uma CA desconhecida.
  const estranho = await sefin(
    () => emitida,
    (c) => falha(() => c.emitirDps(dpsAssinada()), { code: 'SEM_CONEXAO' }),
    { caAdicionalPem: undefined },
  )
  assert.equal(estranho.pedidos.length, 0)
})

test('configuração errada é recusada ao criar o cliente', async () => {
  const code = 'ENTRADA_INVALIDA'
  const url = 'https://localhost'
  for (const classe of ['NfseNacionalClient', 'NfseAdnClient']) {
    await falha(() => new nfse[classe](certificados.pfx, 'outra', configurar(url)), { code: 'CERTIFICADO' })
    await falha(() => criar(classe, 'http://localhost'), { code, campo: 'urlBase' })
    await falha(() => criar(classe, url, { tempoTotalMs: -1 }), { code, campo: 'tempoTotalMs' })
    await falha(() => criar(classe, url, { contrato: { rotaNotas: '/x' } }), { code, message: /rotaNotas/ })
    await falha(() => new nfse[classe](certificados.pfx, certificados.senha, {}), { code, message: /ambiente/ })
  }
})

test('baixa o PDF do DANFSE e consulta os seis parâmetros municipais', async () => {
  const pdf = Buffer.from('%PDF-1.4\n%danfse\n%%EOF')
  const danfse = await sefin(() => [200, pdf, 'application/pdf'], (c) => c.obterDanfse(CHAVE))
  assert.ok(Buffer.isBuffer(danfse.resultado))
  assert.deepEqual(danfse.resultado, pdf)
  assert.equal(danfse.pedidos[0].rota, `/danfse/${CHAVE}`)

  await sefin(
    () => [200, 'nao e pdf', 'text/plain'],
    (c) => falha(() => c.obterDanfse(CHAVE), { code: 'RESPOSTA_ILEGIVEL' }),
  )

  const corpo = { aderente: true }
  const { resultado, pedidos } = await sefin(
    () => [200, corpo],
    async (c) => [
      await c.consultarParametros('3550308', { tipo: 'convenio' }),
      await c.consultarParametros('3550308', { tipo: 'aliquota', cTribNac: '010101', competencia: '2026-12' }),
      await c.consultarParametros('3550308', { tipo: 'historico_aliquota', cTribNac: '010101' }),
      await c.consultarParametros('3550308', { tipo: 'regimes_especiais', cTribNac: '010101', competencia: '2026-12-01' }),
      await c.consultarParametros('3550308', { tipo: 'retencoes', competencia: '2026-12' }),
      await c.consultarParametros('3550308', { tipo: 'beneficios', nBm: '12345678901234', competencia: '2026-12' }),
    ],
  )
  assert.equal(resultado.length, 6)
  for (const r of resultado) assert.deepEqual(r, { cMun: '3550308', resposta: corpo })
  assert.deepEqual(pedidos.map((p) => p.rota), [
    '/parametros_municipais/3550308/convenio',
    '/parametros_municipais/3550308/010101/aliquota?competencia=2026-12',
    '/parametros_municipais/3550308/010101/historicoaliquota',
    '/parametros_municipais/3550308/010101/regimesespeciais?competencia=2026-12-01',
    '/parametros_municipais/3550308/retencoes?competencia=2026-12',
    '/parametros_municipais/3550308/beneficios?nBM=12345678901234&competencia=2026-12',
  ])
})

test('parseia XML <NFSe> e <evento> e gera novos blocos da DPS 1.02', () => {
  const { xml } = gerar((d) => {
    d.serv.obra = { cObra: 'OBRA-2026' }
    d.serv.infoCompl = { xInfComp: 'Obs complementar' }
    d.valores.vDescCondIncond = { vDescIncond: '5.00' }
    d.valores.trib.tribMun.bm = { nBm: '12345678901234', pRedBcBm: '10.00' }
    d.valores.trib.totTrib = { simplesNacional: '6.00' }
    delete d.valores.trib.indTotTrib
  })
  assert.ok(xml.includes('<obra><cObra>OBRA-2026</cObra></obra>'))
  assert.ok(xml.includes('<infoCompl><xInfComp>Obs complementar</xInfComp></infoCompl>'))
  assert.ok(xml.includes('<vDescCondIncond><vDescIncond>5.00</vDescIncond></vDescCondIncond>'))
  assert.ok(xml.includes('<pTotTribSN>6.00</pTotTribSN>'))

  const nfseXml = `<NFSe versao="1.02"><infNFSe Id="NFS${CHAVE}"><nNFSe>77</nNFSe><xLocEmi>São Paulo</xLocEmi><valores><vBC>100.00</vBC><vISSQN>5.00</vISSQN><vLiq>100.00</vLiq></valores></infNFSe></NFSe>`
  const parsed = nfse.parseNfseNacionalXml(nfseXml)
  assert.equal(parsed.chave, CHAVE)
  assert.equal(parsed.numero, '77')
  assert.equal(parsed.valores.vIssqn, '5.00')

  const evXml = `<evento versao="1.02"><infEvento Id="EVT${CHAVE}101101001"><nSeqEvento>1</nSeqEvento><pedRegEvento versao="1.02"><infPedReg Id="PRE${CHAVE}101101"><chNFSe>${CHAVE}</chNFSe><e101101><xDesc>Cancelamento</xDesc><cMotivo>2</cMotivo></e101101></infPedReg></pedRegEvento></infEvento></evento>`
  const parsedEv = nfse.parseNfseNacionalEventoXml(evXml)
  assert.equal(parsedEv.codigoEvento, '101101')
  assert.equal(parsedEv.nSeqEvento, 1)
})
