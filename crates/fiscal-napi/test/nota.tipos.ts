// Conferido pelo tsc, sem executar: os tipos do index.d.ts servem para montar, calcular e
// conferir uma NF-e.
import { addInfPaa, buildInvoice, calcularIbsCbs, conferirNfe, conferirNfse } from '../index'
import type { Divergencia, InvoiceBuildData, InvoiceItemData } from '../index'

type Base = Omit<InvoiceBuildData, 'items' | 'ibsCbsTot'>

export function emitir(base: Base, item: Omit<InvoiceItemData, 'ibsCbs'>): string {
  const { itens, total } = calcularIbsCbs('2027-03-01', [{ cst: '000', cClassTrib: '000001', base: item.totalPrice }])
  const nota: InvoiceBuildData = {
    ...base,
    schemaVersion: 'pL010',
    calculationMethod: 'rtcByDate',
    faturamentoDiretoSemSt: true,
    cIndOp: '010104',
    references: [{ nfe: { access_key: '' } }],
    items: [{ ...item, ibsCbs: itens[0], identProd: { tpIdentProd: '05', cIdentProd: ['SERIE1'] } }],
    ibsCbsTot: total,
  }
  const divergencias: Divergencia[] = conferirNfe(nota, true)
  if (divergencias.length) throw new Error(divergencias.map((d) => `${d.regra}: ${d.motivo}`).join('\n'))
  const { xml, accessKey }: { xml: string; accessKey: string } = buildInvoice(nota)
  return addInfPaa(xml, { cnpjPaa: accessKey, signatureValue: '', modulus: '', exponent: 'AQAB' })
}

export const semIbsCbs = (xml: string): boolean => conferirNfse(xml) === null

export const baseDoIcms: InvoiceItemData['icmsVBc'] = 8000
// @ts-expect-error a base do ICMS vai em centavos, como número
export const baseErrada: InvoiceItemData['icmsVBc'] = '80.00'

export const regimeDoMei: InvoiceBuildData['issuer']['taxRegime'] = 'mei'
// @ts-expect-error o regime do MEI se chama 'mei'
export const regimeErrado: InvoiceBuildData['issuer']['taxRegime'] = 'MEI'
// @ts-expect-error o leiaute é 'pL009' ou 'pL010'
export const leiaute: InvoiceBuildData['schemaVersion'] = '4.00'
// @ts-expect-error o campo se chama tpNfDebito
export const nomeErrado: Partial<InvoiceBuildData> = { tpNFDebito: '03' }
// @ts-expect-error a nota exige emitente, modelo e ambiente
buildInvoice({ items: [] })
