# fiscalbr-xsd

Validação do XML de documentos fiscais brasileiros contra os schemas XSD oficiais.
Cada documento é habilitado por uma feature (`nfe`, `cte`, `bpe`, `mdfe`, `nfse`,
`abrasf` ou `saopaulo`), para embutir só os schemas que você usa.

Este crate é opcional e depende da biblioteca C libxml2. Para montar, assinar e
transmitir documentos, comece pelo crate
[`fiscalbr`](https://crates.io/crates/fiscalbr).

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT License — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).

Copyright (c) 2026 Gladson Brito
