'use strict'
// Testes Node.js ponta a ponta do MDF-e 3.00 no binding compilado.
// Rode após `napi build`: node --test test/mdfe.test.js
const assert = require('node:assert/strict')
const http = require('node:http')
const { test, before } = require('node:test')
const zlib = require('node:zlib')

const fiscal = require('../index.js')
const { criarCertificados } = require('./ambiente-falso.js')

let certificados
let assinante

before(() => {
  certificados = criarCertificados()
  assinante = fiscal.loadCertificate(certificados.pfx, certificados.senha)
})

const amostraMdfe = () => ({
  ide: {
    cUf: '43',
    tpAmb: '2',
    tpEmit: '1',
    tpTransp: '1',
    serie: 1,
    nMdf: 123,
    modal: '1',
    dhEmi: '2026-06-04T09:30:00-03:00',
    tpEmis: '1',
    verProc: 'fiscalbr-napi-test',
    ufIni: 'RS',
    ufFim: 'SC',
    infMunCarrega: [{ cMun: '4314902', xMun: 'Porto Alegre' }],
    infPercurso: ['SC'],
    indCanalVerde: '1',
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
    infAntt: {
      rntrc: '12345678',
      infPag: [
        {
          xNome: 'Embarcador SA',
          doc: { type: 'cnpj', value: '11222333000181' },
          comp: [{ tpComp: '04', vComp: '1000.00' }],
          vContrato: '1000.00',
          indPag: '0',
          infBanc: { type: 'pix', pix: 'frete@exemplo.com.br' },
        },
      ],
    },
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
      {
        cMun: '4205407',
        xMun: 'Florianopolis',
        infNfe: ['43260312345678000190550010000001231123456780'],
      },
    ],
  },
  seg: [
    {
      infResp: { respSeg: '1' },
      nApol: 'APOL12345',
      nAver: ['AVER001'],
    },
  ],
  prodPred: {
    tpCarga: '05',
    xProd: 'Carga geral',
  },
  tot: {
    qNfe: 1,
    vCarga: 15000.0,
    cUnid: '01',
    qCarga: 1200.5,
  },
  lacres: ['LAC01'],
  autXml: ['11222333000181'],
  numericCode: '00000001',
})

function subirMockHttp(handler) {
  return new Promise((resolve) => {
    const pedidos = []
    const server = http.createServer((req, res) => {
      const chunks = []
      req.on('data', (c) => chunks.push(c))
      req.on('end', () => {
        const body = Buffer.concat(chunks).toString('utf8')
        pedidos.push({ path: req.url, body })
        const xmlResp = handler(req.url, body)
        res.writeHead(200, { 'Content-Type': 'application/soap+xml; charset=utf-8' })
        res.end(xmlResp)
      })
    })
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address()
      resolve({
        url: `http://127.0.0.1:${port}`,
        pedidos,
        parar: () => new Promise((r) => server.close(r)),
      })
    })
  })
}

test('gera chave de acesso, XML, QR Code, assinatura e validação estrutural do MDF-e 3.00', () => {
  const chave = fiscal.buildMdfeAccessKey({
    stateCode: '43',
    yearMonth: '2606',
    taxId: '12345678000190',
    series: 1,
    number: 123,
    emissionType: '1',
    numericCode: '00000001',
  })
  assert.equal(chave.key.length, 44)
  assert.equal(chave.numericCode, '00000001')

  const xml = fiscal.buildMdfeXml(amostraMdfe())
  assert.ok(xml.includes(`Id="MDFe${chave.key}"`))
  assert.ok(xml.includes('<seg>'))
  assert.ok(xml.includes('<prodPred>'))
  assert.ok(xml.includes('<infPag>'))

  const assinado = fiscal.signMdfeXmlWithAlgorithm(
    xml,
    assinante.privateKey,
    assinante.certificate,
    'sha1',
  )
  const comQr = fiscal.putMdfeQrCode(assinado)
  assert.ok(comQr.includes('<infMDFeSupl><qrCodMDFe>'))
  assert.ok(comQr.indexOf('</infMDFeSupl>') < comQr.indexOf('<Signature '))

  fiscal.validateMdfeXml(comQr)

  const digestMatch = comQr.match(/<DigestValue>([^<]+)<\/DigestValue>/)
  assert.ok(digestMatch)
  const prot = `<retMDFe versao="3.00"><protMDFe versao="3.00"><infProt><chMDFe>${chave.key}</chMDFe><digVal>${digestMatch[1]}</digVal><cStat>100</cStat><xMotivo>Autorizado</xMotivo></infProt></protMDFe></retMDFe>`
  const mdfeProc = fiscal.attachMdfeProtocol(comQr, prot)
  assert.ok(mdfeProc.startsWith('<mdfeProc '))
  assert.ok(mdfeProc.endsWith('</mdfeProc>'))
})

test('gera e assina os 7 eventos oficiais do MDF-e 3.00', () => {
  const chMdfe = '43260612345678000190580010000001231000000015'
  const nProt = '943260000000001'
  const header = {
    cOrgao: '43',
    tpAmb: '2',
    taxId: '12345678000190',
    chMdfe,
    dhEvento: '2026-06-04T10:00:00-03:00',
    nSeqEvento: 1,
  }
  const infPag = [
    {
      xNome: 'Pagador SA',
      doc: { type: 'cnpj', value: '11222333000181' },
      comp: [{ tpComp: '04', vComp: '500.00' }],
      vContrato: '500.00',
      indPag: '0',
      infBanc: { type: 'pix', pix: 'pix@exemplo.com.br' },
    },
  ]

  const eventos = [
    fiscal.buildMdfeCancelamentoXml(header, {
      nProt,
      xJust: 'Cancelamento de teste via binding Node.js',
    }),
    fiscal.buildMdfeEncerramentoXml(header, {
      nProt,
      dtEnc: '2026-06-05',
      cUf: '42',
      cMun: '4205407',
      indEncPorTerceiro: '1',
    }),
    fiscal.buildMdfeInclusaoCondutorXml(header, {
      xNome: 'Carlos Motorista',
      cpf: '12345678909',
    }),
    fiscal.buildMdfeInclusaoDfeXml(header, {
      nProt,
      cMunCarrega: '4314902',
      xMunCarrega: 'Porto Alegre',
      infDoc: [
        {
          cMunDescarga: '4205407',
          xMunDescarga: 'Florianopolis',
          chNfe: '43260312345678000190550010000001231123456780',
        },
      ],
    }),
    fiscal.buildMdfePagamentoOperacaoXml(header, {
      nProt,
      infViagens: { qtdViagens: 1, nroViagem: 1 },
      infPag,
    }),
    fiscal.buildMdfeConfirmacaoServicoXml(header, { nProt }),
    fiscal.buildMdfeAlteracaoPagamentoXml(header, { nProt, infPag }),
  ]

  assert.equal(eventos.length, 7)
  for (const evXml of eventos) {
    const signed = fiscal.signMdfeEventXmlWithAlgorithm(
      evXml,
      assinante.privateKey,
      assinante.certificate,
      'sha1',
    )
    assert.ok(signed.endsWith('</Signature></eventoMDFe>'))
  }

  const signedCanc = fiscal.signMdfeEventXmlWithAlgorithm(
    eventos[0],
    assinante.privateKey,
    assinante.certificate,
    'sha1',
  )
  const retEv = `<retEventoMDFe versao="3.00"><infEvento><cStat>135</cStat><xMotivo>Registrado</xMotivo><chMDFe>${chMdfe}</chMDFe><tpEvento>110111</tpEvento></infEvento></retEventoMDFe>`
  const procEv = fiscal.attachMdfeEventProtocol(signedCanc, retEv)
  assert.ok(procEv.startsWith('<procEventoMDFe '))
})

test('MdfeClient executa os 6 serviços SVRS via endpointOverride mock', async () => {
  const xml = fiscal.buildMdfeXml(amostraMdfe())
  const assinado = fiscal.putMdfeQrCode(
    fiscal.signMdfeXmlWithAlgorithm(xml, assinante.privateKey, assinante.certificate, 'sha1'),
  )
  const chMdfe = assinado.match(/Id="MDFe(\d{44})"/)[1]
  const digest = assinado.match(/<DigestValue>([^<]+)<\/DigestValue>/)[1]
  const docXml = '<mdfeProc versao="3.00"><MDFe/></mdfeProc>'
  const docZipB64 = zlib.gzipSync(Buffer.from(docXml, 'utf8')).toString('base64')

  const servidor = await subirMockHttp((reqPath, body) => {
    if (reqPath.includes('MDFeRecepcaoSinc')) {
      return `<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope"><soap:Body><retMDFe versao="3.00"><tpAmb>2</tpAmb><cUF>43</cUF><verAplic>MOCK</verAplic><cStat>100</cStat><xMotivo>Autorizado</xMotivo><protMDFe versao="3.00"><infProt><tpAmb>2</tpAmb><verAplic>MOCK</verAplic><chMDFe>${chMdfe}</chMDFe><dhRecbto>2026-06-04T09:30:05-03:00</dhRecbto><nProt>943260000000001</nProt><digVal>${digest}</digVal><cStat>100</cStat><xMotivo>Autorizado</xMotivo></infProt></protMDFe></retMDFe></soap:Body></soap:Envelope>`
    }
    if (reqPath.includes('MDFeRecepcaoEvento')) {
      const tpEv = (body.match(/<tpEvento>(\d+)<\/tpEvento>/) || [])[1] || '110112'
      return `<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope"><soap:Body><retEventoMDFe versao="3.00"><infEvento><tpAmb>2</tpAmb><verAplic>MOCK</verAplic><cOrgao>43</cOrgao><cStat>135</cStat><xMotivo>Evento registrado</xMotivo><chMDFe>${chMdfe}</chMDFe><tpEvento>${tpEv}</tpEvento><nSeqEvento>1</nSeqEvento><nProt>943260000000999</nProt></infEvento></retEventoMDFe></soap:Body></soap:Envelope>`
    }
    if (reqPath.includes('MDFeConsulta')) {
      return `<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope"><soap:Body><retConsSitMDFe versao="3.00"><tpAmb>2</tpAmb><verAplic>MOCK</verAplic><cStat>100</cStat><xMotivo>Autorizado</xMotivo><cUF>43</cUF></retConsSitMDFe></soap:Body></soap:Envelope>`
    }
    if (reqPath.includes('MDFeStatusServico')) {
      return `<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope"><soap:Body><retConsStatServMDFe versao="3.00"><tpAmb>2</tpAmb><verAplic>MOCK</verAplic><cStat>107</cStat><xMotivo>Servico em Operacao</xMotivo><cUF>43</cUF><tMed>1</tMed></retConsStatServMDFe></soap:Body></soap:Envelope>`
    }
    if (reqPath.includes('MDFeConsNaoEnc')) {
      return `<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope"><soap:Body><retConsMDFeNaoEnc versao="3.00"><tpAmb>2</tpAmb><verAplic>MOCK</verAplic><cStat>111</cStat><xMotivo>Encontrado</xMotivo><cUF>43</cUF><infMDFe><chMDFe>${chMdfe}</chMDFe><nProt>943260000000001</nProt></infMDFe></retConsMDFeNaoEnc></soap:Body></soap:Envelope>`
    }
    if (reqPath.includes('MDFeDistribuicaoDFe')) {
      return `<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope"><soap:Body><retDistDFeInt versao="1.00"><tpAmb>2</tpAmb><verAplic>MOCK</verAplic><cStat>138</cStat><xMotivo>Documento localizado</xMotivo><ultNSU>000000000000001</ultNSU><maxNSU>000000000000001</maxNSU><loteDistDFeInt><docZip NSU="000000000000001" schema="procMDFe_v3.00.xsd">${docZipB64}</docZip></loteDistDFeInt></retDistDFeInt></soap:Body></soap:Envelope>`
    }
    throw new Error(`rota inesperada: ${reqPath}`)
  })

  try {
    const client = new fiscal.MdfeClient(certificados.pfx, certificados.senha, {
      endpointOverride: servidor.url,
    })

    const rec = await client.recepcaoSinc(assinado, '2')
    assert.equal(rec.statusCode, '100')
    assert.ok(rec.mdfeProcXml && rec.mdfeProcXml.startsWith('<mdfeProc '))

    const st = await client.statusServico('RS', '2')
    assert.equal(st.statusCode, '107')

    const cons = await client.consultar(chMdfe, 'RS', '2')
    assert.equal(cons.statusCode, '100')

    const naoEnc = await client.consultarNaoEncerrados('12345678000190', 'RS', '2')
    assert.equal(naoEnc.itens.length, 1)
    assert.equal(naoEnc.itens[0].chMdfe, chMdfe)

    const dist = await client.distribuicaoDfe(
      '12345678000190',
      { kind: 'ultNsu', value: '0' },
      'RS',
      '2',
    )
    assert.equal(dist.statusCode, '138')
    assert.equal(dist.docs.length, 1)
    assert.equal(dist.docs[0].xml, docXml)

    const enc = await client.encerrar(
      {
        cOrgao: '43',
        tpAmb: '2',
        taxId: '12345678000190',
        chMdfe,
        dhEvento: '2026-06-05T10:00:00-03:00',
        nSeqEvento: 1,
      },
      {
        nProt: '943260000000001',
        dtEnc: '2026-06-05',
        cUf: '42',
        cMun: '4205407',
      },
      'RS',
      '2',
    )
    assert.equal(enc.statusCode, '135')
    assert.ok(enc.procEventoXml && enc.procEventoXml.startsWith('<procEventoMDFe '))
  } finally {
    await servidor.parar()
  }
})
