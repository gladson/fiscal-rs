# fiscalbr-crypto

Versão publicada em 28/12/2026: `0.5.3`.

Leitura de certificados digitais A1 (`.pfx`/`.p12`) e assinatura digital do XML de
documentos fiscais brasileiros, em Rust puro. `verify_xml_signature` confere a assinatura de um
XML recebido, mas não a cadeia de confiança do certificado.

Para usar no seu projeto, comece pelo crate
[`fiscalbr`](https://crates.io/crates/fiscalbr), que já inclui este.

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
