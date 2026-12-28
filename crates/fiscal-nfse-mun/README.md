# fiscalbr-nfse-mun

Versão publicada em 28/12/2026: `0.1.4`.

NFS-e de municípios com sistema próprio, com uma interface única para todos os
provedores e roteamento pelo código IBGE. Para NF-e e NFC-e, o ponto de entrada é o
crate [`fiscalbr`](https://crates.io/crates/fiscalbr).

## Provedores

| Provedor | Município | Padrão | Status |
|----------|-----------|--------|--------|
| SAOPAULO | São Paulo (3550308) | Próprio | Implementado |
| DSF | Sorocaba (3552205) | ABRASF 2.03 | Implementado |
| SigISS | Caraguatatuba (3513801) | ABRASF 2.04 | Implementado |
| Simpliss | Santana de Parnaíba (3547304) | DPS nacional em endpoint municipal | Ainda não implementado |

Para municípios que aderiram ao Ambiente Nacional, use
[`fiscalbr-nfse`](https://crates.io/crates/fiscalbr-nfse).
`registry::is_municipal(ibge)` informa se há provedor próprio para o município.

## Uso

O nome usado no código é `fiscal_nfse_mun`. O envio exige a feature `client`:

```bash
cargo add fiscalbr-nfse-mun --features client
```

```rust,ignore
use fiscal_nfse_mun::registry;

if let Some(provedor) = registry::resolve("3550308") {
    let saida = provedor.emitir(&input, &ctx).await?;
}
```

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
