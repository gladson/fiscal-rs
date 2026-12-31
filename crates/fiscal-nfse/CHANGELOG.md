# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `national_client` (feature `national-client`), **experimental**: cliente REST da Sefin
  Nacional e do ADN. Emite a DPS, consulta a NFS-e e a DPS, registra e consulta eventos e
  distribui documentos por NSU. Nunca foi usado contra os servidores oficiais, e a maior
  parte dos campos do JSON ainda precisa ser confirmada no Swagger. Rotas e campos ficam
  em `Contrato` e podem ser trocados.
- `evento_102`: pedido de registro dos eventos do contribuinte no leiaute 1.02
  (cancelamento, solicitação de análise fiscal, confirmação e rejeição).
- `nfse_102::build_dps_substituta_xml`: DPS que substitui uma NFS-e.
- `nfse_102::id_dps`: identificador da DPS, para guardar antes do envio.

### Fixed

- `nfse_102`: o endereço no exterior de prestador, tomador, destinatário e intermediário sai
  com `cEndPost` e `xEstProvReg`, os nomes do leiaute 1.02. Antes saía com `cEnd` e `xEst`, e
  o XSD recusava a DPS. Os campos `c_end` e `x_est` mantêm o nome na API, mas o leiaute exige
  os dois: sem um deles, a geração devolve um erro.
- `nfse_102`: valores e percentuais entre 0 e 1, como `0.50`, são aceitos. Um decimal vazio
  passa a ser recusado antes de gerar o XML.
- `parse_nfse_xml` e `parse_evento_xml` leem o texto inteiro quando ele tem uma entidade. Antes,
  `Silva &amp; Filhos` virava `Filhos`.

## [0.1.2](https://github.com/gladson/fiscal-rs/compare/fiscal-nfse-v0.1.1...fiscal-nfse-v0.1.2) - 2026-07-06

### Other

- updated the following local packages: fiscal-crypto

## [0.1.1](https://github.com/gladson/fiscal-rs/compare/fiscal-nfse-v0.1.0...fiscal-nfse-v0.1.1) - 2026-07-04

### Other

- updated the following local packages: fiscal-crypto
