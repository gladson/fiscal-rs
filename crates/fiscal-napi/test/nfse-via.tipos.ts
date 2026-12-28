// Conferido pelo tsc, sem executar: os tipos do index.d.ts servem para emitir e
// enviar uma NFS-e Via.
import {
  buildNfseViaEventoXml,
  buildNfseViaXml,
  calcularNfseVia,
  NfseViaClient,
  signNfseViaXmlWithAlgorithm,
} from '../index'
import type { NfseVia, NfseViaErro, NfseViaEvento, NfseViaValores } from '../index'

export async function emitir(
  base: Omit<NfseVia, 'valores'>,
  pfx: ConstructorParameters<typeof NfseViaClient>[0],
  pem: { chave: string; certificado: string },
): Promise<string> {
  const valores: NfseViaValores = calcularNfseVia({ vServ: 3000, modPagamento: '1', pAliqIssqn: 175 }, base.dhCompet)
  const { xml, chave } = buildNfseViaXml({ ...base, valores }, 1, 1234567)
  const assinado: string = signNfseViaXmlWithAlgorithm(xml, pem.chave, pem.certificado, 'sha1')
  const cliente = new NfseViaClient(pfx, 'senha', { ambiente: '2', contrato: { rotaNota: '/recepcao/nfsev' } })
  try {
    const { protocolo } = await cliente.enviarNota(chave, assinado)
    const { situacao } = await cliente.consultarProtocolo(protocolo)
    return situacao === 'validado' ? protocolo : ''
  } catch (e) {
    const erro = e as NfseViaErro
    if (erro.code === 'ENVIO_INCERTO' && erro.identificador) await cliente.consultarChave(erro.identificador)
    throw e
  }
}

export const evento = (chNfseVia: string): string => {
  const dados: NfseViaEvento = {
    tpAmb: '2',
    verAplic: '1.0',
    dhEvento: '2026-12-27T11:00:00-03:00',
    chNfseVia,
    detalhe: { cancelamento: { xMotivo: 'Serviço não prestado' } },
  }
  return buildNfseViaEventoXml(dados)
}

// @ts-expect-error o código 3 não existe em tpAmb
export const ambienteInvalido: NfseVia['tpAmb'] = '3'
// @ts-expect-error a configuração exige o ambiente
export const semAmbiente = new NfseViaClient(new Uint8Array() as never, 'senha', {})
