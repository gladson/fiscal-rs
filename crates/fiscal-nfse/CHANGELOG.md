# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.2](https://github.com/gladson/fiscal-rs/compare/fiscal-nfse-v0.1.1...fiscal-nfse-v0.1.2) - 2026-07-06

### Other

- updated the following local packages: fiscal-crypto

## [0.1.1](https://github.com/gladson/fiscal-rs/compare/fiscal-nfse-v0.1.0...fiscal-nfse-v0.1.1) - 2026-07-04

### Other

- updated the following local packages: fiscal-crypto
## Próxima versão

- adiciona infraestrutura HTTP/mTLS nacional parcial e opcional, sem tráfego fiscal por padrão;
- registra explicitamente a lacuna de contrato Swagger v2 quando o endpoint
  oficial não está acessível.
- adiciona teste local de mTLS com PKI sintética fixa, sem tráfego fiscal real;
- preserva prefixo da URL, exige HTTPS, desativa redirects e não repete POST;
- limita a leitura incremental das respostas e expõe status, headers, JSON,
  bytes e erros sem alegar cliente Sefin/ADN completo.
