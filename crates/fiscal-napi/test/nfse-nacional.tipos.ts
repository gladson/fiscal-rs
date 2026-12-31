// Conferido pelo tsc, sem executar: os tipos do index.d.ts servem para emitir,
// cancelar e receber uma NFS-e Nacional.
import {
  buildNfseNacionalDpsXml,
  buildNfseNacionalEventoXml,
  NfseAdnClient,
  NfseNacionalClient,
  parseNfseNacionalEventoXml,
  parseNfseNacionalXml,
  signNfseNacionalDpsXmlWithAlgorithm,
  signNfseNacionalEventoXmlWithAlgorithm,
} from '../index'
import type {
  NfseNacionalConfiguracao,
  NfseNacionalDps,
  NfseNacionalErro,
  NfseNacionalEvento,
  NfseNacionalEventoParseado,
  NfseNacionalParametroMunicipal,
  NfseNacionalParseada,
} from '../index'

type Pfx = ConstructorParameters<typeof NfseNacionalClient>[0]
type Pem = { chave: string; certificado: string }
const config: NfseNacionalConfiguracao = { ambiente: '2', contrato: { rotaEmissao: '/nfse' } }

export const dps: NfseNacionalDps = {
  ide: {
    tpAmb: '2',
    dhEmi: '2026-12-20T10:00:00-03:00',
    verAplic: '1.0',
    serie: '1',
    nDps: 1,
    dCompet: '2026-12-20',
    tpEmit: '1',
    finNfse: '0',
    cLocEmi: '3550308',
  },
  prest: { doc: { cnpj: '12345678000190' }, regTrib: { opSimpNac: '1', regEspTrib: '0' } },
  indDest: '0',
  serv: { cLocPrestacao: '3550308', cTribNac: '010101', xDescServ: 'Serviço de teste' },
  valores: { vServ: '100.00', trib: { tribMun: { tribIssqn: '1', tpRetIssqn: '1' }, indTotTrib: '0' } },
}

export async function emitir(pfx: Pfx, pem: Pem): Promise<string | undefined> {
  const { xml, id } = buildNfseNacionalDpsXml(dps)
  const assinada: string = signNfseNacionalDpsXmlWithAlgorithm(xml, pem.chave, pem.certificado, 'sha1')
  const sefin = new NfseNacionalClient(pfx, 'senha', config)
  try {
    return (await sefin.emitirDps(assinada)).chave
  } catch (e) {
    const erro = e as NfseNacionalErro
    if (erro.code === 'ENVIO_INCERTO') return (await sefin.consultarDps(id))?.chave
    throw e
  }
}

export async function cancelar(pfx: Pfx, pem: Pem, chNfse: string): Promise<string> {
  const evento: NfseNacionalEvento = {
    tpAmb: '2',
    verAplic: '1.0',
    dhEvento: '2026-12-21T11:00:00-03:00',
    autor: { cnpj: '12345678000190' },
    chNfse,
    detalhe: { cancelamento: { cMotivo: '2', xMotivo: 'Serviço não prestado' } },
  }
  const assinado = signNfseNacionalEventoXmlWithAlgorithm(
    buildNfseNacionalEventoXml(evento), pem.chave, pem.certificado, 'sha1')
  return (await new NfseNacionalClient(pfx, 'senha', config).registrarEvento(assinado)).xml
}

export async function receber(pfx: Pfx, nsu: number): Promise<number> {
  const { documentos, ultimoNsu } = await new NfseAdnClient(pfx, 'senha', config).distribuirDfe(nsu, { lote: true })
  for (const { nsu: numero, xml } of documentos) console.log(numero, xml)
  return ultimoNsu ?? nsu
}

export async function danfseEParametros(
  pfx: Pfx,
  chave: string,
): Promise<[Pfx, NfseNacionalParametroMunicipal, NfseNacionalParseada, NfseNacionalEventoParseado]> {
  const sefin = new NfseNacionalClient(pfx, 'senha', config)
  const pdf = await sefin.obterDanfse(chave)
  const param = await sefin.consultarParametros('3550308', { tipo: 'aliquota', cTribNac: '010101', competencia: '2026-12' })
  const nfseParsed = parseNfseNacionalXml('<NFSe/>')
  const eventoParsed = parseNfseNacionalEventoXml('<evento/>')
  return [pdf, param, nfseParsed, eventoParsed]
}

// @ts-expect-error dinheiro é texto, e não centavos
export const centavos: NfseNacionalDps['valores'] = { vServ: 10000 }
// @ts-expect-error o ADN não emite notas
export const trocado = (adn: NfseAdnClient) => adn.emitirDps('')
