'use strict'
// Leitura de INI no binding compilado. Os arquivos são os mesmos dos testes do crate.
// Rode após `napi build`: node --test test/ini.test.js
const assert = require('node:assert/strict')
const { readFileSync } = require('node:fs')
const { join } = require('node:path')
const { test } = require('node:test')

const fiscal = require('../index.js')

const pasta = join(__dirname, '..', '..', 'fiscal-ini', 'tests', 'fixtures')
const arquivo = (nome) => readFileSync(join(pasta, `${nome}.ini`), 'utf8')

const CHAVE_NFE = '35270312345678000195550010000040211123456780'
const CHAVE_MDFE = '43260612345678000195580010000001231000000010'
const CHAVE_NFSE = '35503082212345678000195000000000001526080000000012'

/** Confere o erro estruturado e devolve o `Error`. */
function erroDe(funcao, ini, esperado) {
  let erro
  assert.throws(
    () => funcao(ini),
    (e) => {
      erro = e
      return e instanceof Error
    },
  )
  assert.equal(erro.code, 'INI_INVALIDO')
  for (const [nome, valor] of Object.entries(esperado)) {
    assert.equal(erro[nome], valor, `${nome}: ${erro.message}`)
  }
  return erro
}

/** Troca um trecho e devolve o arquivo novo com o número da linha trocada. */
function trocar(ini, de, para) {
  const posicao = ini.indexOf(de)
  assert.notEqual(posicao, -1, `${de} não está no arquivo`)
  return [ini.replace(de, para), ini.slice(0, posicao).split('\n').length]
}

/** O código numérico da chave é sorteado a cada montagem. */
const semSorteio = (xml) =>
  xml.replace(/Id="NFe\d{44}"/, '').replace(/<cNF>\d+<\/cNF>/, '').replace(/<cDV>\d<\/cDV>/, '')

test('NF-e e NFC-e: o objeto lido serve de entrada para buildInvoice', () => {
  for (const [nome, modelo] of [
    ['nfe', 'nfe'],
    ['nfce', 'nfce'],
  ]) {
    const dados = fiscal.parseNfeIni(arquivo(nome))
    assert.equal(dados.model, modelo)
    const direto = fiscal.nfeIniToXml(arquivo(nome))
    assert.match(direto.accessKey, /^\d{44}$/)
    assert.equal(semSorteio(fiscal.buildInvoice(dados).xml), semSorteio(direto.xml))
  }
  const nota = fiscal.parseNfeIni(arquivo('nfe'))
  assert.equal(nota.items[0].unitPrice, 10050)
  assert.equal(nota.items[0].description, 'Vergalhao de aco 10 mm = barra 12 m')
})

test('NF-e: aceita BOM e CRLF', () => {
  const ini = `\ufeff${arquivo('nfe').replaceAll('\n', '\r\n')}`
  assert.equal(fiscal.parseNfeIni(ini).number, 4021)
})

test('NF-e: erro com seção, chave e linha', () => {
  const [ini, linha] = trocar(arquivo('nfe'), 'vProd=1005,00', 'vProd=mil')
  const esperado = { secao: 'Produto001', chave: 'vProd', linha }
  for (const funcao of [fiscal.parseNfeIni, fiscal.nfeIniToXml]) {
    const erro = erroDe(funcao, ini, esperado)
    assert.equal(erro.message, `[Produto001].vProd (linha ${linha}): ${erro.motivo}`)
    assert.match(erro.motivo, /valor decimal inválido/)
  }
})

test('erro sem chave ou sem linha traz null', () => {
  erroDe(fiscal.parseNfeIni, '', { secao: 'Identificacao', chave: null, linha: null })
  const [ini, linha] = trocar(arquivo('nfe'), '[Produto001]', '[Desconhecida]\na=1\n[Produto001]')
  erroDe(fiscal.parseNfeIni, ini, { secao: 'Desconhecida', chave: null, linha })
})

const eventoNfe = (tipo, resto) =>
  `[EVENTO]\nidLote=15\ntpAmb=2\n[EVENTO001]\nCNPJCPF=12345678000195\nchNFe=${CHAVE_NFE}\n` +
  `dhEvento=11/03/2027 08:00:00\ntpEvento=${tipo}\n${resto}`

test('NF-e: cada tipo de evento preenche um só campo do detalhe', () => {
  const app = 'verAplic=ERP\n'
  const item = 'vIBS=0,29\nvCBS=8,80\n'
  const casos = [
    [110111, 'nProt=135270000000001\nxJust=Nota emitida com valor errado\n', 'cancelamento'],
    [
      110112,
      `${app}nProt=135270000000001\nxJust=Nota emitida com valor errado\nchNFeRef=${CHAVE_NFE}\n`,
      'cancelamentoSubstituicao',
    ],
    [110110, 'xCorrecao=O endereco correto e Rua B, 20\n', 'cartaCorrecao'],
    [210210, '', 'manifestacao'],
    [
      110140,
      `${app}dhEmi=10/03/2027 09:15:00\ntpNF=1\nIE=110042490114\n[DEST]\n` +
        'CNPJCPF=98765432000198\nUF=SP\nvNF=1202,61\nvICMS=189,9\nvST=0\n',
      'epec',
    ],
    [110150, `${app}tpAutor=1\ntpAutorizacao=1\n[autXML]\nCNPJCPF=11222333000181\n`, 'atorInteressado'],
    [
      110130,
      `${app}dhEntrega=12/03/2027 10:00:00\nnDoc=1\nxNome=Rui\nhashComprovante=YWJj\n` +
        'dhHashComprovante=12/03/2027 10:01:00\nlatGPS=-23.55\nlongGPS=-46.63\n',
      'comprovanteEntrega',
    ],
    [
      110192,
      `${app}dhTentativaEntrega=12/03/2027 10:00:00\ntpMotivo=1\nhashTentativaEntrega=YWJj\n` +
        'dhHashTentativaEntrega=12/03/2027 10:01:00\n',
      'insucessoEntrega',
    ],
    [110131, `${app}nProtEvento=135270000000009\n`, 'cancelamentoEntrega'],
    [110001, `${app}tpEventoAut=112110\nnProtEvento=135270000000009\n`, 'cancelamentoRtc'],
    [112110, `${app}indQuitacao=1\n`, 'pagamentoIntegral'],
    [112150, `${app}dPrevEntrega=20/03/2027\n`, 'previsaoEntrega'],
    [211128, `${app}indAceitacao=0\n`, 'aceitacao'],
    [
      211110,
      `${app}[gCredPres001]\nvBC=100\n[gIBS001]\ncCredPres=01\npCredPres=1,25\nvCredPres=1,25\n`,
      'creditoPresumido',
    ],
    [112120, `${app}[gConsumo001]\n${item}qtde=2,5\nunidade=KG\n`, 'itens'],
  ]
  const lidos = {}
  for (const [tipo, resto, campo] of casos) {
    const lote = fiscal.parseNfeEventoIni(eventoNfe(tipo, resto))
    assert.equal(lote.idLote, '15')
    const [evento] = lote.eventos
    assert.equal(evento.tpEvento, tipo)
    assert.equal(evento.tpAmb, '2')
    assert.equal(evento.chNfe, CHAVE_NFE)
    assert.equal(evento.dhEvento, '2027-03-11T08:00:00-03:00')
    const preenchidos = Object.keys(evento.detalhe).filter((c) => evento.detalhe[c] != null)
    assert.deepEqual(preenchidos, [campo], String(tipo))
    lidos[campo] = evento.detalhe[campo]
  }
  assert.equal(lidos.cancelamento.nProt, '135270000000001')
  assert.deepEqual([lidos.epec.vNf, lidos.epec.vIcms, lidos.epec.vSt], [120261, 18990, 0])
  assert.deepEqual({ ...lidos.comprovanteEntrega.local }, { latGps: '-23.55', longGps: '-46.63' })
  assert.equal(lidos.previsaoEntrega.dPrevEntrega, '2027-03-20')
  assert.equal(lidos.creditoPresumido.itens[0].gIbs.pCredPres, '1.2500')
  assert.equal(lidos.itens.itens[0].vIbs, 29)
  assert.equal(lidos.itens.itens[0].quantidade, '2.5000')
})

test('NF-e: evento sem suporte', () => {
  erroDe(fiscal.parseNfeEventoIni, eventoNfe(999999, ''), {
    secao: 'EVENTO001',
    chave: 'tpEvento',
    linha: 8,
  })
})

test('MDF-e: o objeto lido serve de entrada para buildMdfeXml', () => {
  const ini = arquivo('mdfe_rodoviario')
  const dados = fiscal.parseMdfeIni(ini)
  assert.equal(dados.ide.nMdf, 123)
  assert.equal(dados.infDoc.infMunDescarga.length, 2)
  const xml = fiscal.mdfeIniToXml(ini)
  assert.match(xml, /<vCarga>15000\.00<\/vCarga>/)
  assert.equal(fiscal.buildMdfeXml(dados), xml)
})

test('MDF-e: erro com seção, chave e linha', () => {
  const [ini, linha] = trocar(arquivo('mdfe_rodoviario'), 'tara=8000', 'tara=oito')
  for (const funcao of [fiscal.parseMdfeIni, fiscal.mdfeIniToXml]) {
    erroDe(funcao, ini, { secao: 'veicTracao', chave: 'tara', linha })
  }
})

test('MDF-e: os sete eventos servem de entrada para buildMdfeEventXml', () => {
  const pagamento =
    '[infPag001]\nCNPJCPF=98765432000198\nvContrato=1620,50\nindPag=1\n[Comp001001]\ntpComp=04\n' +
    'vComp=1620,50\n[infPrazo001001]\nnParcela=001\ndVenc=04/07/2026\nvParcela=1620,50\n' +
    '[infBanc001]\nPIX=frete@example.com\n'
  const nProt = 'nProt=943260000000001\n'
  const casos = [
    [110111, `${nProt}xJust=Manifesto emitido com dados errados\n`, 'cancelamento'],
    [110112, `${nProt}dtEnc=05/06/2026\ncUF=41\ncMun=4106902\n`, 'encerramento'],
    [110114, 'xNome=Lauro Prado\nCPF=12345678909\n', 'inclusao_condutor'],
    [
      110115,
      `${nProt}cMunCarrega=4314902\nxMunCarrega=Porto Alegre\n[infDoc0001]\ncMunDescarga=4106902\n` +
        `xMunDescarga=Curitiba\nchNFe=43260312345678000195550010000001231123456780\n`,
      'inclusao_dfe',
    ],
    [110116, `${nProt}[infViagens]\nqtdViagens=3\nnroViagem=1\n${pagamento}`, 'pagamento_operacao'],
    [110117, nProt, 'confirmacao_servico'],
    [110118, `${nProt}${pagamento}`, 'alteracao_pagamento'],
  ]
  for (const [tipo, resto, nome] of casos) {
    const evento = fiscal.parseMdfeEventoIni(
      `[EVENTO001]\ncOrgao=43\ntpAmb=2\nCNPJCPF=12345678000195\nchMDFe=${CHAVE_MDFE}\n` +
        `dhEvento=04/06/2026 10:30:00\nnSeqEvento=1\ntpEvento=${tipo}\n${resto}`,
    )
    assert.equal(evento.detalhe.tipo, nome)
    assert.equal(evento.header.chMdfe, CHAVE_MDFE)
    const xml = fiscal.buildMdfeEventXml(evento)
    assert.ok(xml.includes(`<tpEvento>${tipo}</tpEvento>`), xml)
  }
  erroDe(fiscal.parseMdfeEventoIni, '[EVENTO001]\ntpAmb=3\n', { secao: 'EVENTO001' })
})

test('NFS-e Nacional: o objeto lido serve de entrada para buildNfseNacionalDpsXml', () => {
  for (const nome of ['nfse_nacional', 'nfse_nacional_grupos']) {
    const { dps, substituicao } = fiscal.parseNfseNacionalIni(arquivo(nome))
    assert.equal(substituicao != null, nome === 'nfse_nacional_grupos')
    const direto = fiscal.nfseNacionalIniToXml(arquivo(nome))
    assert.deepEqual({ ...fiscal.buildNfseNacionalDpsXml(dps, substituicao) }, { ...direto })
    assert.match(direto.id, /^DPS\d+$/)
  }
  const { dps } = fiscal.parseNfseNacionalIni(arquivo('nfse_nacional'))
  assert.equal(dps.valores.vServ, '1500.00')
  assert.equal(dps.prest.doc.cnpj, '12345678000195')
  assert.equal(dps.valores.trib.totTrib.valores.vTotTribFed, '188.30')
})

test('NFS-e Nacional: erro com seção, chave e linha', () => {
  const [ini, linha] = trocar(arquivo('nfse_nacional'), 'ValorServicos=1500,00', 'ValorServicos=')
  erroDe(fiscal.parseNfseNacionalIni, ini, { secao: 'Valores', chave: 'ValorServicos', linha })
  const [outro, onde] = trocar(arquivo('nfse_nacional'), 'pAliq=5', 'pAliq=5,123')
  erroDe(fiscal.nfseNacionalIniToXml, outro, { secao: 'tribMun', chave: 'pAliq', linha: onde })
})

test('NFS-e municipal: dinheiro em centavos inteiros', () => {
  const { emitente, rps } = fiscal.parseNfseMunicipalIni(arquivo('nfse_municipal'))
  assert.equal(emitente.cMun, '3106200')
  assert.equal(emitente.optanteSimples, true)
  assert.equal(rps.numero, 312)
  assert.equal(rps.servico.valorCentavos, 150000)
  assert.equal(rps.servico.valorDeducoesCentavos, 29)
  assert.equal(rps.servico.aliquotaIss, '2.50')
  assert.equal(rps.servico.ibscbs.cClassTrib, '000001')
  const [ini, linha] = trocar(arquivo('nfse_municipal'), 'Aliquota=2,5', 'Aliquota=250')
  erroDe(fiscal.parseNfseMunicipalIni, ini, { secao: 'Valores', chave: 'Aliquota', linha })
})

test('NFS-e: cancelamento municipal ou nacional', () => {
  const municipal = fiscal.parseNfseCancelamentoIni(
    '[CancelarNFSe]\nNumeroNFSe=312\nCodCancelamento=2\nMotCancelamento=Servico nao prestado\n' +
      'CodMunicipio=3106200\n',
  )
  assert.equal(municipal.nacional ?? null, null)
  assert.equal(municipal.municipal.cMun, '3106200')
  assert.equal(municipal.municipal.dados.numeroNfse, '312')

  const { nacional } = fiscal.parseNfseCancelamentoIni(
    `[CancelarNFSe]\nChaveNFSe=${CHAVE_NFSE}\ntpAmb=2\nverAplic=ERP\ndhEvento=13/08/2026 09:00:00\n` +
      'CNPJCPF=12345678000195\nCodCancelamento=1\nMotCancelamento=Erro na emissao da nota\n',
  )
  assert.equal(nacional.detalhe.cancelamento.cMotivo, '1')
  assert.match(fiscal.buildNfseNacionalEventoXml(nacional), /<e101101>/)

  erroDe(fiscal.parseNfseCancelamentoIni, '[CancelarNFSe]\nChaveNFSe=123\n', {
    secao: 'CancelarNFSe',
    chave: 'ChaveNFSe',
    linha: 2,
  })
})
