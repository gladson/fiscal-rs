'use strict'
// Consultas offline às tabelas IBS/CBS e cliente mTLS SVRS CFF com cache diário.
// Rode depois de `napi build`:
//   node --test test/cff.test.js
const assert = require('node:assert/strict')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { test, before } = require('node:test')

const fiscal = require('../index.js')
const { criarCertificados, subir } = require('./ambiente-falso.js')

let certificados

before(() => {
  certificados = criarCertificados()
})

test('consultas offline às tabelas embarcadas de IBS/CBS, anexos e cIndOp', () => {
  const prouni = fiscal.classificarIbsCbs('200', '200025', '2027-03-01')
  assert.equal(prouni.codigo, '200025')
  assert.equal(prouni.cst, '200')
  assert.equal(prouni.reducaoIbs, 600000)
  assert.equal(prouni.reducaoCbs, 1000000)
  assert.ok(prouni.documentos.includes('nfse'))

  assert.throws(
    () => fiscal.classificarIbsCbs('999', '000001', '2027-03-01'),
    (e) => e instanceof Error && e.code === 'CST_INEXISTENTE',
  )

  const cred = fiscal.consultarCreditoPresumido('03')
  assert.equal(cred.codigo, '03')
  assert.equal(cred.percentualCbsFixo, 70000)

  const vig = fiscal.consultarVigenciaIbsCbs('2027-03-01')
  assert.equal(vig.cbs, 104000)
  assert.equal(vig.redutorCbs, 397000)
  assert.equal(vig.cobranca, true)

  const anexosNcm = fiscal.consultarAnexosNcmNbs('04021010', 'ncm', '2027-03-01')
  assert.equal(anexosNcm.length, 1)
  assert.equal(anexosNcm[0].nroAnexo, 1)
  assert.match(anexosNcm[0].descExcecao, /condensado/)

  const anexosNbs = fiscal.consultarAnexosNcmNbs('122011000', 'nbs', '2027-03-01')
  assert.equal(anexosNbs.length, 1)
  assert.equal(anexosNbs[0].nroAnexo, 2)

  assert.throws(
    () => fiscal.consultarAnexosNcmNbs('1006', 'invalido', '2027-03-01'),
    (e) => e instanceof Error && e.code === 'ENTRADA_INVALIDA',
  )

  const indOp = fiscal.consultarIndicadorOperacao('010104', '2027-03-01')
  assert.equal(indOp.codigo, '010104')
  assert.ok(indOp.documentos.includes('nfe'))

  assert.throws(
    () => fiscal.consultarIndicadorOperacao('999999'),
    (e) => e instanceof Error && e.code === 'INDICADOR_OPERACAO_INEXISTENTE',
  )
})

test('CffClient consulta os 4 endpoints com mTLS, aplica cache diário e persiste em disco', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fiscal-cff-napi-'))
  const respostas = {
    '/api/v1/consultas/classTrib': [{ Cst: '000', NomeCst: 'Integral', ClassificacoesTributarias: [] }],
    '/api/v1/consultas/credPresumido': [{ Codigo: '13', Descricao: 'ALC' }],
    '/api/v1/consultas/anexos': [{ NroAnexo: 1, CodNcmNbs: '1006', TipoCodigo: 'NCM' }],
    '/api/v1/consultas/indOper': [{ Codigo: '010104', Nome: 'Retirada FOB' }],
  }

  const servidor = await subir(certificados, (pedido) => {
    const corpo = respostas[pedido.rota]
    return corpo ? [200, corpo] : [404, { erro: 'nao encontrado' }]
  })

  try {
    const cfg = {
      cacheDir: dir,
      ttlSegundos: 86400,
      baseUrlOverride: servidor.url,
      caAdicionalPem: certificados.ca,
    }
    const client = new fiscal.CffClient(certificados.pfx, certificados.senha, cfg)

    const r1 = await client.consultarClassTrib()
    assert.equal(r1.origem, 'rede')
    assert.equal(r1.dados[0].Cst, '000')
    assert.equal(r1.sha256.length, 64)

    // Segunda chamada deve vir do cache sem nova requisição HTTP.
    const r2 = await client.consultarClassTrib()
    assert.equal(r2.origem, 'cache')
    assert.equal(r2.sha256, r1.sha256)
    assert.equal(servidor.pedidos.length, 1)

    const cp = await client.consultarCredPresumido()
    const an = await client.consultarAnexos()
    const io = await client.consultarIndOper()
    assert.equal(cp.dados[0].Codigo, '13')
    assert.equal(an.dados[0].NroAnexo, 1)
    assert.equal(io.dados[0].Codigo, '010104')
    assert.equal(servidor.pedidos.length, 4)

    // Nova instância apontando para o mesmo cacheDir reutiliza o cache em disco.
    const client2 = new fiscal.CffClient(certificados.pfx, certificados.senha, cfg)
    const r3 = await client2.consultarAnexos()
    assert.equal(r3.origem, 'cache')
    assert.equal(servidor.pedidos.length, 4)

    // forcarAtualizacao = true renova via rede.
    const r4 = await client2.consultarIndOper(true)
    assert.equal(r4.origem, 'rede')
    assert.equal(servidor.pedidos.length, 5)
    assert.equal(servidor.pedidos[0].cliente, 'cliente')
  } finally {
    await servidor.parar()
    fs.rmSync(dir, { recursive: true, force: true })
  }
})

test('CffClient rejeita certificado inválido com código CERTIFICADO', () => {
  assert.throws(
    () => new fiscal.CffClient(Buffer.from('invalido'), 'senha'),
    (e) => e instanceof Error && e.code === 'CERTIFICADO',
  )
})
