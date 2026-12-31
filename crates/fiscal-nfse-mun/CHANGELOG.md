# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Novos módulos públicos `capabilities` (`ProviderCapabilities`, `AutenticacaoSuportada`) e
  `catalog` (`DestinoNfse`, `InfoMunicipio`, `MunicipalBinding`, `NacionalMunicipalBinding`,
  `resolve_municipio`, `obter_info_municipio`, `listar_municipios_mapeados`).
- Motor ABRASF parametrizável em `abrasf` (`profile`, `parser`, `xml_ops`, `xml_rps`, `elotech`,
  `AbrasfProfile`, `AbrasfProfile::novo` e métodos `com_*`, `VersaoAbrasf`, `SoapStyle`,
  `SoapVersion`, `FormatoDataAbrasf`, `AssinaturaRegras`, `NomesOperacao` e funções `build_*`,
  `assinar_*`, `executar_*` e `parse_*`).
- Provedores Tier 1 (`ISSNet`, `Giss`, `DSF` 2.03 completo, `WebISS`, `SAOPAULO` com
  `consultar_lote`/`consultar_por_rps`/`gerar_link` e `Simpliss` com modo `NacionalMunicipal`
  DPS 1.02 + ABRASF 2.03).
- Provedores ABRASF Tier 2: Fiorilli, Betha, Pronim (`2.03` e `2.02`), EloTech, Tributus e
  Sintese. Lages entrou no catálogo, pela Betha. Tributus e Sintese usam o perfil 2.04 padrão,
  não confirmado com o provedor. A EloTech vai sem assinatura WS-Security: onde a prefeitura a
  exigir, a emissão não funciona.
- Provedores proprietários Tier 3 (`IPM`, `EL`, `ISSSalvador` e `GINFES` V3), além de
  `registry::resolve_por_nome`.
- Novos tipos no modelo comum (`model`): `ConstrucaoCivil`, `IbsCbsMunicipal`, `LoteInput`,
  `LoteOutput`, `MensagemRetorno`, `SubstituirInput`, `ConsultaRpsInput`, `ConsultaFaixaInput`,
  `TipoConsultaPeriodo`, `ConsultaPeriodoInput`, `SituacaoLote`, `ConsultaLoteOutput`,
  `SituacaoLoteOutput`, `ConsultaListaOutput`, `LinkParams` e `ConsultaLinkInput`.
- Tipo `CredenciaisProvedor` e métodos `ProviderCtx::novo` e `ProviderCtx::resolver_endpoint`.
- Novos métodos com implementação padrão no trait `MunicipalProvider`: `versao`, `capabilities`,
  `emitir_lote`, `substituir`, `consultar_lote`, `consultar_situacao_lote`, `consultar_por_rps`,
  `consultar_por_faixa`, `consultar_por_periodo`, `gerar_link` e `consultar_link`.

### Changed

- O `Debug` de `CredenciaisProvedor` mascara também o usuário.
- **Incompatível:** `build_lote_rps` e `build_lote_rps_v2` devolvem `Result`.
- **Incompatível (cancelamento de São Paulo em homologação):** `SAOPAULO::cancelar` e a função
  livre `saopaulo::cancelar` agora recusam `Ambiente::Homologacao` sem `endpoint_override` com
  `MunError::Validacao` antes de qualquer acesso à rede, porque `CancelamentoNFe` usa o mesmo
  endereço de produção sem distinguir o ambiente. Para testes em homologação, informe um
  endereço de destino explícito em `ProviderCtx::endpoint_override` (ou use `Ambiente::Producao`
  em cancelamentos reais).
- **Incompatível (roteamento dos provedores Tier 1):** `SAOPAULO`, `ISSNet`, `Giss`, `DSF`,
  `WebISS` e `Simpliss` não usam mais endereço ou código IBGE padrão quando o município não está
  mapeado para o provedor ou quando `ctx.codigo_municipio` é omitido no cancelamento e em
  consultas; municípios mapeados no catálogo para outro provedor ou para o Padrão Nacional também
  são recusados antes da rede (mesmo com `endpoint_override`). Quem dependia do fallback implícito
  deve informar `ctx.codigo_municipio` (7 dígitos IBGE mapeados para o provedor) ou
  `ProviderCtx::endpoint_override`.
- **Incompatível (novos campos em structs públicas — exige ajuste em quem monta por literal):**
  - `ProviderCtx` ganhou `codigo_municipio`, `codigo_tom`, `credenciais`, `endpoint_override` e
    `ca_adicional_pem` (prefira `ProviderCtx::novo(...)`).
  - `Servico` ganhou `valor_pis_centavos`, `valor_cofins_centavos`, `valor_inss_centavos`,
    `valor_ir_centavos`, `valor_csll_centavos`, `outras_retencoes_centavos`,
    `desconto_incondicionado_centavos`, `desconto_condicionado_centavos`, `exigibilidade_iss`,
    `responsavel_retencao`, `municipio_incidencia`, `numero_processo`, `construcao_civil` e
    `ibscbs` (use `..Default::default()`).
  - `Rps` ganhou `competencia` e `outras_informacoes` (use `..Default::default()`).
  - `Intermediario` ganhou `razao_social` e `c_mun` (use `..Default::default()`).
- **Incompatível (novas variantes em enum público — exige ajuste em `match` exaustivo):**
  - `MunError` ganhou `CredenciaisAusentes(&'static str)`,
    `EnvioIncerto { identificador, motivo }` e `Rejeicao { http, mensagens, raw }`.
- Guarulhos (`3518800`) e Caraguatatuba (`3513801`) passaram a resolver para `Giss` no catálogo e
  em `registry::resolve` (`SigIss` segue exportado por retrocompatibilidade, fora do registro
  padrão).

### Fixed

- Alíquota do ISS que não é percentual de 0 a 100 com até duas casas agora é um erro. Antes,
  um texto inválido saía como zero no lote de São Paulo, sem aviso.
- Preservação de entidades XML nomeadas/numéricas e blocos CDATA nos parsers `quick-xml` de IPM e
  ABRASF, além de tratamento de XML truncado/malformado no IPM como `MunError::EnvioIncerto` na
  escrita e `MunError::Xml` na consulta.
- Recusa pré-rede de operações em homologação sem `endpoint_override` no `EL` (sem URL pública
  de homologação) e no cancelamento do `IPM` (a NTE 35/2021 §4.2 e §4.8 não prevê `<nfse_teste>`
  no cancelamento).

## [0.1.1](https://github.com/gladson/fiscal-rs/compare/fiscal-nfse-mun-v0.1.0...fiscal-nfse-mun-v0.1.1) - 2026-07-06

### Other

- updated the following local packages: fiscal-crypto

## [0.1.0](https://github.com/gladson/fiscal-rs/releases/tag/fiscal-nfse-mun-v0.1.0) - 2026-07-04

### Added

- *(nfse-mun)* add fiscal-nfse-mun — municipal NFS-e (SP/ABRASF/Simpliss)
