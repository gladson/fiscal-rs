# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `InvoiceItemData::icms_v_bc`: base de cálculo do ICMS (`vBC`) informada no item, para
  quando ela difere do valor do produto: redução de base, desconto ou frete na base. A base
  informada também é a somada em `ICMSTot/vBC`. O campo é opcional e, sem ele, a base
  continua sendo o `vProd`.
- Módulo `xml_parser`: `parse_nfe_xml` lê uma NF-e ou NFC-e emitida (`<NFe>` ou `<nfeProc>`)
  para `InvoiceBuildData`, com protocolo, cancelamento, QR Code e os totais do XML. Os limites
  do modelo estão na documentação do módulo. A base do ICMS vai para `icms_v_bc` quando difere
  do valor do produto. `XmlNode` serve para ler outros documentos.
- `CalculationMethod::RtcByDate`: opção em que `vItem` e `vNFTot` só somam IBS, CBS e IS a
  partir de 01/03/2027, e os dois sempre batem entre si, como pedem as regras VB01-10,
  VB01-20 e W60-10. Vale para quem usa `V1` ou `V2`, que calculam o mesmo `vNF`. O padrão não
  mudou.
- `faturamento_direto_sem_st`: opção que, no faturamento direto de veículo novo (`tpOp` 2),
  deixa `vST`, `vFCPST`, `vICMSMonoReten` e `vIPIDevol` fora do `vNF`, como na exceção 1 da
  regra W16-10. O padrão é `false` e a saída não muda para quem não a usa.
- `TaxRegime::Mei`, o `CRT` 4 da NT 2024.001. Usa CSOSN, como o Simples Nacional. O MEI não
  informa o grupo `IBSCBS` (NT 2026.005): com `ibs_cbs` no item ou `ibs_cbs_tot` na nota, a
  geração devolve um erro, exceto em devolução e em retorno por recusa, que espelham a nota de
  origem.
- `try_build_total`, que recusa valores fora do leiaute.
- Campos novos da NT 2025.002 no item: `gRedBC`, `indTransicao408`, `gALCZFMCBS`, `pDevTrib`,
  `dPerda`, `xDecPag` e `competApur` de `gTransfCred`. No cabeçalho, `refDFeAnt` de
  `gCompraGov`.
- `bem_capital_usado`, para `indBemMovelUsado` 2 e 3.
- Os demais campos da reforma na NF-e e na NFC-e, todos opcionais e só no leiaute PL_010:
  - na nota: `tpNFDebito`, `tpNFCredito`, `cIndOp` e `gPgtoVinc`;
  - no emitente: `tpRegimeIBSCBS`, `ISUFEmit`, `gIdentificacaoAdicional` e `gContranotaPR`;
  - no destinatário: `cCIBObra` e `gIdentificacaoAdicional`;
  - no item: `nDPI`, `vUnComLiq`, `vProdLiq`, `cAtivSN`, `identProd`,
    `ICMSPrevistoPagtoAntecip`, `gTribSN`, `gPagAntecipado`, `indRefPerda` e mais de um
    `DFeReferenciado` (`dfe_referenciados`);
  - nos totais: `vProdLiqTot`, somado pela biblioteca, e `gTribSN`.
- Com `nDPI` em algum item, o II não entra em `vII` nem em `vNF` dos totais, como nas
  regras W11-10 e W16-10.
- Um valor fora do leiaute nesses campos é um erro com o nome do campo.
- `so_ibs_cbs`, que deixa ICMS, PIS e COFINS fora do item, como pedem as notas de crédito
  e de débito.
- `add_inf_paa` e `InvoiceBuilder::inf_paa`, para o grupo `infPAA`. Vêm depois do XML
  pronto, porque o provedor assina a chave de acesso.
- No JSON, `indDoacao` de `IbsCbsData` agora pode faltar e vale `false`.

### Changed

- `InvoiceBuildData` ganhou cinco campos. Quem monta a struct campo a campo em Rust
  precisa incluí-los; por JSON ou pelo `InvoiceBuilder`, nada muda.
- `gTransfCred` sem `competApur` agora é um erro, porque o leiaute atual recusa a nota.
- `vBCIBSCBS` vazio não sai mais no XML.

### Fixed

- O FCP-ST dos itens com CSOSN 201, 202, 203 e 900 entra em `vFCPST` e em `vNF`, como já
  entrava com CST. Também entra em `vItem` e `vNFTot`. **O valor da nota muda** para quem
  informa `icms_v_fcp_st` nesses itens: antes, o `vNF` saía menor que o devido. O
  pagamento informado precisa acompanhar o novo total.
- `II` e `ISSQN` saem antes de `PIS` e `COFINS`. Na ordem antiga, o esquema recusava toda
  nota com um desses grupos.
- `vUnCom` e `vUnTrib` saem exatos. Desde R$ 524.288,06, alguns valores saíam com erro nas
  últimas casas: R$ 1.234.567,89 virava `1234567.8899999999`.
- `format_cents`, `format_rate` e `format_rate4` só usam inteiros. Com menos de 2 casas, a
  metade agora se afasta do zero.
- Os totais da nota não passam mais por ponto flutuante.
- `vIBS`, `vCBS` ou `vIS` do total fora do leiaute agora é um erro. Antes contava como zero,
  sem aviso, no `vNFTot`.
- O QR Code da NFC-e recusa versão, identificador do CSC, ambiente, tipo de emissão, data ou
  valor total inválido. Antes, o texto inválido virava zero, dia 01 ou o valor padrão, e a
  falta do `vNF` na emissão offline virava R$ 0,00.

## [0.7.2](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.7.1...fiscal-core-v0.7.2) - 2026-07-04

### Fixed

- *(deps)* bump quick-xml to 0.41 and anyhow to 1.0.103 for RUSTSEC advisories

## [0.7.1](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.7.0...fiscal-core-v0.7.1) - 2026-07-04

### Fixed

- *(core)* clean clippy -D warnings in fiscal-core

### Other

- Merge pull request #40 from tfiliano/fix/xfant-empty

## [0.7.0](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.6.1...fiscal-core-v0.7.0) - 2026-03-14

### Added

- *(napi)* add ContingencyManager class + contingencyForState
- *(napi)* expose full public API — 90 exports
- *(napi)* add Node.js native binding via napi-rs

### Other

- Merge pull request #18 from JoaoHenriqueBarbosa/feat/napi-node-binding
- *(napi)* serde deserializes directly into InvoiceBuildData

## [0.6.1](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.6.0...fiscal-core-v0.6.1) - 2026-03-13

### Other

- *(core)* split types.rs into 15 modules (3855 lines)
- *(core)* split xml_builder/det.rs into 4 modules (3825 lines)
- *(core)* split complement.rs into 7 modules (1881 lines)
- *(core)* split contingency.rs into 4 modules (1251 lines)
- *(core)* split tax_icms.rs into 7 modules (2771 lines)
- *(core)* split tax_ibs_cbs.rs into 7 modules (1848 lines)
- *(core)* split newtypes.rs into 6 modules (1057 lines)

## [0.6.0](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.5.1...fiscal-core-v0.6.0) - 2026-03-13

### Added

- *(core)* add AccessKey::validate_uf for key-UF validation

### Fixed

- *(convert)* resolve 3 dead fields — emit gCompraGov, remove redundant n_item/icms_tag
- *(clippy)* allow dead_code on fields parsed but not yet consumed by builders

### Other

- *(convert)* split builder into 7 focused modules + fix missing XML sections
- *(convert)* split builder.rs into 7 focused modules
- *(convert)* split monolithic convert.rs into 6 modules + expand TXT entity coverage

## [0.5.1](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.5.0...fiscal-core-v0.5.1) - 2026-03-13

### Fixed

- *(clippy)* use str::repeat instead of manual iterator in pad_decimal
- *(parity)* round 9 — 11 fixes from blind audit with real execution

## [0.5.0](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.4.0...fiscal-core-v0.5.0) - 2026-03-13

### Fixed

- *(tests)* add missing IbgeCode import in optional.rs tests
- *(parity)* event protocol validates cStat before idLote like PHP

### Other

- Merge branch 'worktree-agent-aa24343d'
- Merge branch 'worktree-agent-ade87118'
- Merge branch 'worktree-agent-a420714f'
- Merge branch 'worktree-agent-ab761285'
- Merge branch 'worktree-agent-aa9448fb'
- Merge branch 'worktree-agent-abad2254'
- Merge branch 'worktree-agent-aaf91fd4'
- Merge branch 'worktree-agent-a5c85689'
- Merge branch 'worktree-agent-ad27b720'
- Merge branch 'worktree-agent-a55204ff'
- Merge branch 'worktree-agent-a0aade6b'
- Merge branch 'worktree-agent-afbe5f78'

## [0.4.0](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.3.0...fiscal-core-v0.4.0) - 2026-03-13

### Added

- *(parity)* round 7 — 26 disparidades PHP vs Rust resolvidas

### Other

- *(fmt)* aplicar cargo fmt nos testes de cobertura
- *(coverage)* elevar cobertura de 76.59% para 94.00% (98.20% excl. client.rs)

## [0.3.0](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.2.0...fiscal-core-v0.3.0) - 2026-03-13

### Added

- *(parity)* round 6 — paridade completa com PHP sped-nfe

### Other

- *(clippy)* corrigir collapsible_if, too_many_arguments, manual_map

## [0.2.0](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.1.2...fiscal-core-v0.2.0) - 2026-03-13

### Added

- *(parity)* round 5 — últimas disparidades, paridade total com PHP
- *(parity)* IBS/CBS, IS, eventos RTC — reforma tributária completa
- *(parity)* round 4 — download, CSC, lote, conciliação, cana, ICMS mono, gzip
- *(parity)* round 3 — byte-exact PHP alignment, DI, detExport, impostoDevol, prorrogação
- *(parity)* implement cancelRegister, EPEC, 6 events, combustíveis, ISSQN

### Fixed

- *(parity)* comprehensive PHP alignment — URLs, totals, requests, XML builder

### Other

- *(fmt)* apply cargo fmt

## [0.1.2](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.1.1...fiscal-core-v0.1.2) - 2026-03-12

### Fixed

- *(api)* restore backward-compatible build_tech_responsible(1 param)
- *(sefaz)* align mTLS, SOAP, signing, and XML with PHP sped-nfe

### Other

- *(fmt)* apply cargo fmt

## [0.1.1](https://github.com/gladson/fiscal-rs/compare/fiscal-core-v0.1.0...fiscal-core-v0.1.1) - 2026-03-12

### Other

- *(meta)* add keywords and categories to all crates for crates.io discovery
