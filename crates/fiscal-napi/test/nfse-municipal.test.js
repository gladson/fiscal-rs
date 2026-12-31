'use strict'
// Testes da NFS-e Municipal no binding compilado. Rode depois de `napi build`:
//   node --test test/nfse-municipal.test.js
const assert = require('node:assert/strict')
const net = require('node:net')
const { test, before, after } = require('node:test')

const fiscal = require('../index.js')
const { criarCertificados, subir } = require('./ambiente-falso.js')

let certificados
let proxyBloqueio
const tentativasExternas = []
const envAnterior = {}

before(async () => {
  certificados = criarCertificados()
  // Proxy local de bloqueio: intercepta qualquer tentativa fora de 127.0.0.1/localhost
  // e responde 403 Forbidden sem permitir saída externa.
  proxyBloqueio = net.createServer((socket) => {
    let buffer = ''
    socket.once('data', (chunk) => {
      buffer += chunk.toString('utf8')
      const primeiraLinha = (buffer.split(/\r?\n/)[0] || '<vazio>').trim()
      tentativasExternas.push(primeiraLinha)
      const corpo = 'Bloqueado pelo isolamento de rede de testes\n'
      socket.end(
        `HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: ${Buffer.byteLength(corpo)}\r\nConnection: close\r\n\r\n${corpo}`,
      )
    })
  })
  await new Promise((resolve) => proxyBloqueio.listen(0, '127.0.0.1', resolve))
  const porta = proxyBloqueio.address().port
  const urlProxy = `http://127.0.0.1:${porta}`
  for (const chave of [
    'HTTP_PROXY',
    'HTTPS_PROXY',
    'ALL_PROXY',
    'http_proxy',
    'https_proxy',
    'all_proxy',
    'NO_PROXY',
    'no_proxy',
    'REQUEST_METHOD',
  ]) {
    envAnterior[chave] = process.env[chave]
  }
  for (const chave of [
    'HTTP_PROXY',
    'HTTPS_PROXY',
    'ALL_PROXY',
    'http_proxy',
    'https_proxy',
    'all_proxy',
  ]) {
    process.env[chave] = urlProxy
  }
  process.env.NO_PROXY = '127.0.0.1,::1,localhost'
  process.env.no_proxy = '127.0.0.1,::1,localhost'
  delete process.env.REQUEST_METHOD
})

after(async () => {
  for (const [chave, valor] of Object.entries(envAnterior)) {
    if (valor === undefined) {
      delete process.env[chave]
    } else {
      process.env[chave] = valor
    }
  }
  if (proxyBloqueio) {
    await new Promise((resolve) => proxyBloqueio.close(resolve))
  }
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

// ── Provedores Proprietários Tier 3 ─────────────────────────────────────────

test('catálogo IBGE e NfseMunicipalClient cobrem provedores Tier 3 (IPM, EL, ISSSalvador e GINFES)', async () => {
  // Resolução IBGE no catálogo
  const cascavel = fiscal.obterInfoProvedorNfse('4104808')
  assert.equal(cascavel.nome, 'Cascavel')
  assert.equal(cascavel.uf, 'PR')
  assert.equal(cascavel.destino.tipo, 'municipal')
  assert.equal(cascavel.destino.provedor, 'IPM')

  const pvh = fiscal.resolverMunicipioNfse('1100205')
  assert.equal(pvh.tipo, 'municipal')
  assert.equal(pvh.provedor, 'EL')
  assert.equal(pvh.versao, '2.04')

  const ssa = fiscal.resolverMunicipioNfse('2927408')
  assert.equal(ssa.tipo, 'municipal')
  assert.equal(ssa.provedor, 'ISSSalvador')
  assert.equal(ssa.aliquotaDividir100, true)

  const sbc = fiscal.resolverMunicipioNfse('3548708')
  assert.equal(sbc.tipo, 'municipal')
  assert.equal(sbc.provedor, 'GINFES')
  assert.equal(sbc.aliquotaDividir100, true)

  // 1. IPM (Cascavel) com credenciais Basic Auth e retorno XML próprio
  const respIpm = '<retorno><mensagem><codigo>00001 - Sucesso</codigo></mensagem><numero_nfse>501</numero_nfse><cod_verificador_autenticidade>IPM-501</cod_verificador_autenticidade><link_nfse>https://cascavel.atende.net/nota/501</link_nfse></retorno>'
  const srvIpm = await subir(certificados, () => [200, respIpm, 'application/xml; charset=utf-8'])
  try {
    const cliIpm = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '4104808',
      codigoTom: '7493',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      credenciais: { usuario: '12345678000190', senha: 'segredo-teste-local' },
      endpointOverride: srvIpm.url,
      caAdicionalPem: certificados.ca,
    })
    const caps = cliIpm.capabilities()
    assert.equal(caps.provedor, 'IPM')
    assert.equal(caps.autenticacao.usuarioSenha, true)

    const out = await cliIpm.emitir(emitInput('4104808', 'PR'))
    assert.equal(out.status, 'autorizado')
    assert.equal(out.numeroNfse, '501')
    assert.equal(out.codigoVerificacao, 'IPM-501')
    assert.ok(srvIpm.pedidos[0].corpoBruto.includes('<cidade>7493</cidade>'))
  } finally {
    await srvIpm.parar()
  }

  // 2. EL (Porto Velho) — ABRASF 2.04 JAX-WS
  const respEl = '<GerarNfseResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>700</Numero><CodigoVerificacao>EL-700</CodigoVerificacao></InfNfse></Nfse></CompNfse></ListaNfse></GerarNfseResposta>'
  const srvEl = await subir(certificados, () => [200, respEl, 'text/xml; charset=utf-8'])
  try {
    const cliEl = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '1100205',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      credenciais: { token: 'token-el-local' },
      endpointOverride: srvEl.url,
      caAdicionalPem: certificados.ca,
    })
    const caps = cliEl.capabilities()
    assert.equal(caps.provedor, 'EL')
    assert.equal(caps.consultarSituacaoLote, false)
    assert.equal(caps.autenticacao.token, true)

    const out = await cliEl.emitir(emitInput('1100205', 'RO'))
    assert.equal(out.status, 'autorizado')
    assert.equal(out.numeroNfse, '700')
    assert.ok(srvEl.pedidos[0].corpoBruto.includes('<nfse:GerarNfse><nfse:GerarNfseRequest>'))
  } finally {
    await srvEl.parar()
  }

  // 3. ISSSalvador — emissão assíncrona, gerarLink e cancelamento não suportado
  const respSsa = '<EnviarLoteRpsResposta><NumeroLote>10</NumeroLote><Protocolo>SSA-10</Protocolo></EnviarLoteRpsResposta>'
  const srvSsa = await subir(certificados, () => [200, respSsa, 'text/xml; charset=utf-8'])
  try {
    const cliSsa = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '2927408',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srvSsa.url,
      caAdicionalPem: certificados.ca,
    })
    const caps = cliSsa.capabilities()
    assert.equal(caps.provedor, 'ISSSalvador')
    assert.equal(caps.cancelar, false)
    assert.equal(caps.gerarLink, true)

    const out = await cliSsa.emitir(emitInput('2927408', 'BA'))
    assert.equal(out.status, 'processando')
    assert.equal(out.protocolo, 'SSA-10')

    const link = cliSsa.gerarLink({
      numeroNfse: '202600001',
      codigoVerificacao: 'ABC123456',
      cnpjPrestador: '12345678000190',
      inscricaoMunicipal: '12345678',
      codigoMunicipio: '2927408',
    })
    assert.ok(link.includes('notaprintimg.aspx?ccm=12345678&nf=202600001&cod=ABC123456'))

    await assert.rejects(
      () => cliSsa.cancelar({ numeroNfse: '202600001', motivo: 'Teste' }),
      { code: 'NAO_IMPLEMENTADO' },
    )
  } finally {
    await srvSsa.parar()
  }

  // 4. GINFES (São Bernardo do Campo) — V3 arg0/arg1
  const respGinfes = '<EnviarLoteRpsResposta><NumeroLote>10</NumeroLote><Protocolo>GIN-10</Protocolo></EnviarLoteRpsResposta>'
  const srvGinfes = await subir(certificados, () => [200, respGinfes, 'text/xml; charset=utf-8'])
  try {
    const cliGinfes = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '3548708',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srvGinfes.url,
      caAdicionalPem: certificados.ca,
    })
    const caps = cliGinfes.capabilities()
    assert.equal(caps.provedor, 'GINFES')
    assert.equal(caps.cancelar, true)

    const out = await cliGinfes.emitir(emitInput('3548708', 'SP'))
    assert.equal(out.status, 'processando')
    assert.equal(out.protocolo, 'GIN-10')
    assert.ok(srvGinfes.pedidos[0].corpoBruto.includes('RecepcionarLoteRpsV3'))
  } finally {
    await srvGinfes.parar()
  }
})

test('isolamento de rede intercepta host .invalid sem acesso externo', async () => {
  tentativasExternas.length = 0
  const cli = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '4104808',
    ambiente: '2',
    cnpj: '12345678000190',
    credenciais: { usuario: '12345678000190', senha: 'segredo-teste-local' },
    endpointOverride: 'https://isolamento-node.invalid/ws',
  })
  await assert.rejects(() => cli.consultar('VER-INVALID'), { code: 'TRANSPORTE' })
  assert.ok(
    tentativasExternas.some((linha) => linha.includes('isolamento-node.invalid')),
    `proxy local deveria interceptar isolamento-node.invalid, registrou: ${JSON.stringify(tentativasExternas)}`,
  )
  tentativasExternas.length = 0
})

test('proteções de homologação e roteamento municipal (itens 1 a 3) recusam sem acesso à rede', async () => {
  tentativasExternas.length = 0
  // Item 1: EL em homologação não expõe URL de produção e recusa sem endpointOverride
  const pvh = fiscal.resolverMunicipioNfse('1100205')
  assert.equal(pvh.endpointHomologacao, '')
  const cliElHom = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '1100205',
    ambiente: '2',
    cnpj: '12345678000190',
    inscricaoMunicipal: '12345678',
  })
  await assert.rejects(() => cliElHom.emitir(emitInput('1100205', 'RO')), { code: 'ENTRADA_INVALIDA' })
  await assert.rejects(
    () => cliElHom.cancelar({ numeroNfse: '1', motivo: 'Teste', codigoMotivo: '1' }),
    { code: 'ENTRADA_INVALIDA' },
  )
  await assert.rejects(() => cliElHom.consultarLote('PROT-1'), { code: 'ENTRADA_INVALIDA' })

  // Item 2: IPM em homologação sem endpointOverride recusa cancelamento antes da rede
  const cliIpmHom = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '4104808',
    ambiente: '2',
    cnpj: '12345678000190',
    inscricaoMunicipal: '12345678',
    credenciais: { usuario: '12345678000190', senha: 'segredo-teste-local' },
  })
  await assert.rejects(
    () => cliIpmHom.cancelar({ numeroNfse: '1293', motivo: 'Teste homologacao' }),
    { code: 'ENTRADA_INVALIDA' },
  )

  // Item 3: município não mapeado sem endpointOverride (IPM e EL) e município
  // mapeado para outro provedor (com endpointOverride) são recusados sem envio
  const cliIpmProd = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '4104808',
    ambiente: '1',
    cnpj: '12345678000190',
    codigoTom: '8055',
    credenciais: { usuario: '12345678000190', senha: 'segredo-teste-local' },
  })
  await assert.rejects(() => cliIpmProd.emitir(emitInput('4202909', 'SC')), {
    code: 'MUNICIPIO_NAO_SUPORTADO',
  })

  const cliElProd = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '1100205',
    ambiente: '1',
    cnpj: '12345678000190',
  })
  await assert.rejects(() => cliElProd.emitir(emitInput('4202909', 'SC')), {
    code: 'MUNICIPIO_NAO_SUPORTADO',
  })

  const srv = await subir(certificados, () => [200, '<ok/>', 'text/xml; charset=utf-8'])
  try {
    const cliIpm = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '4104808',
      ambiente: '2',
      cnpj: '12345678000190',
      credenciais: { usuario: '12345678000190', senha: 'segredo-teste-local' },
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })
    await assert.rejects(() => cliIpm.emitir(emitInput('3550308', 'SP')), {
      code: 'MUNICIPIO_NAO_SUPORTADO',
    })

    const cliEl = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '1100205',
      ambiente: '2',
      cnpj: '12345678000190',
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })
    await assert.rejects(() => cliEl.emitir(emitInput('3550308', 'SP')), {
      code: 'MUNICIPIO_NAO_SUPORTADO',
    })

    const cliSsa = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '2927408',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })
    await assert.rejects(() => cliSsa.emitir(emitInput('3550308', 'SP')), {
      code: 'MUNICIPIO_NAO_SUPORTADO',
    })

    const cliGinfes = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '3548708',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })
    await assert.rejects(() => cliGinfes.emitir(emitInput('3518800', 'SP')), {
      code: 'MUNICIPIO_NAO_SUPORTADO',
    })

    assert.equal(srv.pedidos.length, 0)
    assert.equal(
      tentativasExternas.length,
      0,
      `nenhuma tentativa externa podia atingir o proxy: ${JSON.stringify(tentativasExternas)}`,
    )
  } finally {
    await srv.parar()
  }
})

test('Tier 1 (ISSNet, Giss, SAOPAULO e Simpliss) recusa município não mapeado ou de outro provedor sem acesso à rede', async () => {
  tentativasExternas.length = 0

  // Município não mapeado (4202909) sem endpointOverride deve ser recusado antes da rede
  const cliIssnetProd = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '5300108',
    ambiente: '1',
    cnpj: '12345678000190',
    inscricaoMunicipal: '12345678',
  })
  await assert.rejects(() => cliIssnetProd.emitir(emitInput('4202909', 'SC')), {
    code: 'MUNICIPIO_NAO_SUPORTADO',
  })

  const cliGissProd = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '3518800',
    ambiente: '1',
    cnpj: '12345678000190',
    inscricaoMunicipal: '12345678',
  })
  await assert.rejects(() => cliGissProd.emitir(emitInput('4202909', 'SC')), {
    code: 'MUNICIPIO_NAO_SUPORTADO',
  })

  const cliSpProd = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '3550308',
    ambiente: '1',
    cnpj: '12345678000190',
    inscricaoMunicipal: '12345678',
  })
  await assert.rejects(() => cliSpProd.emitir(emitInput('4202909', 'SC')), {
    code: 'MUNICIPIO_NAO_SUPORTADO',
  })

  // Município de outro provedor recusado mesmo com endpointOverride apontando para mock local
  const srv = await subir(certificados, () => [200, '<ok/>', 'text/xml; charset=utf-8'])
  try {
    const cliIssnet = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '5300108',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })
    await assert.rejects(() => cliIssnet.emitir(emitInput('3550308', 'SP')), {
      code: 'MUNICIPIO_NAO_SUPORTADO',
    })

    const cliSimpliss = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '3547304',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })
    await assert.rejects(() => cliSimpliss.emitir(emitInput('5300108', 'DF')), {
      code: 'MUNICIPIO_NAO_SUPORTADO',
    })

    assert.equal(srv.pedidos.length, 0)
    assert.equal(
      tentativasExternas.length,
      0,
      `nenhuma tentativa externa podia atingir o proxy: ${JSON.stringify(tentativasExternas)}`,
    )
  } finally {
    await srv.parar()
  }
})

test('SAOPAULO recusa cancelamento em homologação sem endpointOverride e permite com override ou produção', async () => {
  tentativasExternas.length = 0

  const cliSpHom = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
    codigoMunicipio: '3550308',
    ambiente: '2',
    cnpj: '12345678000190',
    inscricaoMunicipal: '12345678',
  })
  await assert.rejects(
    () => cliSpHom.cancelar({ numeroNfse: '12345', codigoVerificacao: 'ABCD1234', motivo: 'Teste' }),
    { code: 'ENTRADA_INVALIDA' },
  )
  assert.equal(
    tentativasExternas.length,
    0,
    `nenhuma tentativa externa podia atingir o proxy: ${JSON.stringify(tentativasExternas)}`,
  )

  const soapOk = '<soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/"><soap:Body><CancelamentoNFeResponse><RetornoXML>&lt;RetornoCancelamentoNFe&gt;&lt;Cabecalho&gt;&lt;Sucesso&gt;true&lt;/Sucesso&gt;&lt;/Cabecalho&gt;&lt;/RetornoCancelamentoNFe&gt;</RetornoXML></CancelamentoNFeResponse></soap:Body></soap:Envelope>'
  const srv = await subir(certificados, () => [200, soapOk, 'text/xml; charset=utf-8'])
  try {
    const cliSpHomOv = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '3550308',
      ambiente: '2',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })
    const outHom = await cliSpHomOv.cancelar({
      numeroNfse: '12345',
      codigoVerificacao: 'ABCD1234',
      motivo: 'Teste homologacao com mock',
    })
    assert.equal(outHom.status, 'cancelado')

    const cliSpProdOv = new fiscal.NfseMunicipalClient(certificados.pfx, certificados.senha, {
      codigoMunicipio: '3550308',
      ambiente: '1',
      cnpj: '12345678000190',
      inscricaoMunicipal: '12345678',
      endpointOverride: srv.url,
      caAdicionalPem: certificados.ca,
    })
    const outProd = await cliSpProdOv.cancelar({
      numeroNfse: '12345',
      codigoVerificacao: 'ABCD1234',
      motivo: 'Teste producao com mock',
    })
    assert.equal(outProd.status, 'cancelado')

    assert.equal(srv.pedidos.length, 2)
    assert.equal(tentativasExternas.length, 0)
  } finally {
    await srv.parar()
  }
})
