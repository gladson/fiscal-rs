'use strict'
// Testes da NFS-e Municipal no binding compilado. Rode depois de `napi build`:
//   node --test test/nfse-municipal.test.js
const assert = require('node:assert/strict')
const { test, before } = require('node:test')

const fiscal = require('../index.js')
const { criarCertificados, subir } = require('./ambiente-falso.js')

let certificados

before(() => {
  certificados = criarCertificados()
})

const emitInput = (cMun = '5300108', uf = 'DF') => ({
  emitente: {
    cnpj: '12345678000190',
    im: '12345678',
    razaoSocial: 'PRESTADOR FICTÍCIO LTDA',
    cMun,
    uf,
    optanteSimples: false,
  },
  rps: {
    numero: 10,
    serie: '1',
    tipo: 1,
    dataEmissao: '2026-12-20T10:00:00-03:00',
    tomador: {
      doc: '11222333000181',
      razaoSocial: 'TOMADOR EXEMPLO',
      email: 'tomador@exemplo.com.br',
    },
    servico: {
      valorCentavos: 150000,
      aliquotaIss: '2.00',
      issRetido: false,
      itemListaServico: '010101',
      codTributacaoMunicipio: '02916',
      cnae: '6201500',
      discriminacao: 'Serviço técnico de teste',
    },
  },
})

test('catálogo IBGE resolve Padrão Nacional, Nacional-Municipal e Municipais Tier 1', () => {
  const rj = fiscal.resolverMunicipioNfse('3304557')
  assert.equal(rj.tipo, 'padrao_nacional')

  const sp = fiscal.obterInfoProvedorNfse('3550308')
  assert.equal(sp.nome, 'São Paulo')
  assert.equal(sp.uf, 'SP')
  assert.equal(sp.destino.tipo, 'municipal')
  assert.equal(sp.destino.provedor, 'SAOPAULO')

  const santana = fiscal.resolverMunicipioNfse('3547304')
  assert.equal(santana.tipo, 'nacional_municipal')
  assert.equal(santana.provedor, 'Simpliss')

  const caragua = fiscal.resolverMunicipioNfse('3513801')
  assert.equal(caragua.tipo, 'municipal')
  assert.equal(caragua.provedor, 'Giss')
  assert.equal(caragua.aliquotaDividir100, true)

  const lista = fiscal.listarMunicipiosNfseSuportados()
  assert.ok(lista.length >= 25)

  assert.throws(() => fiscal.resolverMunicipioNfse('123'), { code: 'ENTRADA_INVALIDA' })
})

test('NfseMunicipalClient expõe capabilities, link e opera contra mock local (ISSNet / Giss / SAOPAULO)', async () => {
  const respostaEmit = '<GerarNfseResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>2026009</Numero><CodigoVerificacao>VER-09</CodigoVerificacao></InfNfse></Nfse></CompNfse></ListaNfse></GerarNfseResposta>'
  const srv = await subir(certificados, () => [200, respostaEmit, 'text/xml; charset=utf-8'])
  try {
    const cli = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '5300108',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })

    const caps = cli.capabilities()
    assert.equal(caps.provedor, 'ISSNet')
    assert.equal(caps.versao, '2.04')
    assert.equal(caps.emitirUnitario, true)
    assert.equal(caps.substituir, true)

    const out = await cli.emitir(emitInput('5300108', 'DF'))
    assert.equal(out.status, 'autorizado')
    assert.equal(out.numeroNfse, '2026009')
    assert.equal(out.codigoVerificacao, 'VER-09')
    assert.ok(out.link.includes('numero=2026009'))

    const link = cli.gerarLink({
      numeroNfse: '2026009',
      codigoVerificacao: 'VER-09',
      cnpjPrestador: '12345678000190',
      codigoMunicipio: '5300108',
    })
    assert.ok(link.includes('VER-09'))
  } finally {
    await srv.parar()
  }

  // Giss (Caraguatatuba): confere quirk aliquotaDividir100
  const srvGiss = await subir(certificados, () => [200, respostaEmit, 'text/xml; charset=utf-8'])
  try {
    const cliGiss = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '3513801',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srvGiss.url,
      caAdicionalPem: certificados.ca,
    })
    assert.equal(cliGiss.capabilities().provedor, 'Giss')
    await cliGiss.emitir(emitInput('3513801', 'SP'))
    assert.ok(srvGiss.pedidos[0].corpoBruto.includes('&lt;Aliquota&gt;0.0200&lt;/Aliquota&gt;'))
  } finally {
    await srvGiss.parar()
  }
})

test('NfseMunicipalClient rejeita município do Padrão Nacional ou configuração inválida', () => {
  assert.throws(
    () => new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '3304557',
      ambiente: '2',
    }),
    { code: 'MUNICIPIO_NAO_SUPORTADO' },
  )
  assert.throws(
    () => new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '5300108',
      ambiente: '9',
    }),
    { code: 'ENTRADA_INVALIDA' },
  )
})
