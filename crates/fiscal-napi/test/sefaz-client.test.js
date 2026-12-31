'use strict'
// Contrato e validação de parâmetros dos métodos recém-expostos no SefazClient.
// Rode depois de `napi build`: node --test test/sefaz-client.test.js
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { test } = require('node:test')

const { SefazClient } = require('../index.js')

const CHAVE_VALIDA = '35260112345678000195550010000000011000000010'
const PFX_PATH = path.join(
  __dirname,
  '../../../tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx',
)

const novoCliente = () => new SefazClient(fs.readFileSync(PFX_PATH), 'minhasenha')

const METODOS_ESPERADOS = [
  'authorizeContingency',
  'authorizeBatch',
  'authorizeBatchCompressed',
  'authorizeBatchNfce',
  'eventBatch',
  'manifestBatch',
  'conciliacao',
  'prorrogacao',
  'consultSituation',
  'inutilizeParsed',
  'rtcImportacaoZfm',
  'rtcRouboPerdaFornecedor',
  'rtcFornecimentoNaoRealizado',
  'rtcSolApropCredPresumido',
  'rtcDestinoConsumoPessoal',
  'rtcRouboPerdaAdquirente',
  'rtcImobilizacaoItem',
  'rtcApropriacaoCreditoComb',
  'rtcApropriacaoCreditoBens',
]

test('SefazClient expõe todos os 19 novos métodos de contingência, lotes, consultas e RTC', () => {
  const client = novoCliente()
  for (const metodo of METODOS_ESPERADOS) {
    assert.equal(typeof client[metodo], 'function', `método ausente no SefazClient: ${metodo}`)
  }
})

test('authorizeContingency valida XML vazio e UF sem rede', async () => {
  const client = novoCliente()
  await assert.rejects(() => client.authorizeContingency('SP', 'homologation', '', '1'), /signedXml/)
  await assert.rejects(
    () => client.authorizeContingency('XX', 'homologation', '<NFe/>', '1'),
    /XX|state|UF/i,
  )
})

test('authorizeBatch* rejeita lote vazio ou acima de 50 documentos sem rede', async () => {
  const client = novoCliente()
  await assert.rejects(() => client.authorizeBatch('SP', 'homologation', [], '1'), /At least one/i)
  await assert.rejects(
    () => client.authorizeBatchCompressed('SP', 'homologation', [], '1'),
    /At least one/i,
  )
  await assert.rejects(
    () => client.authorizeBatchNfce('SP', 'homologation', [], '1'),
    /At least one/i,
  )
  const loteGrande = Array.from({ length: 51 }, () => '<NFe/>')
  await assert.rejects(() => client.authorizeBatch('SP', 'homologation', loteGrande, '1'), /50/)
})

test('consultSituation e inutilizeParsed validam parâmetros sem rede', async () => {
  const client = novoCliente()
  await assert.rejects(
    () => client.consultSituation('SP', 'homologation', '123'),
    /Chave de acesso inválida/,
  )
  await assert.rejects(
    () => client.consultSituation('XX', 'homologation', CHAVE_VALIDA),
    /XX|state|UF/i,
  )
  await assert.rejects(() => client.inutilizeParsed('SP', 'homologation', ''), /signedInutXml/)
  await assert.rejects(
    () => client.inutilizeParsed('XX', 'homologation', '<inutNFe/>'),
    /XX|state|UF/i,
  )
})

test('eventBatch e manifestBatch validam limites e chave de acesso sem rede', async () => {
  const client = novoCliente()
  await assert.rejects(() => client.eventBatch('SP', 'homologation', []), /ao menos um evento/)
  await assert.rejects(() => client.manifestBatch('homologation', []), /ao menos um evento/)

  const invalido = [
    { accessKey: '123', eventType: 210210, seq: 1, taxId: '12345678000195' },
  ]
  await assert.rejects(
    () => client.eventBatch('SP', 'homologation', invalido),
    /Chave de acesso inválida/,
  )

  const excesso = Array.from({ length: 21 }, () => ({
    accessKey: CHAVE_VALIDA,
    eventType: 210210,
    seq: 1,
    taxId: '12345678000195',
  }))
  await assert.rejects(() => client.manifestBatch('homologation', excesso), /20/)
})

test('conciliacao e prorrogacao validam contrato sem rede', async () => {
  const client = novoCliente()
  await assert.rejects(
    () =>
      client.conciliacao(
        'SP',
        'homologation',
        99,
        CHAVE_VALIDA,
        '1.0',
        [],
        false,
        null,
        1,
        '12345678000195',
      ),
    /Modelo inválido/,
  )
  await assert.rejects(
    () =>
      client.conciliacao(
        'SP',
        'homologation',
        55,
        CHAVE_VALIDA,
        '1.0',
        [],
        false,
        null,
        1,
        '12345678000195',
      ),
    /detPag/,
  )
  await assert.rejects(
    () =>
      client.conciliacao(
        'SP',
        'homologation',
        55,
        CHAVE_VALIDA,
        '1.0',
        [],
        true,
        '',
        1,
        '12345678000195',
      ),
    /cancelProtocol/,
  )

  await assert.rejects(
    () =>
      client.prorrogacao(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        '135260000000001',
        [],
        false,
        1,
        '12345678000195',
      ),
    /ao menos um item/,
  )
  await assert.rejects(
    () =>
      client.prorrogacao(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        '135260000000001',
        [{ numItem: 0, qtde: 1 }],
        false,
        1,
        '12345678000195',
      ),
    /numItem/,
  )
})

test('os 9 eventos RTC com itens rejeitam lista vazia e chave inválida sem rede', async () => {
  const client = novoCliente()
  const itemRtc = [{ item: 1, vIbs: 10.0, vCbs: 5.0 }]
  const itemCredPres = [
    {
      item: 1,
      vBc: 100.0,
      gIbs: { cCredPres: '01', pCredPres: 1.5, vCredPres: 1.5 },
    },
  ]

  const chamadasListaVazia = [
    () => client.rtcImportacaoZfm('SP', 'homologation', CHAVE_VALIDA, 1, '12345678000195', '1.0', []),
    () =>
      client.rtcRouboPerdaFornecedor(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        1,
        '12345678000195',
        '1.0',
        [],
      ),
    () =>
      client.rtcFornecimentoNaoRealizado(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        1,
        '12345678000195',
        '1.0',
        [],
      ),
    () =>
      client.rtcSolApropCredPresumido(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        1,
        '12345678000195',
        '1.0',
        [],
      ),
    () =>
      client.rtcDestinoConsumoPessoal(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        1,
        '12345678000195',
        2,
        '1.0',
        [],
      ),
    () =>
      client.rtcRouboPerdaAdquirente(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        1,
        '12345678000195',
        '1.0',
        [],
      ),
    () =>
      client.rtcImobilizacaoItem('SP', 'homologation', CHAVE_VALIDA, 1, '12345678000195', '1.0', []),
    () =>
      client.rtcApropriacaoCreditoComb(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        1,
        '12345678000195',
        '1.0',
        [],
      ),
    () =>
      client.rtcApropriacaoCreditoBens(
        'SP',
        'homologation',
        CHAVE_VALIDA,
        1,
        '12345678000195',
        '1.0',
        [],
      ),
  ]

  for (const fn of chamadasListaVazia) {
    await assert.rejects(fn, /ao menos um item/)
  }

  await assert.rejects(
    () => client.rtcImportacaoZfm('SP', 'homologation', 'chave-curta', 1, '12345678000195', '1.0', itemRtc),
    /Chave de acesso inválida/,
  )
  await assert.rejects(
    () =>
      client.rtcSolApropCredPresumido(
        'SP',
        'homologation',
        'chave-curta',
        1,
        '12345678000195',
        '1.0',
        itemCredPres,
      ),
    /Chave de acesso inválida/,
  )
})
