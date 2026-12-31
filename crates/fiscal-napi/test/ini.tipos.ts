// Conferido pelo tsc --noEmit --strict, sem executar: o que sai da leitura de INI entra direto
// no montador de cada documento.
import {
  buildInvoice,
  buildMdfeEventXml,
  buildMdfeXml,
  buildNfseNacionalDpsXml,
  buildNfseNacionalEventoXml,
  mdfeIniToXml,
  nfeIniToXml,
  nfseNacionalIniToXml,
  parseMdfeEventoIni,
  parseMdfeIni,
  parseNfeEventoIni,
  parseNfeIni,
  parseNfseCancelamentoIni,
  parseNfseMunicipalIni,
  parseNfseNacionalIni,
} from '../index'
import type {
  InvoiceBuildData,
  NfeIniEvento,
  NfeIniLoteEventos,
  NfseCancelamentoIni,
  NfseMunicipalEmitInput,
  NfseNacionalDpsGerada,
  NfseNacionalIni,
} from '../index'

export function nota(ini: string): string {
  const dados: InvoiceBuildData = parseNfeIni(ini)
  const { xml, accessKey }: { xml: string; accessKey: string } = nfeIniToXml(ini)
  return buildInvoice(dados).xml + xml + accessKey
}

export function eventosDaNota(ini: string): string[] {
  const lote: NfeIniLoteEventos = parseNfeEventoIni(ini)
  return lote.eventos.map((evento: NfeIniEvento) => {
    const { cancelamento, epec, itens } = evento.detalhe
    if (cancelamento) return cancelamento.nProt + cancelamento.xJust
    // Dinheiro em centavos inteiros.
    if (epec) return (epec.vNf + epec.vIcms).toFixed(0)
    return (itens?.itens ?? []).map((i) => i.quantidade ?? String(i.vIbs)).join()
  })
}

export function manifesto(ini: string, evento: string): string {
  const xml: string = mdfeIniToXml(ini)
  const lido = parseMdfeEventoIni(evento)
  // `tipo` diz quais campos o detalhe tem.
  if (lido.detalhe.tipo === 'encerramento') return lido.detalhe.dtEnc + lido.header.chMdfe
  if (lido.detalhe.tipo === 'inclusao_condutor') return lido.detalhe.cpf
  return xml + buildMdfeXml(parseMdfeIni(ini)) + buildMdfeEventXml(lido)
}

export function servico(ini: string): string {
  const { dps, substituicao }: NfseNacionalIni = parseNfseNacionalIni(ini)
  const gerada: NfseNacionalDpsGerada = nfseNacionalIniToXml(ini)
  return buildNfseNacionalDpsXml(dps, substituicao).xml + gerada.id
}

export function servicoMunicipal(ini: string): number {
  const entrada: NfseMunicipalEmitInput = parseNfseMunicipalIni(ini)
  return entrada.rps.servico.valorCentavos
}

export function cancelamento(ini: string): string {
  const { municipal, nacional }: NfseCancelamentoIni = parseNfseCancelamentoIni(ini)
  if (nacional) return buildNfseNacionalEventoXml(nacional)
  return municipal?.dados.numeroNfse ?? ''
}

// @ts-expect-error a leitura recebe o texto do arquivo, não um Buffer
parseNfeIni(new Uint8Array())
// @ts-expect-error o campo se chama nProt
export const nomeErrado = (e: NfeIniEvento) => e.detalhe.cancelamento?.protocolo
// @ts-expect-error o tipo do evento é 'encerramento'
export const tipoErrado = (e: ReturnType<typeof parseMdfeEventoIni>) => e.detalhe.tipo === '110112'
