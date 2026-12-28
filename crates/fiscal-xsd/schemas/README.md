# Schema Bundles — Proveniência

Todos os XSDs incorporados neste diretório são artefatos públicos oficiais, distribuídos gratuitamente pelos órgãos governamentais responsáveis. A licença da crate (MIT-0) cobre apenas o código Rust; os schemas permanecem sob os termos originais de cada emissor.

## Bundles

| Diretório | Documento | Versão | Fonte oficial | Baixado em |
|-----------|-----------|--------|---------------|------------|
| `nfe_pl010/` | NF-e / NFC-e | PL_010 (leiaute 4.00) | [portalfiscal.inf.br/nfe](https://www.portalfiscal.inf.br/nfe) | 2025-04 |
| `cte_400/` | CT-e, CT-e OS, GTV-e | 4.00 | [portalfiscal.inf.br/cte](https://www.portalfiscal.inf.br/cte) | 2025-04 |
| `bpe_100/` | BP-e (modelo 63) | 1.00 | [portalfiscal.inf.br/bpe](https://www.portalfiscal.inf.br/bpe) | 2025-04 |
| `mdfe_300/` | MDF-e | 3.00 | [portalfiscal.inf.br/mdfe](https://www.portalfiscal.inf.br/mdfe) | 2025-04 |
| `nfse_101/` | NFS-e Nacional (DPS) | 1.01 (RTC) | [sped.rfb.gov.br/nfse](https://www.sped.rfb.gov.br/painel/Atos/buscar?idEdicao=&codigo=&assunto=NFS-e) | 2025-04 |
| `nfse_via_101/` | NFS-e Via (pedágio) | 1.01 atualizado | [gov.br/nfse](https://www.gov.br/nfse/pt-br/nfs-e-via/documentacao-tecnica) | 2026-12-27 |
| `abrasf_203/` | NFS-e Municipal (ABRASF) | 2.03 | [abrasf.org.br](https://www.abrasf.org.br/nfse.php) | 2025-04 |
| `saopaulo_v01/` | NFS-e SP (PMSP) | v01 | [prefeitura.sp.gov.br/nfe](https://nfe.prefeitura.sp.gov.br) | 2025-04 |
| `saopaulo_v02/` | NFS-e SP (PMSP) | v02 | [prefeitura.sp.gov.br/nfe](https://nfe.prefeitura.sp.gov.br) | 2025-04 |

## Notas

- `xmldsig-core-schema*.xsd` - assinatura digital XML, especificação W3C: <https://www.w3.org/TR/xmldsig-core/>
- Os schemas da NF-e seguem a trilha de pacotes PL_008 → PL_010; a versão PL_010 é a atualmente vigente.
- Nenhum schema foi modificado; os headers e namespaces originais foram preservados integralmente.

## NFS-e Via

- Origem: [schemas_v1-01_atualizado.zip](https://www.gov.br/nfse/pt-br/nfs-e-via/documentacao-tecnica/arquivos-dos-esquemas-xsd/schemas_v1-01_atualizado.zip)
- SHA-256 do zip: `e17ffb5eb05ecd7e7affe770fc6c88feb4e921adc7efd9ee58b4e40865f0a296`

Existe um pacote 1.01 anterior, que não aceita a modalidade de pagamento 6 (sem cobrança).
Use somente o "atualizado". O teste `pacote_xsd_e_o_oficial`, do `fiscalbr-nfse-via`,
confere o SHA-256 de cada arquivo.
