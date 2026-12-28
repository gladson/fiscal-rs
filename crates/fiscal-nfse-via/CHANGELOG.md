# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `calculo::AliquotasIbsCbs::vigentes`: alíquotas padrão do IBS e da CBS na data de
  competência.
- `regras::conferir_aliquotas`: conferência opcional dessas alíquotas. As de 2026 são
  recusadas a partir de 01/03/2027. O resultado de `conferir_nota` não mudou.
- Primeira versão, experimental: chave de acesso, XML da nota e dos eventos, cálculo,
  regras locais e cliente REST da NFS-e Via 1.01. Nada foi validado no Ambiente Nacional, e
  as rotas e os campos REST ainda precisam ser confirmados no Swagger.
