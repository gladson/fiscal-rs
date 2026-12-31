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

// ── Provedores ABRASF Tier 2 ────────────────────────────────────────────────

const FORA_DO_CATALOGO = '3100104'
const USUARIO = 'usuario-reservado'
const SENHA = 'senha-reservada'
const NOTA = '<CompNfse><Nfse><InfNfse><Numero>501</Numero><CodigoVerificacao>COD-501</CodigoVerificacao></InfNfse></Nfse></CompNfse>'

const clienteTier2 = (provedor, opcoes) => new fiscal.NfseMunicipalClient(
  certificados.pfx,
  certificados.senha,
  {
    codigoMunicipio: FORA_DO_CATALOGO,
    ambiente: '2',
    cnpj: '12345678000190',
    inscricaoMunicipal: '12345',
    caAdicionalPem: certificados.ca,
    ...(provedor && { provedor }),
    ...(['Fiorilli', 'EloTech'].includes(provedor) && {
      credenciais: { usuario: USUARIO, senha: SENHA },
    }),
    ...opcoes,
  },
)

const emitInputTier2 = () => {
  const input = emitInput(FORA_DO_CATALOGO, 'MG')
  input.rps.tomador.endereco = {
    logradouro: 'RUA DE TESTE',
    numero: '10',
    bairro: 'CENTRO',
    cMun: FORA_DO_CATALOGO,
    uf: 'MG',
    cep: '38540000',
  }
  return input
}

test('catálogo resolve Lages para a Betha e não repete código IBGE', () => {
  const lages = fiscal.obterInfoProvedorNfse('4209300')
  assert.equal(lages.nome, 'Lages')
  assert.equal(lages.uf, 'SC')
  assert.equal(lages.destino.tipo, 'municipal')
  assert.equal(lages.destino.provedor, 'Betha')
  assert.equal(lages.destino.versao, '2.02')
  assert.equal(fiscal.resolverMunicipioNfse(FORA_DO_CATALOGO), null)

  const codigos = fiscal.listarMunicipiosNfseSuportados().map((m) => m.ibge)
  assert.equal(new Set(codigos).size, codigos.length)
})

test('capabilities dos provedores Tier 2', () => {
  const endpointOverride = 'https://127.0.0.1:1'
  const versoes = {
    Fiorilli: '2.01',
    Betha: '2.02',
    Pronim: '2.03',
    'Pronim 2.02': '2.02',
    EloTech: '2.03',
    Tributus: '2.04',
    Sintese: '2.04',
  }
  for (const [provedor, versao] of Object.entries(versoes)) {
    const caps = clienteTier2(provedor, { endpointOverride }).capabilities()
    assert.equal(caps.provedor, provedor)
    assert.equal(caps.versao, versao)
    assert.equal(caps.emitirUnitario, provedor !== 'EloTech', provedor)
    assert.equal(caps.emitirLoteSincrono, true)
    assert.equal(caps.cancelar, true)
    assert.equal(caps.substituir, true)
    assert.equal(caps.consultarSituacaoLote, provedor.startsWith('Pronim'), provedor)
    assert.equal(caps.gerarLink, false)
    assert.equal(
      caps.autenticacao.usuarioSenha,
      ['Fiorilli', 'EloTech'].includes(provedor),
      provedor,
    )
  }
})

test('provedores Tier 2 emitem, cancelam, substituem e consultam contra o mock local', async () => {
  const marcas = {
    Fiorilli: `<username>${USUARIO}</username><password>${SENHA}</password>`,
    Betha: 'http://www.betha.com.br/e-nota-contribuinte-ws',
    Pronim: '<nfse:cabecalho versao="2.03">',
    'Pronim 2.02': '<nfse:cabecalho versao="2.02">',
    EloTech: `<Senha>${SENHA}</Senha><Homologa>true</Homologa>`,
    Tributus: 'http://nfse.abrasf.org.br',
    Sintese: 'http://nfse.abrasf.org.br',
  }
  const cancelamento = {
    numeroNfse: '500',
    codigoVerificacao: '0123456789abcdef0123456789abcdef',
    motivo: 'Erro na emissão',
    codigoMotivo: '1',
  }
  for (const [provedor, marca] of Object.entries(marcas)) {
    let resposta = `<R><Situacao>4</Situacao><ListaNfse>${NOTA}</ListaNfse></R>`
    const srv = await subir(certificados, () => [200, resposta, 'text/xml; charset=utf-8'])
    try {
      const cli = clienteTier2(provedor, { endpointOverride: srv.url })
      const input = emitInputTier2()
      if (provedor === 'EloTech') {
        await assert.rejects(cli.emitir(input), { code: 'NAO_IMPLEMENTADO', message: /emitir_lote/ })
      } else {
        assert.equal((await cli.emitir(input)).numeroNfse, '501', provedor)
      }
      const lote = await cli.emitirLote({
        numeroLote: 7,
        emitente: input.emitente,
        rps: [input.rps],
        modoSincrono: true,
      })
      assert.equal(lote.status, 'autorizado', provedor)
      assert.equal(lote.notas[0].codigoVerificacao, 'COD-501')
      const nova = await cli.substituir({ cancelamento, rpsSubstituto: input })
      assert.equal(nova.numeroNfse, '501', provedor)
      assert.equal((await cli.consultarLote('7')).notas.length, 1, provedor)
      const porRps = await cli.consultarPorRps({ numero: 10, serie: '1', tipo: 1 })
      assert.equal(porRps.numeroNfse, '501', provedor)

      resposta = '<R><NfseCancelamento><Confirmacao><DataHora>2026-12-20T11:00:00</DataHora></Confirmacao></NfseCancelamento></R>'
      assert.equal((await cli.cancelar(cancelamento)).status, 'cancelado', provedor)

      resposta = '<R><ListaMensagemRetorno><MensagemRetorno><Codigo>E160</Codigo><Mensagem>Arquivo em desacordo</Mensagem></MensagemRetorno></ListaMensagemRetorno></R>'
      const recusada = await cli.cancelar(cancelamento)
      assert.equal(recusada.status, 'rejeitado', provedor)
      assert.match(recusada.motivo, /^E160: Arquivo em desacordo/)

      for (const pedido of srv.pedidos) {
        assert.ok(pedido.corpoBruto.includes(marca), `${provedor}: ${pedido.corpoBruto}`)
      }
    } finally {
      await srv.parar()
    }
  }
})

test('provedor só vale para município fora do catálogo e exige endpointOverride', () => {
  const entradaInvalida = (campo) => ({ code: 'ENTRADA_INVALIDA', campo })
  assert.throws(() => clienteTier2('Pronim'), entradaInvalida('endpointOverride'))
  const endpointOverride = 'https://127.0.0.1:1'
  assert.throws(() => clienteTier2('Inexistente', { endpointOverride }), entradaInvalida('provedor'))
  // Rio de Janeiro é do Padrão Nacional; Brasília é da ISSNet.
  for (const codigoMunicipio of ['3304557', '5300108']) {
    assert.throws(
      () => clienteTier2('Betha', { codigoMunicipio, endpointOverride }),
      entradaInvalida('provedor'),
    )
  }
  assert.throws(() => clienteTier2(undefined, { endpointOverride }), { code: 'MUNICIPIO_NAO_SUPORTADO' })
  const lages = clienteTier2('Betha', { codigoMunicipio: '4209300' })
  assert.equal(lages.capabilities().provedor, 'Betha')
})

test('usuário e senha não aparecem nos erros', async () => {
  const semSegredo = (erro) => {
    const texto = `${erro.stack} ${JSON.stringify(erro)}`
    assert.ok(!texto.includes(USUARIO) && !texto.includes(SENHA), texto)
    return true
  }
  const endpointOverride = 'https://127.0.0.1:1'
  for (const credenciais of [SENHA, { usuario: USUARIO, [SENHA]: 'x' }, { senha: [SENHA] }]) {
    assert.throws(() => clienteTier2('Fiorilli', { endpointOverride, credenciais }), (erro) => {
      assert.equal(erro.code, 'ENTRADA_INVALIDA')
      return semSegredo(erro)
    })
  }
  const input = emitInputTier2()
  const semSenha = clienteTier2('Fiorilli', { endpointOverride, credenciais: { usuario: USUARIO } })
  await assert.rejects(semSenha.emitir(input), (erro) => {
    assert.equal(erro.code, 'CREDENCIAIS_AUSENTES')
    return semSegredo(erro)
  })
  await assert.rejects(clienteTier2('Fiorilli', { endpointOverride }).emitir(input), (erro) => {
    assert.equal(erro.code, 'TRANSPORTE')
    return semSegredo(erro)
  })
})
