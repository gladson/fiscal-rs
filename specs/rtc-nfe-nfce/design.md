# Design — Adequação RTC para NF-e/NFC-e

## 1. Base de integração e RustCrypto

A referência será o origin/master verificado no commit 09499ce3bc7203644e37e5c73825d932d8295d89, que já contém a migração para RustCrypto. O checkout local b7474dd é anterior à migração.

Antes da incorporação, reconciliar essas versões em uma branch isolada, revisando os 36 arquivos alterados e preservando alterações locais. Essa atualização também envolve certificados, TLS, versões e CI/NAPI.

A integração deve:

- Preservar RustCrypto para certificados e assinaturas.
- Preservar Rustls com o provider ring no transporte.
- Impedir a reintrodução de OpenSSL ou native-tls.
- Manter libxml no papel existente de validação XSD.
- Limitar as alterações de XML/C14N à correção funcional e interoperabilidade, preservando os algoritmos e políticas existentes.

## 2. Recomendação final: API compatível

**Adotar evolução aditiva, mantendo os contratos públicos atuais.**

Preservar em GCredPresIbsZfmData os campos, compet_apur: Option<String>, construtor, setter e representação Serde/TypeScript. Acrescentar:

```rust
pub fn validate(&self) -> Result<(), FiscalError>;

pub fn try_build_ibs_cbs_xml(
    data: &IbsCbsData,
) -> Result<String, FiscalError>;
```

O gerador validado verifica os dados antes da serialização:

- competApur ausente no grupo ZFM produz MissingRequiredField.
- Valores inválidos ou combinações incompatíveis produzem InvalidTaxData.
- A competência segue as restrições do XSD versionado.
- Nenhum erro será substituído por panic, omissão silenciosa ou período inventado.

build_det e build_from_data usarão o caminho validado e propagarão seus erros. O NAPI manterá a assinatura existente e converterá o erro pelo mecanismo atual.

A função build_ibs_cbs_xml(...) -> String será mantida e descontinuada, com orientação de migração. **Chamadas diretas a essa função legada continuarão sem garantia de validação.** A documentação deve declarar essa limitação explicitamente.

## 3. Correções selecionadas e limites

Adaptar os trechos necessários dos commits b94e70e e 9138d345, preservando licenças e atribuições exigidas:

- Corrigir escape de texto e atributos conforme o contexto XML.
- Corrigir o reconhecimento do término de tags com > dentro de atributos entre aspas.
- Posicionar gTribRegular e gTribCompraGov dentro de gIBSCBS, na ordem definida pelo XSD.
- Respeitar a sequência e as escolhas dos grupos de estorno e crédito presumido.
- Rejeitar estados incompatíveis no gerador validado.
- Corrigir a emissão de IS quando o bloco de valores estiver ausente.
- Reutilizar fiscal-xsd e os schemas PL_010 existentes nos testes, sem duplicá-los.

A mudança de vItem do commit ed1402409 fica adiada, sem ativação automática em 2027 ou alteração de comportamento nesta entrega.

MEI, NFS-e Nacional, CT-e e motor de cálculo permanecem candidatos para ampliação posterior do escopo.

## 4. Critérios de aceite

1. A integração preserva a stack RustCrypto/Rustls e não introduz OpenSSL ou native-tls no grafo de dependências.
2. Consumidores existentes continuam compilando com os construtores, campos e contratos Serde/TS preservados.
3. O fluxo principal e o NAPI rejeitam entradas inválidas antes de produzir XML.
4. Testes cobrem competência ausente, vazia, inválida e válida, além de combinações incompatíveis de grupos.
5. Fixtures representativas de NF-e/NFC-e e dos grupos alterados passam pelo XSD PL_010; casos negativos comprovam a rejeição.
6. Testes de regressão cobrem escape, atributos com aspas e >, extração de identificadores e interoperabilidade das assinaturas existentes.
7. Passam formatação, Clippy com warnings tratados como erro, testes do workspace, doc-tests, documentação e cargo-deny, conforme as regras do projeto.
8. A documentação descreve o novo caminho validado, os erros, exemplos de migração e a limitação da API legada.
9. O diff final contém somente as alterações selecionadas e suas dependências necessárias, sem importar integralmente README, versões ou configuração do fork.
10. Os conflitos são verificados durante a integração isolada. A reversão usa commits próprios, sem reescrever o histórico compartilhado.

Os testes anteriores passaram apenas no checkout antigo. Esses resultados não substituem a validação da base RustCrypto reconciliada e das alterações futuras.
