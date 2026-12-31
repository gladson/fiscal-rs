# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Provedores ABRASF Tier 2: Fiorilli, Betha, Pronim, EloTech, Tributus e Sintese. Lages entrou no
  catálogo, pela Betha. Tributus e Sintese usam o perfil 2.04 padrão, não confirmado com o
  provedor. A EloTech vai sem assinatura WS-Security: onde a prefeitura a exigir, a emissão não
  funciona.

### Changed

- **Incompatível:** `AbrasfProfile` tem o campo `nomes_operacao`, e `SoapStyle` tem variantes novas.
- O `Debug` de `CredenciaisProvedor` mascara também o usuário.
- **Incompatível:** `build_lote_rps` e `build_lote_rps_v2` devolvem `Result`.

### Fixed

- Alíquota do ISS que não é percentual de 0 a 100 com até duas casas agora é um erro. Antes,
  um texto inválido saía como zero no lote de São Paulo, sem aviso.

## [0.1.1](https://github.com/gladson/fiscal-rs/compare/fiscal-nfse-mun-v0.1.0...fiscal-nfse-mun-v0.1.1) - 2026-07-06

### Other

- updated the following local packages: fiscal-crypto

## [0.1.0](https://github.com/gladson/fiscal-rs/releases/tag/fiscal-nfse-mun-v0.1.0) - 2026-07-04

### Added

- *(nfse-mun)* add fiscal-nfse-mun — municipal NFS-e (SP/ABRASF/Simpliss)
