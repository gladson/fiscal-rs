'use strict'
// PDFs, leitura de XML e conferência de assinatura no binding compilado. Rode depois de
// `napi build`: node --test test/pdf.test.js
const assert = require('node:assert/strict')
const { test, before } = require('node:test')

const fiscal = require('../index.js')
const { criarCertificados } = require('./ambiente-falso.js')

const LOGO = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
  'base64',
)

let assinante

before(() => {
  const { pfx, senha } = criarCertificados()
  assinante = fiscal.loadCertificate(pfx, senha)
})

const endereco = {
  street: 'Rua Um',
  streetNumber: '1',
  district: 'Centro',
  cityCode: '1302603',
  cityName: 'Manaus',
  stateCode: 'AM',
  zipCode: '69000000',
}

const nota = (model) => ({
  model,
  environment: 'homologation',
  series: 1,
  number: 123,
  issuedAt: '2026-10-05T10:00:00-04:00',
  issuer: {
    ...endereco,
    taxId: '12345678000195',
    stateTaxId: '123456789',
    companyName: 'Oficina & Peças Ltda',
    taxRegime: 'normal',
  },
  recipient: { ...endereco, taxId: '98765432000198', name: 'Cliente de Teste' },
  items: [
    {
      itemNumber: 1,
      productCode: '001',
      description: 'Produto',
      ncm: '84713012',
      cfop: '5102',
      unitOfMeasure: 'UN',
      quantity: 2,
      unitPrice: 5000,
      totalPrice: 10000,
      icmsCst: '00',
      icmsRate: 1800,
      icmsAmount: 1800,
      pisCst: '07',
      cofinsCst: '07',
    },
  ],
  payments: [{ method: '01', amount: 10000 }],
})

const manifesto = () => ({
  ide: {
    cUf: '43',
    tpAmb: '2',
    tpEmit: '1',
    serie: 1,
    nMdf: 123,
    modal: '1',
    dhEmi: '2026-06-04T09:30:00-03:00',
    tpEmis: '1',
    verProc: 'teste',
    ufIni: 'RS',
    ufFim: 'SC',
    infMunCarrega: [{ cMun: '4314902', xMun: 'Porto Alegre' }],
  },
  emit: {
    taxId: '12345678000190',
    ie: '1234567890',
    xNome: 'Transportadora Exemplo LTDA',
    enderEmit: {
      xLgr: 'Av. Brasil',
      nro: '1000',
      xBairro: 'Centro',
      cMun: '4314902',
      xMun: 'Porto Alegre',
      cep: '90000000',
      uf: 'RS',
    },
  },
  modal: {
    type: 'rodo',
    veicTracao: {
      placa: 'ABC1D23',
      tara: 8000,
      condutor: [{ xNome: 'Joao Silva', cpf: '12345678909' }],
      tpRod: '06',
      tpCar: '02',
      uf: 'RS',
    },
  },
  infDoc: {
    infMunDescarga: [
      { cMun: '4205407', xMun: 'Florianopolis', infNfe: ['43260312345678000190550010000001231123456780'] },
    ],
  },
  tot: { qNfe: 1, vCarga: 15000.0, cUnid: '01', qCarga: 1200.5 },
  numericCode: '00000001',
})

const NFSE = `<CompNfse><Nfse><InfNfse><Numero>9</Numero><CodigoVerificacao>XYZ</CodigoVerificacao>
  <DataEmissao>2026-10-05T10:30:00</DataEmissao><Servico><Valores><ValorServicos>100.00</ValorServicos></Valores>
  <Discriminacao>Suporte</Discriminacao><CodigoMunicipio>3552205</CodigoMunicipio></Servico>
  <PrestadorServico><RazaoSocial>Oficina Ltda</RazaoSocial></PrestadorServico></InfNfse></Nfse></CompNfse>`

const nfe = () => fiscal.buildInvoice(nota('nfe')).xml
const nfce = () => fiscal.buildInvoice(nota('nfce')).xml
const mdfe = () => fiscal.buildMdfeXml(manifesto())

const conferirPdf = (pdf) => {
  assert.ok(Buffer.isBuffer(pdf))
  assert.equal(pdf.subarray(0, 5).toString('latin1'), '%PDF-')
  assert.match(pdf.subarray(-10).toString('latin1'), /%%EOF\s*$/)
  assert.ok(pdf.length > 1500, `PDF com ${pdf.length} bytes`)
}

/** Largura e altura da primeira página, em pontos. */
const tamanho = (pdf) => {
  const caixa = /\/MediaBox \[0 0 ([\d.]+) ([\d.]+)\]/.exec(pdf.toString('latin1'))
  return [Number(caixa[1]), Number(caixa[2])]
}

test('gera o DANFE com todas as opções', () => {
  conferirPdf(fiscal.gerarDanfePdf(nfe()))
  conferirPdf(fiscal.gerarDanfePdf(nfe(), null))
  const semLogo = fiscal.gerarDanfePdf(nfe(), { orientacao: 'paisagem', logo: undefined })
  const [largura, altura] = tamanho(semLogo)
  assert.ok(largura > altura)
  const completo = fiscal.gerarDanfePdf(nfe(), {
    orientacao: 'paisagem',
    modelo: 'rtc',
    logo: LOGO,
    canhoto: false,
    cancelada: true,
    marcaDagua: 'CÓPIA',
  })
  conferirPdf(completo)
  assert.ok(completo.includes('/Subtype /Image'))
  assert.ok(!semLogo.includes('/Subtype /Image'))
})

test('gera o DANFCE em cada papel', () => {
  const larguras = ['80mm', '58mm', 'a4'].map((papel) => {
    const pdf = fiscal.gerarDanfcePdf(nfce(), { papel, logo: LOGO, via: 'Via do consumidor' })
    conferirPdf(pdf)
    return Math.round((tamanho(pdf)[0] * 25.4) / 72)
  })
  assert.deepEqual(larguras, [80, 58, 210])
  const resumido = fiscal.gerarDanfcePdf(nfce(), { itens: false })
  assert.ok(tamanho(resumido)[1] < tamanho(fiscal.gerarDanfcePdf(nfce()))[1])
})

test('gera o DAMDFE e o DANFSe', () => {
  conferirPdf(fiscal.gerarDamdfePdf(mdfe()))
  const deitado = fiscal.gerarDamdfePdf(mdfe(), {
    orientacao: 'paisagem',
    logo: LOGO,
    documentos: false,
    encerrado: true,
    cancelado: false,
    marcaDagua: 'CÓPIA',
  })
  conferirPdf(deitado)
  assert.ok(tamanho(deitado)[0] > tamanho(deitado)[1])

  conferirPdf(fiscal.gerarDanfsePdf(NFSE))
  const completo = fiscal.gerarDanfsePdf(NFSE, {
    logo: LOGO,
    municipio: 'Sorocaba / SP',
    urlConsulta: 'https://nfse.exemplo.sp.gov.br/XYZ',
    canhoto: true,
    cancelada: true,
    substituida: true,
    marcaDagua: 'CÓPIA',
  })
  conferirPdf(completo)
  assert.ok(completo.includes('/Subtype /Image'))
})

test('o erro traz o código e o campo', () => {
  const xml = nfe()
  const cupom = nfce()
  const casos = [
    [() => fiscal.gerarDanfePdf('<NFe'), { code: 'XML_INVALIDO' }],
    [() => fiscal.gerarDanfcePdf(xml), { code: 'XML_INVALIDO' }],
    [() => fiscal.gerarDanfePdf(cupom), { code: 'XML_INVALIDO', message: /modelo 65/ }],
    [() => fiscal.gerarDamdfePdf(xml), { code: 'XML_INVALIDO' }],
    [() => fiscal.gerarDanfsePdf(xml), { code: 'XML_INVALIDO' }],
    [() => fiscal.gerarDanfePdf(xml, { logo: Buffer.from('nada') }), { code: 'LOGO_INVALIDO' }],
    [() => fiscal.gerarDanfePdf(xml, { logo: 'logo.png' }), { code: 'ENTRADA_INVALIDA', campo: 'logo' }],
    [() => fiscal.gerarDanfePdf(xml, { orientacao: 'deitado' }), { code: 'ENTRADA_INVALIDA', campo: 'orientacao' }],
    [() => fiscal.gerarDanfePdf(xml, { modelo: 'novo' }), { code: 'ENTRADA_INVALIDA', campo: 'modelo' }],
    [() => fiscal.gerarDanfcePdf(cupom, { papel: '76mm' }), { code: 'ENTRADA_INVALIDA', campo: 'papel' }],
    [() => fiscal.gerarDamdfePdf(xml, { encerrado: 'sim' }), { code: 'ENTRADA_INVALIDA', campo: 'encerrado' }],
    // Nome errado não passa em silêncio: a nota sairia sem a marca de cancelada.
    [() => fiscal.gerarDanfePdf(xml, { cancelado: true }), { code: 'ENTRADA_INVALIDA', message: /cancelado/ }],
    [() => fiscal.gerarDanfsePdf(NFSE, 'a4'), { code: 'ENTRADA_INVALIDA', campo: 'opcoes' }],
  ]
  for (const [gerar, esperado] of casos) {
    assert.throws(gerar, (e) => {
      assert.ok(e instanceof Error)
      const { message, ...resto } = esperado
      for (const [nome, valor] of Object.entries(resto)) assert.equal(e[nome], valor, `${gerar}: ${e.message}`)
      if (message) assert.match(e.message, message)
      return true
    })
  }
})

test('a nota lida monta o mesmo XML, com outro cNF', () => {
  const semSorteio = (xml) =>
    xml.replace(/Id="NFe\d{44}"/, '').replace(/<cNF>\d+<\/cNF>/, '').replace(/<cDV>\d<\/cDV>/, '')
  for (const xml of [nfe(), nfce()]) {
    const lida = fiscal.parseNfeXml(xml)
    assert.equal(lida.invoice.issuer.companyName, 'Oficina & Peças Ltda')
    assert.equal(lida.totals.vNf, 10000)
    assert.equal(lida.itemDetails[0].icmsGroup, 'ICMS00')
    assert.equal(lida.protocol, null)
    assert.ok(xml.includes(`Id="NFe${lida.accessKey}"`))
    assert.equal(semSorteio(fiscal.buildInvoice(lida.invoice).xml), semSorteio(xml))
  }
})

test('o manifesto lido monta o mesmo XML', () => {
  const xml = mdfe()
  const lido = fiscal.parseMdfeXml(xml)
  assert.equal(lido.mdfe.ide.nMdf, 123)
  assert.equal(lido.vCarga, 1500000)
  assert.equal(fiscal.buildMdfeXml(lido.mdfe), xml)
})

test('o erro de leitura diz o que falta', () => {
  assert.throws(() => fiscal.parseNfeXml(mdfe()), { code: 'DOCUMENTO_ERRADO' })
  assert.throws(() => fiscal.parseMdfeXml(nfe()), { code: 'DOCUMENTO_ERRADO' })
  assert.throws(() => fiscal.parseNfeXml('<NFe>'), { code: 'XML_INVALIDO' })
  const semEmitente = nfe().replace(/<emit>.*<\/emit>/s, '')
  assert.throws(() => fiscal.parseNfeXml(semEmitente), { code: 'CAMPO_AUSENTE', campo: 'infNFe/emit' })
})

test('confere a assinatura', () => {
  const assinada = fiscal.signXml(nfe(), assinante.privateKey, assinante.certificate)
  const { signatures } = fiscal.verifyXmlSignature(assinada)
  assert.equal(signatures.length, 1)
  assert.equal(signatures[0].signedElement, 'infNFe')
  assert.equal(signatures[0].signatureAlgorithm, 'sha1')
  assert.match(signatures[0].referenceId, /^NFe\d{44}$/)
  assert.match(signatures[0].certificate.validUntil, /^\d{4}-\d{2}-\d{2}$/)

  const alterada = assinada.replace('Rua Um', 'Rua Dois')
  assert.throws(() => fiscal.verifyXmlSignature(alterada), { code: 'ASSINATURA_INVALIDA' })
  assert.throws(() => fiscal.verifyXmlSignature(nfe()), { code: 'ASSINATURA_INVALIDA' })
  assert.throws(() => fiscal.verifyXmlSignature('<a>'), { code: 'XML_INVALIDO' })
})
