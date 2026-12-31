// Conferido pelo tsc --strict, sem executar: garante a tipagem da API de
// NFS-e Municipal exposta em index.d.ts.
import {
  listarMunicipiosNfseSuportados,
  NfseMunicipalClient,
  obterInfoProvedorNfse,
  resolverMunicipioNfse,
} from '../index'
import type {
  NfseMunicipalCapabilities,
  NfseMunicipalConfiguracao,
  NfseMunicipalDestino,
  NfseMunicipalEmitInput,
  NfseMunicipalEmitOutput,
  NfseMunicipalInfoMunicipio,
  NfseMunicipalLoteOutput,
} from '../index'

type Pfx = ConstructorParameters<typeof NfseMunicipalClient>[0]

export function consultarCatalogo(): [
  NfseMunicipalDestino | null,
  NfseMunicipalInfoMunicipio | null,
  Array<NfseMunicipalInfoMunicipio>,
] {
  return [
    resolverMunicipioNfse('3550308'),
    obterInfoProvedorNfse('5300108'),
    listarMunicipiosNfseSuportados(),
  ]
}

export async function emitirMunicipal(
  pfx: Pfx,
  input: NfseMunicipalEmitInput,
): Promise<[NfseMunicipalCapabilities, NfseMunicipalEmitOutput, NfseMunicipalLoteOutput, string | null]> {
  const cfg: NfseMunicipalConfiguracao = {
    codigoMunicipio: '5300108',
    codigoTom: '7493',
    ambiente: '2',
    cnpj: '12345678000190',
    inscricaoMunicipal: '12345678',
    credenciais: { usuario: 'fiscal', senha: '123' },
  }
  const client = new NfseMunicipalClient(pfx, 'senha', cfg)
  const caps = client.capabilities()
  const nota = await client.emitir(input)
  const lote = await client.emitirLote({
    numeroLote: 1,
    emitente: input.emitente,
    rps: [input.rps],
    modoSincrono: true,
  })
  const link = client.gerarLink({
    numeroNfse: nota.numeroNfse ?? '1',
    codigoVerificacao: nota.codigoVerificacao,
    cnpjPrestador: input.emitente.cnpj,
    codigoMunicipio: cfg.codigoMunicipio,
  })
  return [caps, nota, lote, link]
}

/** Município fora do catálogo: provedor indicado pelo nome, com endereço informado. */
export function clienteForaDoCatalogo(pfx: Pfx): NfseMunicipalCapabilities {
  const cfg: NfseMunicipalConfiguracao = {
    codigoMunicipio: '3100104',
    ambiente: '1',
    provedor: 'Fiorilli',
    endpointOverride: 'https://webservice.exemplo/IssWebWS',
    credenciais: { usuario: 'usuario', senha: 'senha' },
  }
  return new NfseMunicipalClient(pfx, 'senha', cfg).capabilities()
}

// @ts-expect-error ambiente só aceita '1' ou '2'
export const ambienteInvalido: NfseMunicipalConfiguracao = { codigoMunicipio: '5300108', ambiente: '3' }
