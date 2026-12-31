# fiscalbr-nfse

Tipos, geração de XML, parser `<NFSe>`/`<evento>` e cliente HTTP opcional para a
**NFS-e Nacional** (DPS 1.01 e 1.02), usada pelos municípios que aderiram ao Ambiente
Nacional. Para NF-e e NFC-e, o ponto de entrada é o crate
[`fiscalbr`](https://crates.io/crates/fiscalbr).

**MSRV:** Rust `1.88`.

Para municípios com sistema próprio, use
[`fiscalbr-nfse-mun`](https://crates.io/crates/fiscalbr-nfse-mun).

## Uso

O nome usado no código é `fiscal_nfse`. A assinatura vem do crate
[`fiscalbr-crypto`](https://crates.io/crates/fiscalbr-crypto). Com um `DpsBuildData`
preenchido:

```rust,ignore
use fiscal_crypto::certificate::sign_dps_xml;
use fiscal_nfse::build_dps_xml;

let xml = build_dps_xml(&data)?;
let assinado = sign_dps_xml(&xml, &private_key, &certificate)?;
```

O envio à Sefin Nacional é feito pelo módulo opcional `national_client`, experimental.
Veja [Cliente da Sefin Nacional e do ADN](#cliente-da-sefin-nacional-e-do-adn-experimental).

### Leiaute 1.02 / NT009

O módulo `fiscal_nfse::nfse_102` gera explicitamente `versao="1.02"` e retorna
`Result<String, BuildError>`; assim, enumerações, datas de calendário, decimais
lexicais, escolhas de
endereço e grupos IBS/CBS incompletos são rejeitados antes de gerar XML. A ordem do
`infDPS` segue o XSD oficial: `toma`, `indDest`, `dest`, `interm`, `serv`,
`valores`, `IBSCBS`. `IBSCBS` representa somente os campos declarados pelo
emitente; não há cálculo ou apuração fiscal. A validação offline está disponível
em `fiscalbr-xsd` com a feature `nfse_102`.

Schemas incorporados: pacote oficial `NFSe-ESQUEMAS_XSD-v1.02`, publicado em
08/12/2026, URL
<https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/documentacao-atual/esquemas-xsd-v1.02-20261208.zip/@@download/file>.
O SHA-256 do ZIP é `1674752917cda3f7d7ba318c4550e2dd9a1c5af93009680f24f42616db4529e3`.
Hashes individuais (SHA-256; caminho relativo a `crates/fiscal-xsd/schemas/nfse_102/`):

| arquivo | SHA-256 |
|---|---|
| `CNC_v1.00.xsd` | `eec2bfbf7b00e1b098f72d097a2d7a1bb103340ccd760bdfea1d539a5f7b6826` |
| `DPS_v1.02.xsd` | `9a63a03fc220eb1859075354fd32e7acd96c0903ee905c5dd0ca928074c25a07` |
| `NFSe_v1.02.xsd` | `c0ff9343af22ba9672882eddffa1f0c8a5718da6aa00e644dfbb436088898d90` |
| `evento_v1.02.xsd` | `72152f2610bc515d3b7a7ea51def03b2786c09c3c8d57487e7c62493e5de9e38` |
| `pedRegEvento_v1.02.xsd` | `4577cd8b7ecfa97cf7feb48b34be9c03c67732895768528cc7d7833f37357a03` |
| `tiposCnc_v1.02.xsd` | `9c71b0764f40c4e0265ce4175e31b8f1654880fbd2f5739fc7c2b44981b709f8` |
| `tiposComplexos_v1.02.xsd` | `e54883863f2add2dd7e14586cfc56519e2a79422e0d8bca113e962b921effe77` |
| `tiposEventos_v1.02.xsd` | `4e9ddebf9b88fc1841bda6658d8fce74a86041609372eb73b2add73bfc20faf0` |
| `tiposSimples_v1.02.xsd` | `62b3de90b9678a587b00da737866399157c11368e3a673686d6ea65f275b9a6a` |
| `xmldsig-core-schema.xsd` | `8c9792a056aedcadfc95bf16f2d7448a35da40df71533e20aea37d0329980c48` |

O bundle materializa todos os imports offline e não consulta a rede.

Os testes sintéticos cobrem falha anterior e correção dos grupos `gTribRegular`/
`gDif` dentro de um único `gIBSCBS`, endereço sem `endNac`/`endExt`, requireds,
enumerações e padrões de códigos IBS/CBS, datas de calendário, gramática decimal
(`100` e `100.00` são aceitos quando o XSD permite) e escape XML. A validação completa contra
o XSD oficial continua sendo necessária; a API não calcula tributos, não apura
valores e não cobre endpoints ou regras de negócio além das estruturas explícitas.

Inventário dos tipos simples usados diretamente pelo builder 1.02:

| Campo | Tipo XSD | Restrições relevantes e fronteiras testadas |
|---|---|---|
| `tpAmb`, `tpEmit`, `finNFSe`, `indDest`, `indFinal` | `TSTipoAmbiente`, `TSEmitenteDPS`, `TSRTCFinNFSe`, `TSRTCIndDest`, `TSRTCIndFinal` | enums oficiais; `finNFSe=0`, `indDest=0/1`, `indFinal=0/1` |
| `dhEmi`, `dCompet` | `TSDateTimeUTC`, `TSData` | calendário real via `FiscalDate`; ano 20xx, offset horário e segundos conforme XSD |
| `serie`, `nDPS`, `cLocEmi` | `TSSerieDPS`, `TSNumDPS`, `TSCodMunIBGE` | série 1–4 dígitos ou 5 iniciando 0–8; nDPS 1–15 dígitos e primeiro 1–9; município 7 dígitos |
| `Id`, documento do prestador | `TSIdDPS`, `TSCNPJ`/`TSCPF` | Id `DPS...` com CNPJ lexical `[0-9A-Z]{14}`; não aplica algoritmo cadastral |
| `vServ`, `pAliq`, `pDifUF/Mun/CBS` | `TSDec15V2`, `TSDec3V2` | zero (`0`/`0.00`), inteiros (`100`) e duas casas sem arredondamento |
| `cst`, `CSTReg`, `cClassTrib`, `cClassTribReg`, `cCredPres`, `cIndOp` | `TSRTCCodSitTrib`, `TSRTCCodClassTrib`, `TSRTCCodCredPres`, `TSRTCCodIndOp` | respectivamente 3, 6, 2 e 6 dígitos; zeros à esquerda preservados |
| `endNac`/`endExt`, `locPrest` | choices `TCEndereco`/`TCLocPrest` | exatamente uma escolha; nacional exige `cMun`/`CEP`, exterior exige país/cidade |

Os testes exercitam os limites positivos e negativos dessa matriz também através
do validador XSD, não apenas por regex local.

Para `TSDateTimeUTC`, o sufixo oficial é exatamente `-00:00` até `-11:00` ou
`+00:00` até `+12:00`, sempre com minutos `00`; `Z`, `-12:00`, `+13:00`,
minutos diferentes de zero e segundos `60` não pertencem ao padrão.
Como `FiscalDateTime` não retém o sinal lexical do offset zero, entradas `-00:00`
e `+00:00` são emitidas canonicamente como `+00:00`, sem alegar preservar esse sinal.

### Eventos e substituição

`fiscal_nfse::evento_102` gera o pedido de registro dos eventos que o contribuinte
assina. O resultado é validado nos testes contra o XSD oficial 1.02.

| Evento | Código |
|---|---|
| Cancelamento | 101101 |
| Solicitação de análise fiscal para cancelamento | 101103 |
| Confirmação do prestador, do tomador e do intermediário | 202201, 203202, 204203 |
| Rejeição do prestador, do tomador e do intermediário | 202205, 203206, 204207 |

A substituição não é um evento que você envia. Gere a nova DPS com
`nfse_102::build_dps_substituta_xml` e emita: o próprio sistema cancela a nota anterior
(evento 105102).

Assine a DPS com `sign_dps_xml` e o evento com `sign_nfse_evento_xml`, do
`fiscalbr-crypto`. As duas usam RSA-SHA1. As versões `_with_algorithm` aceitam
RSA-SHA256. Os manuais lidos não dizem qual algoritmo é exigido.

### Parser de `<NFSe>` e `<evento>`

O módulo `fiscal_nfse::parser` extrai os campos estruturados de retornos XML da NFS-e Nacional
(leiautes 1.01 e 1.02) sem ponto flutuante:

- `parse_nfse_xml(xml)` → `NfseParseada` (chave, número, `cStat`, `dhProc`, emitente, valores
  calculados de ISSQN e IBS/CBS e resumo da DPS embutida);
- `parse_evento_xml(xml)` → `EventoParseado` (chave, tipo, sequência, data/hora e pedido).

O parser não valida a assinatura nem o schema XSD do XML recebido.

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## Cliente da Sefin Nacional e do ADN (experimental)

> **Nunca foi usado contra os servidores oficiais.** As rotas vêm dos manuais públicos,
> mas quase todos os nomes de campos do JSON vêm de cópias não oficiais do Swagger. O
> Swagger oficial exige certificado e não foi lido. A API pode mudar sem aviso.

Habilite a feature `national-client`:

```toml
fiscalbr-nfse = { version = "0.1", features = ["national-client"] }
```

```rust,ignore
use fiscal_nfse::national_client::{Ambiente, Cliente, Configuracao, Erro, Servico};

let config = Configuracao::nova(Ambiente::Homologacao, Servico::Sefin);
let sefin = Cliente::novo(&certificado, config)?;
match sefin.emitir_dps(&dps_assinada).await {
    Ok(nota) => println!("{}", nota.chave),
    // A DPS pode ter chegado. Consulte antes de reenviar.
    Err(Erro::EnvioIncerto { identificador, .. }) => {
        let existente = sefin.consultar_dps(&identificador).await?;
    }
    Err(erro) => return Err(erro.into()),
}
```

| Serviço | Método | Rota |
|---|---|---|
| Sefin | `emitir_dps` | `POST /nfse` |
| Sefin | `consultar_nfse` | `GET /nfse/{chave}` |
| Sefin | `consultar_dps` | `GET /dps/{id}` (só responde aos envolvidos na nota) |
| Sefin | `dps_gerou_nfse` | `HEAD /dps/{id}` (qualquer certificado válido) |
| Sefin | `registrar_evento` | `POST /nfse/{chave}/eventos` |
| Sefin | `consultar_evento` | `GET /nfse/{chave}/eventos/{tipo}/{sequencia}` |
| Sefin | `obter_danfse` | `GET /danfse/{chave}` (PDF oficial validado com cabeçalho `%PDF-`) |
| Sefin | `consultar_parametros` | 6 rotas em `/parametros_municipais/{cMun}/...` (convênio, alíquota, histórico, regimes especiais, retenções e benefícios) |
| ADN | `distribuir_dfe` | `GET /DFe/{nsu}` |
| ADN | `primeiro_nsu` | `GET /DFe/PrimeiroNSU/{data}` |
| ADN | `eventos_da_nfse` | `GET /NFSe/{chave}/Eventos` |

Comportamento:

- O certificado do servidor é sempre conferido, só `https` é aceito e redirecionamentos
  não são seguidos.
- Nenhum envio é repetido sozinho. Tempo esgotado, conexão derrubada, HTTP 5xx e resposta
  de sucesso sem a nota viram `Erro::EnvioIncerto`, com o identificador para consultar.
- Uma recusa vira `Erro::Rejeicao`, com todos os códigos e a resposta completa.
- Uma consulta só devolve `None` quando o HTTP 404 traz um motivo no corpo.
- `limite_resposta` vale para a resposta e para cada XML descompactado.
- O cliente não confere a assinatura nem o esquema do que recebe.

### O que está confirmado e o que falta

| Informação | Origem |
|---|---|
| Endereços, rotas, `cnpjConsulta`, `cpfConsulta`, `Erros`, `Alertas`, `Codigo`, `Descricao`, `TipoConsulta` | Oficial |
| XML assinado, compactado e em Base64 dentro de JSON | Oficial |
| `dpsXmlGZipB64`, `nfseXmlGZipB64`, `pedidoRegistroEventoXmlGZipB64`, `eventoXmlGZipB64`, `idDps`, `LoteDFe`, `NSU`, `ArquivoXml`, `StatusProcessamento`, `PrimeiroNSU`, `lote` | **Não oficial**, a confirmar no Swagger |

Todos esses nomes ficam em `Contrato`, dentro de `Configuracao`. Se o Swagger mostrar
outro formato, troque os valores sem esperar uma nova versão.

Também falta confirmar:

- **Produção restrita:** o portal publica `/API/SefinNacional`, mas uma cópia não oficial
  usa `/SefinNacional`. O portal não diz qual leiaute esse endereço aceita.
- **NSU:** o manual descreve a consulta do documento daquele NSU; a cópia não oficial
  descreve os documentos seguintes a ele. Confira o primeiro NSU de cada lote.
- **Confirmação e rejeição:** o manual do Emissor traz a rota da Sefin, mas o Anexo II
  indica o ADN como destino, sem rota pública para o contribuinte.
- **TLS:** se o servidor pedir o certificado por renegociação do TLS 1.2, a conexão
  falha, porque o Rustls não oferece esse recurso.

A listagem de eventos pela Sefin não foi implementada, porque o formato da resposta não é
conhecido. Use `eventos_da_nfse`, no ADN. A emissão por decisão judicial e as APIs dos
municípios também ficam de fora.

### Fontes oficiais

Lidas em dezembro de 2026, no [Portal da NFS-e](https://www.gov.br/nfse/pt-br/biblioteca/documentacao-tecnica/documentacao-atual):

- Manual dos Contribuintes, Emissor Público Nacional API, v1.0 (17/03/2025)
- Manual dos Contribuintes, APIs do ADN, v1.2 (09/12/2026)
- Anexo I (DPS e NFS-e) v1.02 (10/12/2026) e Anexo II (eventos) v1.02 (08/12/2026)
- Página "APIs - Produção e Produção Restrita", modificada em 18/12/2026

Os testes usam um servidor HTTPS local e certificados fictícios. Nenhum documento é
transmitido.

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
