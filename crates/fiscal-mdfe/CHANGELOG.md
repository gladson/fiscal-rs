# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `parse_mdfe_xml`: lê um MDF-e emitido (`<MDFe>` ou `<mdfeProc>`) para `MdfeBuildData`, com
  protocolo, QR Code e totais da carga.

## [0.1.1](https://github.com/gladson/fiscal-rs/compare/fiscal-mdfe-v0.1.0...fiscal-mdfe-v0.1.1) - 2026-07-06

### Other

- updated the following local packages: fiscal-crypto

## [0.1.0](https://github.com/gladson/fiscal-rs/releases/tag/fiscal-mdfe-v0.1.0) - 2026-07-04

### Added

- *(mdfe)* add fiscal-mdfe — MDF-e (model 58) support

### Fixed

- *(deps)* bump quick-xml to 0.41 in fiscal-mdfe and fiscal-cte
