# fiscalbr-ini

Lê arquivos INI de NF-e, NFC-e, MDF-e e NFS-e e preenche os tipos públicos dos crates
`fiscalbr`. Serve para integrar sistemas que já exportam documentos nesse formato.

O crate não gera XML por conta própria: os atalhos `*_to_xml` chamam os montadores oficiais
de cada documento. Também não assina nem transmite.

## Uso

O nome usado no código é `fiscal_ini`:

```bash
cargo add fiscalbr-ini
```

```rust,no_run
let ini = std::fs::read_to_string("nota.ini")?;
match fiscal_ini::nfe_ini_to_xml(&ini) {
    Ok(nota) => println!("{} {}", nota.access_key, nota.xml),
    // [Produto003].vProd (linha 84): valor decimal inválido
    Err(erro) => eprintln!("{erro}"),
}
# Ok::<(), std::io::Error>(())
```

O erro também traz os campos `secao`, `chave`, `linha` e `motivo`, para o sistema mostrar a
mensagem ao lado do campo certo.

## Documentos

| Função | Resultado | Feature |
|--------|-----------|---------|
| `parse_nfe_ini`, `nfe_ini_to_xml` | NF-e e NFC-e 4.00 | `nfe` |
| `parse_nfe_evento_ini` | Eventos da NF-e, inclusive os da reforma tributária | `nfe` |
| `parse_mdfe_ini`, `mdfe_ini_to_xml` | MDF-e 3.00, quatro modais | `mdfe` |
| `parse_mdfe_evento_ini` | Os sete eventos, de 110111 a 110118 | `mdfe` |
| `parse_nfse_nacional_ini`, `nfse_nacional_ini_to_xml` | DPS nacional 1.02 | `nfse` |
| `parse_nfse_municipal_ini` | RPS para os provedores municipais | `nfse-mun` |
| `parse_nfse_cancelamento_ini` | Cancelamento municipal ou nacional | `nfse`, `nfse-mun` |

Todas as features vêm ligadas, e cada uma funciona sozinha. As seções aceitas estão na
documentação de cada módulo.

## Regras do arquivo

- Texto em UTF-8, com ou sem BOM, e fim de linha LF ou CRLF. Um arquivo em outra codificação
  precisa ser convertido antes.
- Nomes de seção e de chave não diferenciam maiúsculas de minúsculas.
- Comentário só no começo da linha, com `;` ou `#`. No meio do valor, os dois são texto.
- Seções repetidas levam índice de três dígitos por nível: `[Produto001]`, `[DI001002]`.
- Decimal com vírgula ou ponto, sem separador de milhar. Casa a mais é erro, não arredonda.
- Data `DD/MM/AAAA` ou `AAAA-MM-DD`. Sem fuso no arquivo, vale o da UF do emitente.
- Chave com valor vazio conta como não informada.
- Seção ou chave preenchida que o crate não reconhece é erro.

## Limites

Na NF-e, cada valor do arquivo é comparado com o XML gerado. Se o montador oficial produz
outro valor ou não tem lugar para o campo, a leitura falha e aponta a chave. Hoje isso atinge:

- base do ICMS (`vBC`) diferente do `vProd` do item, como em item com desconto, com frete na
  base ou com base reduzida (CST 20 e 70);
- valor unitário com mais de duas casas;
- `cNF` e `cDV`, porque o montador gera o código numérico;
- ICMS monofásico, partilha para a UF de destino (`ICMSUFDest`) e ST retido;
- detalhe do monofásico de IBS e CBS e `pISEspec`, que o leiaute atual mudou.

Na NFS-e nacional, endereço no exterior é recusado, porque o montador ainda não o gera no
leiaute 1.02.

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
