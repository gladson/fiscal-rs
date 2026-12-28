# fiscalbr-ibscbs

Cálculo do IBS e da CBS para documentos fiscais eletrônicos. O crate só faz contas: não
acessa a rede, não gera XML e não usa ponto flutuante.

> **Experimental.** A API pode mudar entre versões 0.x. No projeto, só o `fiscalbr-nfse-via`
> usa o crate, para as alíquotas por data.

## O que existe hoje

| Parte | Situação |
|-------|----------|
| Alíquotas por data, de 2026 a 2028 | Implementado; a CBS de 2028 ainda não foi publicada |
| Alíquota efetiva, com redução e redutor de compras governamentais | Implementado |
| Diferimento, valor do tributo e totais | Implementado |
| Tabelas de CST, cClassTrib e cCredPres | Implementado; as exceções por finalidade, regime e compra governamental, não |
| Preenchimento dos grupos da NF-e e da NFC-e | Implementado |
| Conferência da NF-e e da NFC-e | Implementado para `gIBSCBS`, `IBSCBSTot`, `vItem` e `vNFTot` |
| Base de cálculo de cada documento | Não implementado; quem chama informa a base |
| Cálculo de redução de base, devolução, crédito presumido, tributação regular, monofasia e Imposto Seletivo | Não implementado |

## Uso

Dinheiro vai em centavos e percentual com quatro casas: `Rate4(104_000)` é 10,4%.

```rust
use fiscal_core::{FiscalDate, newtypes::{Cents, Rate4}};
use fiscal_ibscbs::{Aliquotas, Item, totalizar};

let data = FiscalDate::new(2027, 3, 1).unwrap();
let item = Item::new(Cents(100_000), Aliquotas::vigentes(data)?);
let calculado = item.calcular()?;
assert_eq!(calculado.v_ibs, Cents(100)); // R$ 1,00
assert_eq!(calculado.cbs.valor, Cents(10_400)); // R$ 104,00

let totais = totalizar(&[calculado, calculado])?;
assert_eq!(totais.v_cbs, Cents(20_800));
# Ok::<(), fiscal_ibscbs::Erro>(())
```

## NF-e e NFC-e

`adaptadores::nfe` converte o resultado para os tipos do `fiscalbr-core`. O XML de quem já
informa os grupos prontos não muda.

```rust
use fiscal_core::{FiscalDate, newtypes::Cents, tax_ibs_cbs::IbsCbsData};
use fiscal_ibscbs::{Aliquotas, Item, adaptadores::nfe, totalizar};

let data = FiscalDate::new(2027, 3, 1).unwrap();
let item = Item::new(Cents(100_000), Aliquotas::vigentes(data)?).calcular()?;
let do_item = IbsCbsData::new("000", "000001").g_ibs_cbs(nfe::grupo(&item));
let da_nota = nfe::total(&totalizar(&[item])?);
# Ok::<(), fiscal_ibscbs::Erro>(())
```

`conferir_nfe` lê a nota pronta e devolve as regras da NT 2025.002 v1.62 que ela não cumpre,
com o item, a rejeição e o valor esperado:

```text
item 1: vCBS é 104.02, mas o esperado é 104.00 (regra UB67-10, rejeição 1069)
```

- Nos valores calculados, R$ 0,01 de diferença é aceito e R$ 0,02, não. Totais, `vIBS` e
  alíquota efetiva devem ser exatos, porque a NT não dá tolerância para eles.
- `conferir_valor_total_nfe` confere `vItem` e `vNFTot`. É uma função separada porque essas
  regras ainda não estão em vigor e o método de cálculo padrão do `fiscalbr-core` não as
  cumpre. `CalculationMethod::RtcByDate` cumpre.
- Uma nota sem divergências ainda pode ser rejeitada. A documentação do módulo `conferencia`
  lista o que ele não confere.

## Alíquotas por data

| Período | IBS da UF | IBS do município | CBS | Cobrança |
|---|---|---|---|---|
| 2026 | 0,1% | 0% | 0,9% | Não |
| 01/01 a 28/02/2027 | 0,05% | 0,05% | 10,4% | Não |
| 01/03 a 31/12/2027 | 0,05% | 0,05% | 10,4% | Sim |
| 2028 | 0,05% | 0,05% | Não publicada | Sim |

- Até 28/02/2027, `aliquota_aceita` também aceita as alíquotas de 2026.
- Quando falta a alíquota de uma data, o cálculo é recusado com um erro.
- Os combustíveis dos arts. 172 a 180 da LC 214/2025 ficam fora da tabela.

## Tabelas oficiais

`classificar` procura o cClassTrib e confere o CST e a vigência. O resultado traz as reduções,
os documentos que aceitam o código e os grupos exigidos ou vedados:

```rust
use fiscal_core::{FiscalDate, newtypes::Rate4};
use fiscal_ibscbs::classificacao::{Documento, Grupo, Regra, classificar};

let data = FiscalDate::new(2027, 3, 1).unwrap();
let classe = classificar("200", "200025", data)?;
assert!(classe.aceita(Documento::Nfse) && !classe.aceita(Documento::Nfce));
assert_eq!(classe.reducao_cbs, Rate4(1_000_000)); // 100%
assert_eq!(classe.regra(Grupo::Reducao), Regra::Exige);
assert_eq!(classe.conferir_grupos(&[Grupo::IbsCbs]), [(Grupo::Reducao, Regra::Exige)]);
# Ok::<(), fiscal_ibscbs::Erro>(())
```

| Tabela | Versão | Publicação | Códigos |
|---|---|---|---|
| [CST e cClassTrib](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=twJ9haV4jgE=) | IT 2025.002 v1.80 | 23/12/2026 | 18 e 182 |
| [cCredPres](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=2fJ9V18v0U8=) | IT 2025.002 v1.70 | 01/10/2026 | 13 |

A de cCredPres não mudou nas versões seguintes do informe. As planilhas originais ficam em
`dados/`, e o SHA-256 de cada uma é conferido na geração.

Para atualizar, troque a planilha, ajuste a entrada em `FONTES` e rode:

```bash
python3 crates/fiscal-ibscbs/dados/gerar.py
```

Uma coluna nova, ausente ou com valor desconhecido interrompe a geração.

## Pontos sem confirmação oficial

- **Metade exata.** A NT 2025.002 manda arredondar a alíquota efetiva na quarta casa, mas
  não diz o que fazer com a metade. Aqui ela sobe, também nos centavos.
- **Início da cobrança.** A data de 01/03/2027 depende de referendo do STF.
- **PIS e COFINS na base.** Continuam até 28/02/2027, mas os anexos da NFS-e nacional e da
  NFS-e Via só os descontam até 31/12/2026. Siga o anexo do documento ao montar a base.
- **Redutor de compras governamentais.** Só o da CBS (39,7%) foi localizado. O do IBS, não.

## Fontes

- [LC 214/2025, texto atualizado](https://www2.camara.leg.br/legin/fed/leicom/2025/leicomplementar-214-16-janeiro-2025-796905-normaatualizada-pl.html)
- [NT 2025.002-RTC v1.62](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=jSbrC2dPO8M=), de 24/12/2026
- [IT 2025.002 v1.80](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=RdNyv0aHySw=), de 23/12/2026
- [IT 2026.002 v2.00](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=nyJ5CJntHW4=) e [IT 2026.005 v1.00](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=uBodmot89E4=), de 24/12/2026
- [Comunicado Conjunto RFB/CGIBS](https://www.gov.br/receitafederal/pt-br/assuntos/noticias/2026/dezembro/comunicado-conjunto-receita-federal-do-brasil-2013-rfb-e-comite-gestor-do-ibs-2013-cgibs), de 24/12/2026
- [Resolução do Senado 61/2026, notícia](https://www12.senado.leg.br/noticias/materias/2026/12/09/senado-fixa-em-10-5-a-aliquota-de-referencia-da-cbs-novo-tributo-para-2027)

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
