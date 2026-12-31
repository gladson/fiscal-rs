# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Primeira versão, experimental: alíquotas do IBS e da CBS por data, de 2026 a 2028, e
  cálculo de alíquota efetiva, diferimento, valor do tributo e totais.
- Tabelas oficiais de CST e cClassTrib (IT 2025.002 v1.80) e de cCredPres (v1.70), geradas a
  partir das planilhas do Portal da NF-e.
- `adaptadores::nfe`: gera `gIBSCBS` e `IBSCBSTot` da NF-e e da NFC-e a partir do cálculo.
- `adaptadores::nfe::calcular`: faz os grupos dos itens e os totais a partir da data, dos
  códigos e das bases. Recusa os códigos que exigem grupos ainda não calculados.
- `conferir_nfe` e `conferir_valor_total_nfe`: apontam as regras da NT 2025.002 v1.62 que a
  nota não cumpre. Aceitam R$ 0,01 de diferença e recusam R$ 0,02. As exceções de alíquota e
  de falta do `gIBSCBS` seguem `tpNFCredito`, `tpNFDebito` e `tpRegimeIBSCBS`.
- `conferir_campos_nfe`: confere os campos da reforma que não são valores de IBS e CBS, pelas
  NTs 2025.002 v1.62, 2026.001, 2026.005, 2026.006 e 2026.008.
- `conferir_campos_nfe` também confere o MEI (`CRT` 4): CSOSN e CFOP pelas regras N12a-80 a
  N12a-91 (NT 2024.001 v1.20) e I08-141, e os campos da reforma que ele não informa.
- `conferir_nfe_xml`: aplica as três conferências a uma NF-e ou NFC-e já emitida, a partir do
  XML.
- Módulo `nfse`: prévia (`prever`) e conferência (`conferir_dps` e `conferir_nfse`) do IBS e
  da CBS da NFS-e nacional 1.02, pelas regras do Anexo I v1.02. Inclui compra
  governamental, crédito presumido e tributação regular.
- `nfse::ler_nfse`: preenche a entrada da conferência com o XML da NFS-e devolvida. Não valida
  a assinatura nem o esquema.
