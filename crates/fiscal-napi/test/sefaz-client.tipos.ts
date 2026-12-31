// Conferido pelo tsc, sem executar: garante que o index.d.ts gerado expõe
// todos os novos métodos tipados de SefazClient e suas interfaces de entrada.
import { SefazClient } from '../index'
import type {
  ConciliacaoDetPagInput,
  EventItemInput,
  ProrrogacaoItemInput,
  RtcCredPresItemInput,
  RtcItemInput,
} from '../index'

const CHAVE = '35260112345678000195550010000000011000000010'

export async function checarContratos(client: SefazClient): Promise<void> {
  const evento: EventItemInput = {
    accessKey: CHAVE,
    eventType: 210210,
    seq: 1,
    taxId: '12345678000195',
  }
  const pag: ConciliacaoDetPagInput = {
    tPag: '01',
    vPag: '100.00',
    dPag: '2026-12-30',
  }
  const prorrog: ProrrogacaoItemInput = { numItem: 1, qtde: 2.5 }
  const rtcItem: RtcItemInput = {
    item: 1,
    vIbs: 12.34,
    vCbs: 5.67,
    quantidade: 1,
    unidade: 'UN',
  }
  const credPres: RtcCredPresItemInput = {
    item: 1,
    vBc: 100,
    gIbs: { cCredPres: '01', pCredPres: 1.5, vCredPres: 1.5 },
  }

  await client.authorizeContingency('SP', 'homologation', '<NFe/>', '1')
  await client.authorizeBatch('SP', 'homologation', ['<NFe/>'], '1')
  await client.authorizeBatchCompressed('SP', 'homologation', ['<NFe/>'], '1')
  await client.authorizeBatchNfce('SP', 'homologation', ['<NFe/>'], '1')
  await client.consultSituation('SP', 'homologation', CHAVE)
  await client.inutilizeParsed('SP', 'homologation', '<inutNFe/>')
  await client.eventBatch('SP', 'homologation', [evento], '1')
  await client.manifestBatch('homologation', [evento])
  await client.conciliacao('SP', 'homologation', 55, CHAVE, '1.0', [pag], false, null, 1, '12345678000195')
  await client.prorrogacao('SP', 'homologation', CHAVE, '135260000000001', [prorrog], false, 1, '12345678000195')
  await client.rtcImportacaoZfm('SP', 'homologation', CHAVE, 1, '12345678000195', '1.0', [rtcItem])
  await client.rtcRouboPerdaFornecedor('SP', 'homologation', CHAVE, 1, '12345678000195', '1.0', [rtcItem])
  await client.rtcFornecimentoNaoRealizado('SP', 'homologation', CHAVE, 1, '12345678000195', '1.0', [rtcItem])
  await client.rtcSolApropCredPresumido('SP', 'homologation', CHAVE, 1, '12345678000195', '1.0', [credPres])
  await client.rtcDestinoConsumoPessoal('SP', 'homologation', CHAVE, 1, '12345678000195', 2, '1.0', [rtcItem])
  await client.rtcRouboPerdaAdquirente('SP', 'homologation', CHAVE, 1, '12345678000195', '1.0', [rtcItem])
  await client.rtcImobilizacaoItem('SP', 'homologation', CHAVE, 1, '12345678000195', '1.0', [rtcItem])
  await client.rtcApropriacaoCreditoComb('SP', 'homologation', CHAVE, 1, '12345678000195', '1.0', [rtcItem])
  await client.rtcApropriacaoCreditoBens('SP', 'homologation', CHAVE, 1, '12345678000195', '1.0', [rtcItem])
}

// @ts-expect-error numItem e qtde são obrigatórios
export const prorrogacaoInvalida: ProrrogacaoItemInput = { numItem: 1 }
// @ts-expect-error tPag, vPag e dPag são obrigatórios
export const conciliacaoInvalida: ConciliacaoDetPagInput = { tPag: '01' }
