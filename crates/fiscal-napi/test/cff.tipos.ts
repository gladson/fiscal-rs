// Conferido pelo tsc, sem executar: contrato TypeScript das consultas IBS/CBS, CffClient e motor completo.
import {
  CffClient,
  calcularBaseNfeIbsCbs,
  calcularIbsCbsComContexto,
  calcularImpostoSeletivo,
  calcularMonofasia,
  classificarIbsCbs,
  consultarAnexosNcmNbs,
  consultarCreditoPresumido,
  consultarIndicadorOperacao,
  consultarVigenciaIbsCbs,
  totalizarImpostoSeletivo,
} from '../index'
import type {
  AnexoIbsCbs,
  CffConfiguracao,
  CffResposta,
  ClassificacaoIbsCbs,
  CreditoPresumidoIbsCbs,
  GIbsCbsMonoData,
  IbsCbsCalculado,
  ImpostoSeletivoResultado,
  IndicadorOperacaoIbsCbs,
  IsTotData,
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

export function testarMotorCompleto(): {
  base: number
  gov: IbsCbsCalculado
  mono: GIbsCbsMonoData
  is: ImpostoSeletivoResultado
  isTot: IsTotData
} {
  const base = calcularBaseNfeIbsCbs('2027-03-01', { vProd: 100000, vIcms: 18000 })
  const gov = calcularIbsCbsComContexto(
    '2027-03-01',
    { documento: 'nfe', tpEnteGov: '1' },
    [{ cst: '000', cClassTrib: '000001', base }],
  )
  const mono = calcularMonofasia({
    padrao: { quantidade: 1000000, adRemIbs: 12500, adRemCbs: 7500 },
  })
  const is = calcularImpostoSeletivo({
    cstIs: '000',
    cClassTribIs: '000001',
    base: 100000,
    aliquotaAdValorem: 50000,
  })
  const isTot = totalizarImpostoSeletivo([
    { cstIs: '000', cClassTribIs: '000001', base: 100000, aliquotaAdValorem: 50000 },
  ])
  return { base, gov, mono, is, isTot }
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
