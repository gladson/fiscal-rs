// Conferido pelo tsc --noEmit --strict, sem executar: garante a tipagem
// pública do MDF-e 3.00 gerada em index.d.ts.
import {
  attachMdfeEventProtocol,
  attachMdfeProtocol,
  buildMdfeAccessKey,
  buildMdfeAlteracaoPagamentoXml,
  buildMdfeCancelamentoXml,
  buildMdfeConfirmacaoServicoXml,
  buildMdfeEncerramentoXml,
  buildMdfeEventXml,
  buildMdfeInclusaoCondutorXml,
  buildMdfeInclusaoDfeXml,
  buildMdfePagamentoOperacaoXml,
  buildMdfeXml,
  MdfeClient,
  putMdfeQrCode,
  signMdfeEventXmlWithAlgorithm,
  signMdfeXmlWithAlgorithm,
  validateMdfeXml,
} from '../index'
import type {
  MdfeAccessKeyOutput,
  MdfeConsultaResponseJs,
  MdfeDistDFeResponseJs,
  MdfeEventoHeaderInput,
  MdfeEventoResponseJs,
  MdfeNaoEncResponseJs,
  MdfeRecepcaoResponseJs,
  MdfeStatusResponseJs,
} from '../index'

export async function fluxoCompletoMdfe(
  pfx: ConstructorParameters<typeof MdfeClient>[0],
  senha: string,
  pem: { chave: string; certificado: string },
  dados: Record<string, unknown>,
): Promise<{
  chave: MdfeAccessKeyOutput
  recepcao: MdfeRecepcaoResponseJs
  consulta: MdfeConsultaResponseJs
  status: MdfeStatusResponseJs
  naoEnc: MdfeNaoEncResponseJs
  dist: MdfeDistDFeResponseJs
  encerramento: MdfeEventoResponseJs
}> {
  const chave: MdfeAccessKeyOutput = buildMdfeAccessKey({
    stateCode: '43',
    yearMonth: '2606',
    taxId: '12345678000190',
    series: 1,
    number: 1,
    emissionType: '1',
    numericCode: '00000001',
  })

  const xml: string = buildMdfeXml(dados)
  const assinado: string = signMdfeXmlWithAlgorithm(xml, pem.chave, pem.certificado, 'sha1')
  const comQr: string = putMdfeQrCode(assinado, pem.chave)
  validateMdfeXml(comQr)

  const header: MdfeEventoHeaderInput = {
    cOrgao: '43',
    tpAmb: '2',
    taxId: '12345678000190',
    chMdfe: chave.key,
    dhEvento: '2026-06-04T10:00:00-03:00',
    nSeqEvento: 1,
  }

  const evCanc: string = buildMdfeCancelamentoXml(header, {
    nProt: '943260000000001',
    xJust: 'Justificativa valida com quinze caracteres',
  })
  const evEnc: string = buildMdfeEncerramentoXml(header, {
    nProt: '943260000000001',
    dtEnc: '2026-06-05',
    cUf: '42',
    cMun: '4205407',
  })
  const evCond: string = buildMdfeInclusaoCondutorXml(header, {
    xNome: 'Motorista',
    cpf: '12345678909',
  })
  const evDfe: string = buildMdfeInclusaoDfeXml(header, {
    nProt: '943260000000001',
    cMunCarrega: '4314902',
    xMunCarrega: 'Porto Alegre',
    infDoc: [{ cMunDescarga: '4205407', xMunDescarga: 'Florianopolis', chNfe: chave.key }],
  })
  const evPagto: string = buildMdfePagamentoOperacaoXml(header, {
    nProt: '943260000000001',
    infViagens: { qtdViagens: 1, nroViagem: 1 },
    infPag: [],
  })
  const evConf: string = buildMdfeConfirmacaoServicoXml(header, { nProt: '943260000000001' })
  const evAlt: string = buildMdfeAlteracaoPagamentoXml(header, {
    nProt: '943260000000001',
    infPag: [],
  })
  const evGen: string = buildMdfeEventXml({ header, detalhe: {} })
  const evAssinado: string = signMdfeEventXmlWithAlgorithm(evCanc, pem.chave, pem.certificado, 'sha1')
  const _procMdfe: string = attachMdfeProtocol(comQr, '<protMDFe/>')
  const _procEv: string = attachMdfeEventProtocol(evAssinado, '<retEventoMDFe/>')
  void [evEnc, evCond, evDfe, evPagto, evConf, evAlt, evGen, _procMdfe, _procEv]

  const client = new MdfeClient(pfx, senha, { endpointOverride: 'http://127.0.0.1:8080' })
  const recepcao = await client.recepcaoSinc(comQr, '2')
  const consulta = await client.consultar(chave.key, 'RS', '2')
  const status = await client.statusServico('RS', '2')
  const naoEnc = await client.consultarNaoEncerrados('12345678000190', 'RS', '2')
  const dist = await client.distribuicaoDfe('12345678000190', { kind: 'ultNsu', value: '0' }, 'RS', '2')
  const encerramento = await client.encerrar(
    header,
    { nProt: '943260000000001', dtEnc: '2026-06-05', cUf: '42', cMun: '4205407' },
    'RS',
    '2',
  )

  return { chave, recepcao, consulta, status, naoEnc, dist, encerramento }
}

// @ts-expect-error algoritmo inválido
export const algInvalido = signMdfeXmlWithAlgorithm('<MDFe/>', 'k', 'c', 'md5')
// @ts-expect-error tipo de consulta DistDFe inválido
export const distInvalido = (c: MdfeClient) => c.distribuicaoDfe('12345678000190', { kind: 'outro', value: '0' }, 'RS', '2')
