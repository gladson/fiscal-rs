// Conferido pelo tsc, sem executar: os tipos dos PDFs, da leitura e da conferência de assinatura.
import {
  buildInvoice,
  buildMdfeXml,
  gerarDamdfePdf,
  gerarDanfcePdf,
  gerarDanfePdf,
  gerarDanfsePdf,
  parseMdfeXml,
  parseNfeXml,
  verifyXmlSignature,
} from '../index'
import type {
  DamdfePdfOpcoes,
  DanfcePdfOpcoes,
  DanfePdfOpcoes,
  DanfsePdfOpcoes,
  InvoiceBuildData,
  ParsedMdfe,
  ParsedNFe,
  ParsedProtocol,
  VerifiedSignature,
} from '../index'

type Logo = NonNullable<DanfePdfOpcoes['logo']>

export function imprimir(xml: string, logo: Logo): Logo[] {
  const danfe: DanfePdfOpcoes = { orientacao: 'paisagem', modelo: 'rtc', logo, canhoto: false, marcaDagua: 'CÓPIA' }
  const danfce: DanfcePdfOpcoes = { papel: '58mm', logo, itens: false, cancelada: true, via: 'Via da empresa' }
  const damdfe: DamdfePdfOpcoes = { orientacao: 'retrato', documentos: true, encerrado: true, cancelado: false }
  const danfse: DanfsePdfOpcoes = { municipio: 'Manaus / AM', urlConsulta: '', substituida: true }
  return [
    gerarDanfePdf(xml),
    gerarDanfePdf(xml, danfe),
    gerarDanfcePdf(xml, danfce),
    gerarDamdfePdf(xml, damdfe),
    gerarDanfsePdf(xml, danfse),
  ]
}

export function ler(xml: string): string {
  const nota: ParsedNFe = parseNfeXml(xml)
  const dados: InvoiceBuildData = nota.invoice
  const total: number = nota.totals.vNf ?? 0
  const grupos: string[] = nota.itemDetails.flatMap((i) => i.icms.map((c) => `${c.name}=${c.value}`))
  const manifesto: ParsedMdfe = parseMdfeXml(xml)
  const protocolos: Array<ParsedProtocol | null | undefined> = [nota.protocol, manifesto.protocol]
  const assinaturas: VerifiedSignature[] = verifyXmlSignature(xml).signatures
  const algoritmo: 'sha1' | 'sha256' | undefined = assinaturas[0]?.digestAlgorithm
  return [buildInvoice(dados).xml, buildMdfeXml(manifesto.mdfe), total, algoritmo, protocolos.length, ...grupos].join()
}

// @ts-expect-error o papel é '80mm', '58mm' ou 'a4'
gerarDanfcePdf('', { papel: '76mm' })
// @ts-expect-error a nota é cancelada, e o manifesto, cancelado
gerarDanfePdf('', { cancelado: true })
// @ts-expect-error a chave se chama accessKey
export const chave: string = parseNfeXml('').chave
