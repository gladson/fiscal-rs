# fiscalbr-ibscbs

Cálculo, classificação tributária e conferência do IBS, da CBS e do Imposto Seletivo (IS)
para documentos fiscais eletrônicos. O crate só faz contas e consultas em memória: não
acessa a rede, não gera XML e não usa ponto flutuante.

**MSRV:** Rust `1.88`.

> **Experimental.** A API pode mudar entre versões 0.x. No projeto, o
> `fiscalbr-nfse-via`, o `fiscalbr-sefaz::cff` e o pacote npm usam o crate. O cálculo não
> constitui apuração fiscal nem garantia sobre alíquotas futuras.

## O que existe hoje

| Parte | Situação |
|-------|----------|
| Alíquotas por data, de 2026 a 2028 | Implementado; a CBS de 2028 ainda não foi publicada |
| Alíquota efetiva, com redução e redutor de compras governamentais | Implementado |
| Diferimento, crédito presumido, tributação regular, valor do tributo e totais | Implementado |
| Tributação monofásica (`monofasia`) e Imposto Seletivo (`imposto_seletivo`) | Implementado |
| `CatalogoTributario` (tabelas estáticas embarcadas + carga JSON CFF sem rede/sem float) | Implementado |
| Tabelas de CST, `cClassTrib`, `cCredPres`, Anexos NCM/NBS e `cIndOp` | Implementado (com cliente mTLS `CffClient` e cache 24h em `fiscal-sefaz::cff`, experimental) |
| Preenchimento dos grupos e cálculo de base da NF-e e da NFC-e | Implementado |
| Conferência da NF-e e da NFC-e (`conferir_nfe`, `conferir_nfe_xml`) | Implementado para `gIBSCBS`, `IBSCBSTot`, `vItem`, `vNFTot` e os campos novos da reforma |
| Prévia e conferência da NFS-e nacional 1.02 | Implementado; a prévia não calcula o crédito presumido |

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

let totais = totalizar(&[calculado.clone(), calculado])?;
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
let nota = nfe::calcular(data, &[nfe::ItemDaNota::new("200", "200034", Cents(100_000))])?;
assert_eq!(nota.total.g_cbs_v_cbs.as_deref(), Some("41.60")); // redução de 60% da tabela

// Ou um item de cada vez, com os percentuais informados por quem chama.
let item = Item::new(Cents(100_000), Aliquotas::vigentes(data)?).calcular()?;
let do_item = IbsCbsData::new("000", "000001").g_ibs_cbs(nfe::grupo(&item));
let da_nota = nfe::total(&totalizar(&[item])?);
# Ok::<(), fiscal_ibscbs::Erro>(())
```

`nfe::calcular` só cobre alíquota padrão, redução e diferimento. Se o código exige outro
grupo, devolve erro.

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
- `conferir_campos_nfe` confere os outros campos da reforma: tipo da nota de crédito ou de
  débito, `cIndOp`, `ISUFEmit`, `gIdentificacaoAdicional`, `gContranotaPR`, `nDPI`, valor
  líquido, `DFeReferenciado`, `gPagAntecipado`, `ICMSPrevistoPagtoAntecip`, `gPgtoVinc` e
  Simples Nacional. O que a NT só orienta, sem rejeição publicada, sai com `rejeicao` igual a
  `None`.
- `conferir_nfe_xml` aplica as três conferências ao XML de uma nota já emitida (`<NFe>` ou
  `<nfeProc>`).
- Uma nota sem divergências ainda pode ser rejeitada. A documentação do módulo `conferencia`
  lista o que ele não confere.

## NFS-e nacional 1.02

A DPS leva só a classificação; quem calcula é o Sistema Nacional. O módulo `nfse` confere a
DPS antes do envio, calcula o grupo `IBSCBS` esperado e compara com o que a NFS-e trouxe:

```rust
use fiscal_core::{FiscalDate, newtypes::Cents};
use fiscal_ibscbs::Aliquotas;
use fiscal_ibscbs::nfse::{GrupoDps, Operacao, conferir_dps, conferir_nfse, prever};

let data = FiscalDate::new(2027, 3, 1).unwrap();
let mut servico = Operacao::new(data, Cents(100_000), "000", "000001");
servico.v_issqn = Cents(5_000);
servico.g_ibs_cbs = Some(GrupoDps::default());
assert!(conferir_dps(&servico).is_empty());

let previa = prever(&servico, Aliquotas::vigentes(data)?)?.unwrap();
assert_eq!(previa.v_tot_nf, Cents(109_976)); // 1000,00 + 98,80 + 0,96

// O que voltou na NFS-e, preenchido por quem lê o XML.
let mut devolvido = previa.clone();
devolvido.g_cbs.as_mut().unwrap().valor = Cents(9_882);
devolvido.v_tot_nf = Cents(109_978);
let divergencias = conferir_nfse(&servico, Some(&devolvido))?;
assert_eq!(divergencias[0].regra, "E1582"); // R$ 0,02 de diferença
# Ok::<(), fiscal_ibscbs::Erro>(())
```

`ler_nfse` preenche a operação e o grupo devolvido a partir do XML da NFS-e:

```rust,no_run
use fiscal_ibscbs::nfse::{conferir_nfse, ler_nfse};

let xml = std::fs::read("nfse.xml").unwrap();
if let Some(nota) = ler_nfse(&xml)? {
    let divergencias = conferir_nfse(&nota.operacao, nota.ibs_cbs.as_ref())?;
    println!("{} divergências", divergencias.len());
}
# Ok::<(), fiscal_ibscbs::Erro>(())
```

- **Ler o XML não valida a assinatura** nem o esquema, e a conferência só cobre o IBS e a CBS.
  Uma nota sem divergências pode ser falsa, estar cancelada ou ter erro em outro campo.
- As regras são as do Anexo I v1.02, da produção restrita. O módulo não depende do
  `fiscalbr-nfse`.
- A conferência cobre compra governamental (redutor e soma no ente comprador), crédito
  presumido e tributação regular. A prévia não calcula o crédito presumido, porque o
  percentual não está na DPS.
- A base desconta PIS e COFINS só em 2026, e o total soma IBS e CBS a partir de 2027.
- R$ 0,01 de diferença é aceito nos valores que o anexo compara com a calculadora oficial. A
  base (E1530) e o total (E1555) devem ser exatos.
- O CST diz se o `gIBSCBS` deve ir na DPS. O grupo indevido é a rejeição E0961. Para a falta
  dele não há código publicado: ela sai como `nfse::GRUPO_AUSENTE`, um identificador deste
  crate, com `rejeicao` igual a `None`.
- A documentação do módulo lista os pontos sem confirmação oficial, como o arredondamento da
  alíquota efetiva em duas casas e o desconto do diferimento.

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

## Tabelas oficiais e SVRS CFF

`CatalogoTributario::embarcado()` reúne as tabelas oficiais de CST, `cClassTrib`, `cCredPres`,
Anexos NCM/NBS e indicadores de operação (`cIndOp`). Com a feature `serde`,
`CatalogoTributario::de_cff_json(...)` carrega snapshots JSON obtidos da API SVRS Conformidade
Fácil (CFF) sem rede e sem ponto flutuante; o cliente mTLS com cache diário de 24h fica em
`fiscal_sefaz::cff::CffClient` (**experimental**, ainda sem teste com certificado real na SVRS).

`classificar` procura o `cClassTrib` nas tabelas embarcadas e confere o CST e a vigência. O
resultado traz as reduções, os documentos que aceitam o código e os grupos exigidos ou vedados:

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
- [Anexo I da NFS-e nacional v1.02](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/rtc-producao-restrita-piloto), de 10/12/2026
- [NT 009 SE/CGNFS-e v1.02](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/rtc/nt-009-se-cgnfse-v1-02.pdf), de 23/10/2026
- [IT 2025.002 v1.80](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=RdNyv0aHySw=), de 23/12/2026
- [IT 2026.002 v2.00](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=nyJ5CJntHW4=) e [IT 2026.005 v1.00](https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo=uBodmot89E4=), de 24/12/2026
- [Comunicado Conjunto RFB/CGIBS](https://www.gov.br/receitafederal/pt-br/assuntos/noticias/2026/dezembro/comunicado-conjunto-receita-federal-do-brasil-2013-rfb-e-comite-gestor-do-ibs-2013-cgibs), de 24/12/2026
- [Resolução do Senado 61/2026, notícia](https://www12.senado.leg.br/noticias/materias/2026/12/09/senado-fixa-em-10-5-a-aliquota-de-referencia-da-cbs-novo-tributo-para-2027)

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
