# fiscalbr-nfse-via

NFS-e Via: a nota fiscal de serviço das concessionárias de rodovia (pedágio, serviço
220101), leiaute nacional **1.01**.

> **Experimental.** O crate ainda não foi publicado nem testado contra o Ambiente
> Nacional da NFS-e Via, em produção ou em produção restrita.

## O que existe hoje

| Parte | Situação |
|-------|----------|
| CNPJ, numérico e alfanumérico | Implementado |
| Chave de acesso de 50 posições e seu dígito verificador | Implementado |
| Identificadores da nota (`VIA…`) e dos eventos (`EVT…`) | Implementado |

## Uso

O nome usado no código é `fiscal_nfse_via`:

```rust
use fiscal_nfse_via::{AnoMes, ComponentesChave, TipoEvento, ViaError};

fn main() -> Result<(), ViaError> {
    let chave = ComponentesChave {
        trecho: "0000100".into(),
        amb_ger: 1,
        cnpj: "11222333000181".parse()?,
        numero: 1,
        serie: "001".into(),
        ano_mes: AnoMes::new(2026, 12)?,
        codigo_numerico: 1_234_567,
    }
    .gerar()?;

    println!("{}", chave.id_nfse_via());
    println!("{}", chave.id_evento(TipoEvento::Cancelamento, 1)?);
    Ok(())
}
```

## Fontes oficiais

- [Documentação técnica da NFS-e Via](https://www.gov.br/nfse/pt-br/nfs-e-via/documentacao-tecnica)
- Anexo IV, leiautes e regras de negócio, versão 1.00.05
- Resolução CGNFS-e nº 9, de 30 de dezembro de 2025

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
