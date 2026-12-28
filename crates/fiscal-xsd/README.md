# fiscalbr-xsd

Versão publicada em 28/12/2026: `0.1.2`.

Validação do XML de documentos fiscais brasileiros contra os schemas XSD oficiais.
Cada documento é habilitado por uma feature (`nfe`, `cte`, `bpe`, `mdfe`, `nfse`,
`nfse_102`, `nfse-via`, `abrasf` ou `saopaulo`), para embutir só os schemas que você usa.

Este crate é opcional e depende da biblioteca C libxml2. Para montar, assinar e
transmitir documentos, comece pelo crate
[`fiscalbr`](https://crates.io/crates/fiscalbr).

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
