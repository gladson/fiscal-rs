# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `parser`: leitura de INI em Rust puro, com seções indexadas, conversão exata de valores e
  datas e erro com seção, chave e linha.
- `parse_nfe_ini`, `nfe_ini_to_xml` e `parse_nfe_evento_ini`: NF-e e NFC-e 4.00 e eventos.
- `parse_mdfe_ini`, `mdfe_ini_to_xml` e `parse_mdfe_evento_ini`: MDF-e 3.00 nos quatro modais
  e os sete eventos.
- `parse_nfse_nacional_ini` e `nfse_nacional_ini_to_xml`: DPS nacional 1.02.
- `parse_nfse_municipal_ini` e `parse_nfse_cancelamento_ini`: RPS municipal e cancelamento
  municipal ou nacional.
