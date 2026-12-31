# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `render_danfe` e `render_danfe_xml`: DANFE da NF-e em folha A4, em retrato ou paisagem, no
  modelo do Manual de Orientação do Contribuinte ou no da NT 2026.010, com IBS, CBS e Imposto
  Seletivo.
- `render_danfce` e `render_danfce_xml`: DANFE da NFC-e em bobina de 80 ou 58 mm, com a altura
  exata do conteúdo, ou em folha A4.
- `render_damdfe` e `render_damdfe_xml`: DAMDFE do MDF-e em folha A4, com os quatro modais,
  seguro, produto predominante e documentos vinculados.
- `render_danfse` e `render_danfse_xml`: DANFSe em folha A4, sem consulta a servidor, para a NFS-e
  Nacional 1.01 e 1.02, no modelo da NT SE/CGNFS-e 008/2026, e para a municipal, no padrão ABRASF
  ou de São Paulo.
- `DanfeDoc`, `DamdfeDoc` e `DanfseDoc`: os dados impressos, lidos do XML ou montados antes da
  emissão.
- Feature `embed-fonts`: fontes TrueType informadas por quem chama, no lugar das fontes padrão.
- Feature `png`: logo em PNG. JPEG funciona sem feature.
