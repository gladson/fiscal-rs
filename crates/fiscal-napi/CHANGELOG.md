# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Leitura de arquivos INI: `parseNfeIni`, `nfeIniToXml`, `parseNfeEventoIni`, `parseMdfeIni`,
  `mdfeIniToXml`, `parseMdfeEventoIni`, `parseNfseNacionalIni`, `nfseNacionalIniToXml`,
  `parseNfseMunicipalIni` e `parseNfseCancelamentoIni`. O erro tem `code: 'INI_INVALIDO'`,
  `secao`, `chave`, `linha` e `motivo`.
- NFS-e Nacional 1.02, **experimental**: `buildNfseNacionalDpsXml`,
  `buildNfseNacionalEventoXml`, as funções de assinatura e os clientes `NfseNacionalClient`
  (Sefin) e `NfseAdnClient` (ADN). Nada foi enviado aos servidores do governo, e a maior parte
  dos campos do JSON ainda precisa ser confirmada no Swagger.
- `index.d.ts` traz o tipo `InvoiceBuildData` e os dos grupos dela, com a descrição de cada
  campo em português. O pacote publicado mantém os comentários.
- `NfseMunicipalClient` atende Fiorilli, Betha, Pronim, EloTech, Tributus e Sintese. Para município
  fora do catálogo, informe `provedor` e `endpointOverride`.
- `calcularIbsCbs`, `conferirNfe` e `conferirNfse`: cálculo e conferência do IBS e da CBS.
  Experimentais.
- `faturamentoDiretoSemSt`: opção da nota que deixa a ST fora do `vNF` no faturamento direto
  de veículo novo. O padrão não muda.
- `taxRegime: 'mei'`, o `CRT` 4. `conferirNfe` aponta CSOSN e CFOP que o MEI não pode usar.
- `gerarDanfePdf`, `gerarDanfcePdf`, `gerarDamdfePdf` e `gerarDanfsePdf`: PDF da NF-e, da NFC-e,
  do MDF-e e da NFS-e em um `Buffer`, a partir do XML e sem navegador.
- `parseNfeXml` e `parseMdfeXml`: leem o XML para os dados que `buildInvoice` e `buildMdfeXml`
  recebem.
- `verifyXmlSignature`: confere as assinaturas do XML. Não valida o certificado.
- `addInfPaa`: inclui o Provedor de Assinatura e Autorização no XML.
- `icmsVBc` no item: base do ICMS (`vBC`) diferente do valor do produto, para redução de base,
  desconto ou frete na base. É opcional e, sem ele, a base continua sendo o `vProd`.

### Changed

- `buildInvoice` e `buildAndSignInvoice` recebem `InvoiceBuildData` no lugar de `any`. Nada
  muda em JavaScript. Em TypeScript, uma nota com nome de campo errado ou guardada em uma
  variável sem tipo pode deixar de compilar: declare a variável como `InvoiceBuildData`.

### Fixed

- O FCP-ST (`icmsVFcpSt`) dos itens com CSOSN 201, 202, 203 e 900 entra em `vFCPST` e em
  `vNF`, como já entrava com CST. **O valor da nota muda** para quem informa esse campo.
- NFS-e Nacional: o endereço no exterior sai com `cEndPost` e `xEstProvReg`, como pede o
  leiaute 1.02, e exige `cEnd` e `xEst`. Valores entre 0 e 1, como `0.50`, são aceitos.

## [0.2.0](https://github.com/gladson/fiscal-rs/releases/tag/fiscal-napi-v0.2.0) - 2026-03-14

### Added

- *(napi)* add ContingencyManager class + contingencyForState
- *(napi)* add multi-platform npm package structure
- *(napi)* expose full public API — 90 exports
- *(napi)* add AST-based codegen script for napi bindings
- *(napi)* add Node.js native binding via napi-rs

### Fixed

- *(napi)* add packageName to napi config for correct CLI resolution

### Other

- *(napi)* bump to 0.2.0 to bootstrap release-plz versioning
- *(napi)* serde deserializes directly into InvoiceBuildData
- *(gen-napi)* eliminate all regex and hardcoding from codegen
