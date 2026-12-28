# fiscalbr-nfse-via

Versão publicada em 28/12/2026: `0.1.1`.

NFS-e Via: a nota fiscal de serviço das concessionárias de rodovia (pedágio, serviço
220101), leiaute nacional **1.01**.

> **Experimental.** O crate não foi validado no Ambiente Nacional da NFS-e Via, nem em
> produção nem em produção restrita. As rotas e os nomes de campos da API REST ainda
> precisam ser confirmados no Swagger. Não use em produção; a API pode mudar entre versões
> 0.x.
>
> O crate cobre só a NFS-e Via, leiaute 1.01. Ele não trata da NFS-e Nacional.

## O que existe hoje

| Parte | Situação |
|-------|----------|
| CNPJ, numérico e alfanumérico | Implementado |
| Chave de acesso de 50 posições e seu dígito verificador | Implementado |
| Identificadores da nota (`VIA…`) e dos eventos (`EVT…`) | Implementado |
| XML da nota, conferido com o XSD oficial 1.01 | Implementado, sem assinatura |
| XML dos eventos de cancelamento e de substituição, conferido com o XSD oficial | Implementado, sem assinatura |
| XML da manifestação do adquirente | Implementado, mas recusado pelo XSD oficial (veja abaixo) |
| Cálculo de ISSQN, IBS e CBS | Implementado; arredondamento pendente de confirmação oficial |
| Alíquotas padrão do IBS e da CBS por data e sua conferência, opcional | Implementado para 2026 e 2027; a CBS de 2028 ainda não foi publicada |
| Regras do Anexo IV que não dependem do Ambiente Nacional | Implementado, com o código oficial |
| Envio de nota, cancelamento e substituição (feature `client`) | Implementado; rotas e campos pendentes de confirmação no Swagger |
| Consulta por protocolo, chave e evento (feature `client`) | Implementado; rotas, campos e texto de sucesso pendentes de confirmação no Swagger |
| Consultas por NSU, download de documentos e alíquota do trecho | Não implementado |

## Uso

```bash
cargo add fiscalbr-nfse-via                    # gerar e conferir documentos
cargo add fiscalbr-nfse-via --features client  # também enviar e consultar
```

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

Para emitir, calcule os valores com `calculo::EntradaCalculo`, preencha uma `NfseVia`,
confira com `regras::conferir_nota`, gere a chave com `NfseVia::componentes_chave` e
passe as duas para `build_nfse_via_xml`. Para os eventos, preencha um `EventoVia` e use
`build_evento_via_xml`. Os XMLs saem sem assinatura;
assine com as funções `sign_nfse_via_*` do `fiscalbr-crypto`.

### Alíquotas do IBS e da CBS

`calculo::AliquotasIbsCbs` aceita as alíquotas do cadastro do trecho. Para usar as padrão da
data de competência, chame `AliquotasIbsCbs::vigentes`. As datas e as fontes ficam no
[`fiscalbr-ibscbs`](https://crates.io/crates/fiscalbr-ibscbs).

`regras::conferir_aliquotas` confere se a nota usa as alíquotas padrão da data. As de 2026
são aceitas até 28/02/2027 e recusadas a partir de 01/03/2027. A conferência é opcional e
fica fora de `conferir_nota`, porque também acusa uma alíquota com redução.

### Envio e consulta

A feature `client` traz o cliente REST com autenticação mútua (`cliente::ClienteVia`). Ele
nunca foi usado contra o Ambiente Nacional. O Swagger exige certificado de cliente e ainda
não foi lido, então parte das rotas e dos nomes de campos vem de guias já substituídos ou
é suposição. Tudo isso fica em `cliente::Contrato`, que diz a origem de cada item e pode
ser trocado sem mudar o crate.

- Ter protocolo significa que o documento foi recebido, não que foi autorizado. Só
  `ResultadoConsulta::Validado` confirma a nota ou o evento.
- O crate não repete envios. No erro `ViaError::EnvioIncerto`, o documento pode ter
  chegado: consulte antes de reenviar.
- Se o certificado do servidor não for reconhecido pelo sistema, informe a CA em
  `Configuracao::ca_adicional_pem`. A conferência não pode ser desligada.

### Arredondamento

O Anexo IV não diz como arredondar nem se há tolerância na conferência dos valores. O
crate arredonda meio centavo para cima, como no exemplo do Anexo V (R$ 30,00 a 1,75% dão
R$ 0,53), e compara sem tolerância. Confirme com a Receita Federal antes de emitir.

### Manifestação do adquirente

O pacote XSD oficial recusa qualquer manifestação: os padrões de `CNPJCPF` e
`xRazaoSocial` foram escritos com `^` e `$`, que em XSD são caracteres comuns e teriam de
fazer parte do valor. Enquanto o pacote não for corrigido, não há como saber se o Ambiente
Nacional aceita esses eventos.

## Fontes oficiais

- [Documentação técnica da NFS-e Via](https://www.gov.br/nfse/pt-br/nfs-e-via/documentacao-tecnica)
- [Pacote XSD 1.01 atualizado](https://github.com/gladson/fiscal-rs/blob/master/crates/fiscal-xsd/schemas/README.md#nfs-e-via)
- Anexo IV, leiautes e regras de negócio, versão 1.00.05
- Anexo II, guia das APIs, versões 1.0 e 1.1 (substituídas) e 1.02 (vigente, sem rotas)
- Anexos V e VI, versão 1.02
- Resolução CGNFS-e nº 9, de 30 de dezembro de 2025

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
