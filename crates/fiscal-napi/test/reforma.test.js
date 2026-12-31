'use strict'
// Campos da reforma e funções de IBS e CBS no binding compilado. Rode depois de `napi build`:
//   node --test test/reforma.test.js
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { test } = require('node:test')

const fiscal = require('../index.js')

const CHAVE = '35260112345678000195550010000000011000000010'

/** Nota fictícia de dois itens com IBS e CBS calculados. */
const nota = (mudar = () => {}) => {
  const { itens, total } = fiscal.calcularIbsCbs('2027-03-01', [
    { cst: '000', cClassTrib: '000001', base: 100000 },
    { cst: '200', cClassTrib: '200034', base: 100000 },
  ])
  const endereco = {
    street: 'Rua Um',
    streetNumber: '1',
    district: 'Centro',
    cityCode: '1302603',
    cityName: 'Manaus',
    stateCode: 'AM',
    zipCode: '69000000',
  }
  const n = {
    schemaVersion: 'pL010',
    model: 'nfe',
    environment: 'homologation',
    issuedAt: '2027-03-01T10:00:00-03:00',
    issuer: {
      ...endereco,
      taxId: '12345678000195',
      stateTaxId: '123456789',
      companyName: 'Empresa de Teste',
      taxRegime: 'normal',
    },
    recipient: { ...endereco, taxId: '98765432000198', name: 'Cliente de Teste' },
    items: itens.map((ibsCbs, i) => ({
      itemNumber: i + 1,
      productCode: '001',
      description: 'Produto',
      ncm: '84713012',
      cfop: '5102',
      unitOfMeasure: 'UN',
      quantity: 1,
      unitPrice: 100000,
      totalPrice: 100000,
      icmsCst: '41',
      icmsRate: 0,
      icmsAmount: 0,
      pisCst: '07',
      cofinsCst: '07',
      ibsCbs,
    })),
    ibsCbsTot: total,
    payments: [{ method: '01', amount: 200000 }],
  }
  mudar(n)
  return n
}

test('calcula pelos códigos e a conferência não aponta nada', () => {
  const n = nota()
  assert.equal(n.items[0].ibsCbs.gIbsCbs.gCbs.vCbs, '104.00')
  assert.equal(n.items[1].ibsCbs.gIbsCbs.gCbs.vCbs, '41.60')
  assert.equal(n.ibsCbsTot.gCbsVCbs, '145.60')
  assert.deepEqual(fiscal.conferirNfe(n), [])
})

test('recusa o código que exige um grupo não calculado', () => {
  const calcular = () => fiscal.calcularIbsCbs('2027-03-01', [{ cst: '620', cClassTrib: '620001', base: 1 }])
  assert.throws(calcular, /620001/)
  assert.throws(() => fiscal.calcularIbsCbs('01/03/2027', []))
})

test('aponta a divergência com item, regra e rejeição', () => {
  const errada = nota((n) => (n.items[0].ibsCbs.gIbsCbs.gCbs.vCbs = '104.02'))
  const [d] = fiscal.conferirNfe(errada)
  assert.deepEqual([d.item, d.regra, d.rejeicao], [1, 'UB67-10', 1069])
  assert.match(d.motivo, /104\.00/)
})

test('valorTotal confere vItem e vNFTot, que rtcByDate cumpre', () => {
  assert.notDeepEqual(fiscal.conferirNfe(nota(), true), [])
  const porData = nota((n) => (n.calculationMethod = 'rtcByDate'))
  assert.deepEqual(fiscal.conferirNfe(porData, true), [])
})

/** Cada campo novo e o trecho que ele gera. */
const CAMPOS = [
  ['tpNfDebito', (n) => Object.assign(n, { purposeCode: 6, tpNfDebito: '03' }), '<tpNFDebito>03</tpNFDebito>'],
  ['tpNfCredito', (n) => Object.assign(n, { purposeCode: 5, tpNfCredito: '01' }), '<tpNFCredito>01</tpNFCredito>'],
  ['cIndOp', (n) => (n.cIndOp = '010104'), '<cIndOp>010104</cIndOp>'],
  [
    'pgtoVinc',
    (n) => (n.pgtoVinc = [{ idTransacao: 'E123', tpMeioPgto: '17', cnpjReceb: '12345678000195', cnpjBasePsp: '12345678' }]),
    'idTransacao="E123"',
  ],
  ['tpRegimeIbsCbs', (n) => (n.issuer.tpRegimeIbsCbs = '1'), '<tpRegimeIBSCBS>1</tpRegimeIBSCBS>'],
  ['isufEmit', (n) => (n.issuer.isufEmit = '123456789'), '<ISUFEmit>123456789</ISUFEmit>'],
  ['idAdicional', (n) => (n.issuer.idAdicional = '12345678909'), '<gIdentificacaoAdicional>'],
  ['cIndOpCn', (n) => (n.issuer.cIndOpCn = '1'), '<cIndOpCN>1</cIndOpCN>'],
  ['cCibObra', (n) => (n.recipient.cCibObra = '123456789012'), '<cCIBObra>123456789012</cCIBObra>'],
  ['nDpi', (n) => (n.items[0].nDpi = '202612345678901'), '<nDPI>202612345678901</nDPI>'],
  [
    'valorLiquido',
    (n) => n.items.forEach((i) => (i.valorLiquido = { vUnComLiq: '900.00', vProdLiq: 90000 })),
    '<vProdLiqTot>1800.00</vProdLiqTot>',
  ],
  ['cAtivSn', (n) => (n.items[0].cAtivSn = '01'), '<cAtivSN>01</cAtivSN>'],
  ['identProd', (n) => (n.items[0].identProd = { tpIdentProd: '05', cIdentProd: ['SERIE1'] }), '<cIdentProd>SERIE1</cIdentProd>'],
  ['vIcmsPrevisto', (n) => (n.items[0].vIcmsPrevisto = 1000), '<ICMSPrevistoPagtoAntecip>'],
  [
    'dfeReferenciados',
    (n) => {
      n.items[0].dfeReferenciado = { chaveAcesso: CHAVE, nItem: '1', indRefPerda: '3' }
      n.items[0].dfeReferenciados = [{ chaveAcesso: CHAVE, nItem: '2' }]
    },
    '<indRefPerda>3</indRefPerda>',
  ],
  ['pagAntecipado', (n) => (n.items[0].pagAntecipado = { refNfe: [CHAVE] }), '<gPagAntecipado>'],
  [
    'gTribSn',
    (n) => (n.items[0].ibsCbs.gTribSn = { gCbsSn: { aliquota: '1.20', valor: '12.00' } }),
    '<vCBSSN>12.00</vCBSSN>',
  ],
]

for (const [campo, mudar, trecho] of CAMPOS) {
  test(`${campo} sai no pL010 e não sai no pL009`, () => {
    const { xml } = fiscal.buildInvoice(nota(mudar))
    assert.ok(xml.includes(trecho), `falta ${trecho}`)
    const antiga = nota((n) => {
      mudar(n)
      delete n.schemaVersion
    })
    assert.ok(!fiscal.buildInvoice(antiga).xml.includes(trecho), `${trecho} no pL009`)
  })
}

test('soIbsCbs tira ICMS, PIS e COFINS', () => {
  assert.match(fiscal.buildInvoice(nota()).xml, /<PIS>/)
  const { xml } = fiscal.buildInvoice(nota((n) => n.items.forEach((i) => (i.soIbsCbs = true))))
  assert.doesNotMatch(xml, /<ICMS>|<PIS>|<COFINS>/)
})

test('icmsVBc informa a base do ICMS no item e no total', () => {
  const bases = (icmsVBc) => {
    const n = nota((n) => Object.assign(n.items[0], { icmsCst: '20', icmsModBc: 3, icmsRedBc: 2000 }))
    if (icmsVBc !== undefined) n.items[0].icmsVBc = icmsVBc
    const { xml } = fiscal.buildInvoice(n)
    return [/<ICMS20>.*?<vBC>([^<]*)</, /<ICMSTot><vBC>([^<]*)</].map((padrao) => xml.match(padrao)[1])
  }
  assert.deepEqual(bases(80000), ['800.00', '800.00'])
  assert.deepEqual(bases(undefined), ['1000.00', '1000.00'])
  assert.deepEqual(bases(null), ['1000.00', '1000.00'])
})

test('faturamentoDiretoSemSt tira a ST do vNF só quando pedido', () => {
  const vNF = (opcao, tpOp = '2') => {
    const n = nota((n) => {
      Object.assign(n.items[0], {
        icmsCst: '10',
        icmsModBc: 3,
        icmsModBcSt: 4,
        icmsVBcSt: 100000,
        icmsPIcmsSt: 1200,
        icmsVIcmsSt: 12000,
        veicProd: Object.fromEntries(
          (
            'tpOp chassi cCor xCor pot cilin pesoL pesoB nSerie tpComb nMotor cmt dist anoMod anoFab tpPint ' +
            'tpVeic espVeic vin condVeic cMod cCorDenatran lota tpRest'
          )
            .split(' ')
            .map((campo) => [campo, '1']),
        ),
      })
      n.items[0].veicProd.tpOp = tpOp
      if (opcao !== undefined) n.faturamentoDiretoSemSt = opcao
    })
    return fiscal.buildInvoice(n).xml.match(/<vNF>([^<]*)</)[1]
  }
  assert.equal(vNF(undefined), '2120.00')
  assert.equal(vNF(false), '2120.00')
  assert.equal(vNF(true), '2000.00')
  assert.equal(vNF(true, '1'), '2120.00')
})

test('mei sai com CRT 4 e CSOSN e recusa o grupo IBSCBS', () => {
  const mei = (mudar = () => {}) =>
    nota((n) => {
      n.issuer.taxRegime = 'mei'
      delete n.ibsCbsTot
      n.items.forEach((i) => {
        i.icmsCst = '102'
        i.cfop = '5102'
        delete i.ibsCbs
      })
      mudar(n)
    })
  const { xml } = fiscal.buildInvoice(mei())
  assert.match(xml, /<CRT>4<\/CRT>.*<CSOSN>102<\/CSOSN>/)
  assert.doesNotMatch(xml, /IBSCBS/)
  assert.deepEqual(fiscal.conferirNfe(mei(), true), [])

  const [erro] = fiscal.conferirNfe(mei((n) => (n.items[0].cfop = '5101')))
  assert.deepEqual([erro.regra, erro.rejeicao], ['N12a-90', 337])
  const comGrupo = mei((n) => (n.items[0].ibsCbs = nota().items[0].ibsCbs))
  assert.throws(() => fiscal.buildInvoice(comGrupo), /MEI \(CRT 4\) não informa o grupo IBSCBS/)
  assert.throws(() => fiscal.buildInvoice(mei((n) => (n.issuer.taxRegime = 'MEI'))), /MEI/)
})

test('addInfPaa inclui o grupo uma vez só', () => {
  const dados = { cnpjPaa: '12345678000195', signatureValue: 'YXNz', modulus: 'bW9k', exponent: 'AQAB' }
  const xml = fiscal.addInfPaa(fiscal.buildInvoice(nota()).xml, dados)
  assert.match(xml, /<infPAA>.*<CNPJPAA>12345678000195<\/CNPJPAA>/)
  assert.throws(() => fiscal.addInfPaa(xml, dados), /infPAA/)
})

test('conferirNfse lê a NFS-e nacional devolvida', () => {
  const arquivo = path.join(__dirname, '../../fiscal-ibscbs/tests/dados/nfse_102.xml')
  const xml = fs.readFileSync(arquivo, 'utf8')
  assert.deepEqual(fiscal.conferirNfse(xml), [])
  const errada = xml.replace(/<vCBS>[^<]*<\/vCBS>/, '<vCBS>1.00</vCBS>')
  assert.notEqual(errada, xml)
  assert.ok(fiscal.conferirNfse(errada).length > 0)
  assert.throws(() => fiscal.conferirNfse('<outro/>'), /NFS-e nacional/)
})

test('motor completo: base NF-e, redução BC, devolução, crédito presumido, compra gov, monofasia e IS', () => {
  const vBc = fiscal.calcularBaseNfeIbsCbs('2027-03-01', {
    vProd: 100000,
    vFrete: 5000,
    vDesc: 3000,
    vIs: 6000,
    vIcms: 18000,
  })
  assert.equal(vBc, 90000)

  const gov = fiscal.calcularIbsCbsComContexto(
    '2027-03-01',
    { documento: 'nfe', tpEnteGov: '1' },
    [{ cst: '000', cClassTrib: '000001', base: 100000 }],
  )
  assert.equal(gov.itens[0].gIbsCbs.gCbs.gRed.pRedAliq, '0.0000')
  assert.ok(gov.itens[0].gTribCompraGov)

  const esp = fiscal.calcularIbsCbs('2027-03-01', [
    {
      cst: '000',
      cClassTrib: '000003',
      base: 100000,
      devolucaoCbs: 1000,
      creditoPresumido: { cCredPres: '11', percentualIbs: 500 },
    },
    {
      cst: '550',
      cClassTrib: '550001',
      base: 100000,
      tributacaoRegular: { cstReg: '200', cClassTribReg: '200034' },
    },
    {
      cst: '620',
      cClassTrib: '620001',
      base: 0,
      monofasia: {
        padrao: { quantidade: 1000000, adRemIbs: 12500, adRemCbs: 7500 },
        diferimento: { pDifIbs: 200000, pDifCbs: 100000 },
      },
    },
  ])
  assert.equal(esp.itens[0].gIbsCbs.vIbs, '0.50')
  assert.equal(esp.itens[0].gIbsCbs.gCbs.gDevTrib.vDevTrib, '10.00')
  assert.equal(esp.itens[1].gTribRegular.vTribRegCbs, '41.60')
  assert.equal(esp.itens[2].gIbsCbsMono.vTotIbsMonoItem, '100.00')
  assert.equal(esp.total.gMonoVIbsMono, '125.00')

  const mono = fiscal.calcularMonofasia({
    padrao: { quantidade: 1000000, adRemIbs: 12500, adRemCbs: 7500 },
  })
  assert.equal(mono.vTotIbsMonoItem, '125.00')

  const is = fiscal.calcularImpostoSeletivo({
    cstIs: '000',
    cClassTribIs: '000001',
    base: 100000,
    aliquotaAdValorem: 50000,
    unidadeTributavel: 'LT',
    quantidadeTributavel: 100000,
    aliquotaEspecifica: 15000,
  })
  assert.equal(is.vAdValorem, 5000)
  assert.equal(is.vEspecifico, 1500)
  assert.equal(is.vIs, 6500)
  assert.equal(is.isData.vIs, '65.00')

  const isTot = fiscal.totalizarImpostoSeletivo([
    { cstIs: '000', cClassTribIs: '000001', base: 100000, aliquotaAdValorem: 50000 },
    { cstIs: '000', cClassTribIs: '000002', unidadeTributavel: 'LT', quantidadeTributavel: 100000, aliquotaEspecifica: 15000 },
  ])
  assert.equal(isTot.vIs, '65.00')
})
