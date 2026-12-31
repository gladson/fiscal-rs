// Conferido pelo tsc, sem executar: contrato TypeScript das consultas IBS/CBS e CffClient.
import {
  CffClient,
  classificarIbsCbs,
  consultarAnexosNcmNbs,
  consultarCreditoPresumido,
  consultarIndicadorOperacao,
  consultarVigenciaIbsCbs,
} from '../index'
import type {
  AnexoIbsCbs,
  CffConfiguracao,
  CffResposta,
  ClassificacaoIbsCbs,
  CreditoPresumidoIbsCbs,
  IndicadorOperacaoIbsCbs,
  VigenciaIbsCbs,
} from '../index'

type Pfx = ConstructorParameters<typeof CffClient>[0]

export function consultarTabelasOffline(): {
  classe: ClassificacaoIbsCbs
  credito: CreditoPresumidoIbsCbs
  vigencia: VigenciaIbsCbs
  anexos: AnexoIbsCbs[]
  indOp: IndicadorOperacaoIbsCbs
} {
  const classe = classificarIbsCbs('200', '200034', '2027-03-01')
  const credito = consultarCreditoPresumido('03')
  const vigencia = consultarVigenciaIbsCbs('2027-03-01')
  const anexos = consultarAnexosNcmNbs('10063021', 'ncm', '2027-03-01')
  const indOp = consultarIndicadorOperacao('010104', '2027-03-01')
  return { classe, credito, vigencia, anexos, indOp }
}

export async function consultarCffRemoto(pfx: Pfx): Promise<CffResposta[]> {
  const cfg: CffConfiguracao = {
    cacheDir: '/tmp/cff-cache',
    ttlSegundos: 86400,
    baseUrlOverride: 'https://localhost:8443',
  }
  const client = new CffClient(pfx, 'minhasenha', cfg)
  const r1 = await client.consultarClassTrib()
  const r2 = await client.consultarCredPresumido(false)
  const r3 = await client.consultarAnexos()
  const r4 = await client.consultarIndOper(true)
  return [r1, r2, r3, r4]
}

// @ts-expect-error tipo deve ser 'ncm' ou 'nbs'
export const tipoInvalido = consultarAnexosNcmNbs('1006', 'cfop', '2027-03-01')
