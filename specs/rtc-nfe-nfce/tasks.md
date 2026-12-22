# Tasks — Integração RTC com API compatível e RustCrypto

## Decisões mantidas

- NF-e/NFC-e como primeira entrega.
- Base RustCrypto no commit 09499ce3bc7203644e37e5c73825d932d8295d89.
- Incorporação seletiva das correções de b94e70e e 9138d345.
- API aditiva com validação, preservando construtores, campos e contratos existentes.
- Função legada que retorna String mantida e descontinuada, com sua limitação documentada.
- vItem permanece inalterado nesta entrega.

## Sequência de execução

Executar uma tarefa por vez. Cada tarefa depende da conclusão e validação da anterior.

- [ ] **T1. Preparar a base RustCrypto — senior-3.2.** Criar ambiente isolado, preservar o estado local e revisar a atualização até o SHA definido. Registrar alterações adicionais e executar os checks de referência. Confirmar RustCrypto/Rustls e ausência de OpenSSL/native-tls nas dependências resolvidas.
- [x] **T2. Adaptar as correções de escape XML — senior-3.2.** Incorporar somente os trechos necessários de b94e70e, preservando interfaces. Testar texto, atributos, aspas e > dentro de atributos, incluindo interoperabilidade das assinaturas existentes.
- [x] **T3. Adicionar validação dos dados RTC — senior-3.2.** Implementar validate, preservando a estrutura pública. Rejeitar competência ZFM ausente ou inválida e combinações incompatíveis, com erros tipados, sem omissão de dados ou valores inventados.
- [x] **T4. Corrigir a geração e propagar erros — senior-3.2.** Implementar try_build_ibs_cbs_xml, adaptar as correções de ordem e posicionamento dos grupos e usar o caminho validado em build_det/build_from_data. Dados inválidos devem retornar erro antes da emissão.
- [x] **T5. Comprovar conformidade estrutural — senior-3.2.** Reutilizar fiscal-xsd e os schemas PL_010. Cobrir grupos alterados, ZFM, estorno e IS, com fixtures válidas e inválidas. Resultados de sucesso devem passar pelo XSD; entradas inválidas devem ser rejeitadas.
- [x] **T6. Verificar contratos e bindings — senior-3.1.** Confirmar compatibilidade de construtores, campos, Serde, exports e TypeScript. Verificar a propagação dos erros pelo NAPI e registrar as mudanças de comportamento para entradas inválidas.
- [x] **T7. Atualizar a documentação — senior-3.1.** Documentar a API validada, exemplos de uso e erros, migração da função legada, cobertura RTC e limitações. Alinhar documentação de certificados e transporte à stack nativa existente.
- [x] **T8. Validar a entrega integrada — senior-3.2; validação pelo Techlead3.** Executar os checks exigidos, apresentar evidências e revisar o diff completo. Registrar conflitos resolvidos, dependências incorporadas e instruções de reversão.

## Aceite final

A entrega será considerada pronta quando:

- Passarem formatação, Clippy, testes do workspace, doc-tests, documentação e cargo-deny, conforme as regras existentes.
- Passarem os testes XSD e as verificações de compatibilidade dos bindings.
- A stack RustCrypto/Rustls estiver preservada.
- O fluxo principal rejeitar estados inválidos e a limitação da função legada estiver explícita.
- O diff contiver somente alterações necessárias e suas dependências.
- A reversão estiver definida por commits próprios, sem reescrita do histórico compartilhado.

## Ampliações para avaliação posterior

Após essa entrega, apresentar propostas separadas para:

1. MEI/CRT 4 e tratamentos associados ao Simples.
2. NFS-e Nacional e campos RTC/Simples da DPS.
3. CT-e RTC e outros documentos fiscais.
4. Alteração de vItem, condicionada à confirmação oficial da regra e vigência.
5. Motor de cálculo IBS/CBS, com tabelas versionadas, seleção por vigência e memória de cálculo.

## Apêndice operacional T6

- Contrato comparado com `09499ce3bc7203644e37e5c73825d932d8295d89`: `GCredPresIbsZfmData.compet_apur` permanece `Option<String>`, `new(tp_cred_pres_ibs_zfm, v_cred_pres_ibs_zfm)` permanece com dois argumentos, `compet_apur(...)` permanece setter encadeável, e `#[serde(rename_all = "camelCase")]`/`ts-rs` permanecem aditivos. Reexports `fiscal_core::tax_ibs_cbs` e os consumidores `InvoiceItemData.ibs_cbs` não foram removidos; `build_ibs_cbs_xml -> String` permanece legado, enquanto `try_build_ibs_cbs_xml -> Result` é o caminho verificado.
- Regressão `zfm_contract_roundtrips_camel_case_optional_competence` comprova desserialização/serialização e re-desserialização nos dois casos (sem e com `competApur`), além dos nomes camelCase existentes. `build_det`/`build_from_data` propagam `FiscalError`; `fiscal-napi::buildInvoice` e `buildAndSignInvoice` preservam a assinatura TypeScript e convertem o erro para `napi::Error` antes de produzir XML.
- Binding real gerado em `crates/fiscal-napi` com `npm exec --yes --package=@napi-rs/cli -- napi build --platform --release`: `index.d.ts` exporta `buildInvoice`/`buildAndSignInvoice` e 94 símbolos; `node -e "require('./index.js')"` carregou o `.node` darwin-arm64 e encontrou as funções. `npx --yes --package=typescript -- tsc --noEmit --skipLibCheck index.d.ts` passou. O pacote expõe `config: any` por contrato histórico e não incorpora tipos de domínio, portanto `GCredPresIbsZfmData` não aparece em `index.d.ts`; a exportação TS-RS independente foi executada com `GCredPresIbsZfmData::export_all` e gerou `GCredPresIbsZfmData.ts` com `competApur: string | null`, `tpCredPresIbsZfm` e `vCredPresIbsZfm`, compatível com o campo Rust `Option<String>` e o baseline (nullable, não propriedade opcional).
- IS incompleto foi verificado com entrada real nas três camadas: `build_det` retorna `Err(MissingRequiredField { field: "IS.vBCIS" })` antes de devolver XML; `build_from_data` retorna o mesmo erro antes de produzir o documento; o `.node` real, chamado por `binding.buildInvoice` com fixture JSON PL_010 (1 item, `isData` com `cstIs`, `cClassTribIs`, `vIs` e `vBcIs/pIs` ausentes), lança `Error: Required tax field "IS.vBCIS" is missing`. A correção aditiva valida `IsData` no caminho PL_010 antes de `build_is_xml`; a função legada `build_is_xml -> String` permanece sem mudança.
- Checks T6: `cargo fmt --all --check`, `cargo test -p fiscal-core xml_builder::det::tests` (124 testes, incluindo os negativos de `build_det`/`build_from_data`), `cargo test -p fiscal-core --all-features` (728 testes, incluindo o roundtrip), `cargo test -p fiscal-napi --all-features`, binding real e `cargo clippy -p fiscal-core --all-targets --all-features -- -D warnings` passaram. O `cargo clippy -p fiscal-napi ... -D warnings` permanece impedido por 123 warnings preexistentes no binding e pelo erro `match_str_case_mismatch` em `statusServico`; os warnings incluem `dead_code` em exports NAPI, `needless_borrow`, `too_many_arguments` e `let_unit_value`; nenhuma supressão foi adicionada. `cargo deny` continua pendente exclusivamente por `RUSTSEC-2026-0543` (`chrono`), sem supressão.

### Complemento T6/T7 — prova TS e classificação Clippy

- TS-RS foi gerado com o mesmo teste `GCredPresIbsZfmData::export_all` e `TS_RS_EXPORT_DIR` nos três pontos: `09499ce3bc7203644e37e5c73825d932d8295d89`, `4d1c761` e HEAD `62c07aa680032e9ce393923513024cdd7ce38fde`. Todos resolveram `ts-rs 12.0.1` e produziram exatamente `competApur: string | null`, `tpCredPresIbsZfm: string`, `vCredPresIbsZfm: string`; portanto a propriedade TypeScript obrigatória nullable é histórica e foi preservada. Roundtrips Rust/Serde aceitam campo omitido e `null` como `None`, ou string presente como `Some`, enquanto a validação ZFM rejeita `None`.
- Clippy NAPI foi executado com o mesmo comando e alvo; a comparação histórica detalhada de cwd/SHA e a diferença introduzida por `escape_xml_attr` estão registradas no complemento posterior abaixo. O erro preexistente `clippy::match_str_case_mismatch` em `parse_sefaz_environment` (`"statusServico"` após `to_lowercase`) e os demais avisos permanecem no gate adicional NAPI, separado do gate do projeto.
- T7 foi documentada no repo isolado `fiscal-rs-docs`, branch `docs/rtc-t7-docs`, commits `6ebfabad6ee179f19b18f520fdde3aeeae969cc3` e `a1ad29f498347a852065cc9c783d569e71414088`, sem tocar o checkout original em `/Users/gladson/Documents/projetos/immensa/projetos/immensa/fiscal_rs_base/fiscal_rs_docs`. A nova página `rtc-validation.mdx` cobre API Rust/NAPI/TS executada, erros e campos, migração da String legada, escape de texto/atributo, ZFM/IS, limites XSD, RustCrypto, Rustls/ring, ausência de OpenSSL/native-tls, libxml restrito a XSD, advisory chrono pendente e major apenas planejada; `bun install --frozen-lockfile`, `bun run types:check` e `bun run build` passaram, com aviso não bloqueante de `metadataBase`.

### Complemento posterior — cwd explícito, warning novo e consumidores

- A comparação foi refeita com logs distintos e cwd explícito: `/tmp/clippy-explicit-rtc-ts-094.out` registra `pwd=/tmp/rtc-ts-094` e SHA `09499ce3bc7203644e37e5c73825d932d8295d89`; `/tmp/clippy-explicit-rtc-clippy-t2.out` registra `pwd=/tmp/rtc-clippy-t2` e SHA `764cff799872db335c6ef32d7874aa63fa6ec875`; `/tmp/clippy-explicit-head-final-3f521c0.out` registra `pwd=/Users/gladson/orca/workspaces/fiscal_rs/rtc-t1-base` e SHA `3f521c0cdf6308e711e682fcae6d068a75c8c651`. O mesmo comando sem `-D warnings`, `cargo clippy -p fiscal-napi --all-targets --all-features`, emitiu 122 warnings no baseline, 123 no T2 e 122 no HEAD final; a única diferença concreta foi `escape_xml_attr` `dead_code`, introduzido no T2, e eliminado no HEAD final pela correção local.
- `escape_xml_attr` recebeu apenas uma anotação local `#[allow(dead_code)]` explicando que o registro napi-rs ocorre fora da análise Rust; não há allow global. Após a correção, o mesmo comando no HEAD final em `/tmp/clippy-explicit-head-final-3f521c0.out` emitiu 122 warnings, sem diferença diagnóstica em relação ao baseline; o erro `match_str_case_mismatch` e os demais avisos permanecem preexistentes. O resultado de projeto (Clippy com `-D warnings`) e a verificação adicional NAPI continuam gates separados; nenhum warning novo permanece.
- `zfm_contract_roundtrips_camel_case_optional_competence` agora comprova omitido e `null` desserializando como `None`, ambos rejeitados por `validate()` com `MissingRequiredField`, e presente como `Some("2025-06")` aceito por `validate()`. O consumidor TypeScript `/tmp/rtc-ts-consumer.ts` foi typechecked com `npx --yes --package=typescript -- tsc --noEmit --skipLibCheck --strict`: `null` e string são aceitos, omissão é rejeitada pelo `@ts-expect-error` histórico, e `buildInvoice(config)` continua aceitando `config:any`; o comando passou.
- Os exemplos Rust de RTC foram exercitados pelos testes `cargo test -p fiscal-core zfm_contract_roundtrips_camel_case_optional_competence` e `cargo test -p fiscal-core xml_builder::det::tests` (124/124). A NAPI foi recompilada com `npm exec --yes --package=@napi-rs/cli -- napi build --platform --release` e chamada com o fixture JSON PL_010 real, produzindo `Error: Required tax field "IS.vBCIS" is missing`; o exemplo TypeScript completo de uma nota válida permanece ilustrativo (não foi alegado como execução integral), enquanto o consumidor de tipos e o caminho de erro foram executados.

## Registro de autorização

O owner aprovou a continuação após design e tasks e autorizou a execução no grupo FiscalRS. O modo de planejamento terminou. Cada tarefa será marcada como concluída somente após o checkpoint técnico correspondente.

## Apêndice operacional T1

- Worktree isolado: `/Users/gladson/orca/workspaces/fiscal_rs/rtc-t1-base`, branch `gladson/rtc-t1-base`; estado final limpo em `bc4f33a7f501eba9725040f313e9a948fd7bc7e6`.
- Commits desta preparação: `3f776bae7fe161e34b68df0ddd9043a5d1ef728a` (especificações), `9cb3e4ea1044f3f84149f8932e65f2228d91596a` (links intra-doc), `86eb5ea5a459cf2f241c695bcdf412dfe0b616bd` (client municipal Rustls/ring), `b62c1afbbc4e416b0948e853a3f17a076b9ddf2b` e `bc4f33a7f501eba9725040f313e9a948fd7bc7e6` (dependências e provider).
- Grafo final `cargo tree --workspace --all-features --target all`: `rustls 0.23.46`, `ring 0.17.14`, `hyper-rustls` e `tokio-rustls`; inversões para `native-tls`, `openssl` e `openssl-sys` não encontram package ID.
- Gates executados: `cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features`, `cargo test --workspace --doc --all-features` e `RUSTDOCFLAGS=-D warnings cargo doc --workspace --all-features` passaram.
- `cargo deny check` passa bans, licenses e sources, mas permanece não verde por `RUSTSEC-2026-0543` (`chrono` não mantido; sem versão corrigida), conforme saída oficial RustSec; não foi adicionada exceção ou supressão.
- O client municipal mantém a entrada pública `ProviderCtx::http_client`, valida o PFX com `fiscal_crypto::certificate::load_certificate`, converte a identidade para PEM PKCS#8/certificado e usa `reqwest` com `rustls-no-provider`/provider `ring`; o teste de PFX inválido comprova falha antes de transporte, sem certificado real ou transmissão.

## Apêndice operacional T2

- Compatibilidade pública mantida: APIs Rust/Serde/TS/NAPI existentes permanecem; `escape_xml` continua exportado para texto e `escapeXmlAttr` foi adicionado apenas como helper contextual de atributo.
- Correções incorporadas seletivamente: escape C14N de texto/atributos, serialização de campos fiscais pelo escaper de texto e varredura quote-aware para `>`, extração de `Id` e namespace durante assinatura. Não foram incorporados contratos remotos nem validação ZFM/PL010.
- Evidência: `cargo fmt --all`, `cargo test -p fiscal-core -p fiscal-crypto -p fiscal-napi --all-features` (712 + 65 testes unitários, doc-tests do fiscal-core; todos passaram), incluindo regressões de `>`, aspas, extração de Id e assinatura RSA-SHA1 existente.
- `cargo deny` permanece explicitamente pendente somente por `RUSTSEC-2026-0543` em `chrono`, sem alteração de política, exceção ou supressão. T4–T8 permanecem desmarcadas e o checkpoint do Techlead3 ainda é necessário antes de avançar.

## Apêndice operacional T3

- API aditiva: `IbsCbsData::validate` e `GCredPresIbsZfmData::validate` (com validação recursiva dos grupos RTC) foram adicionados sem remover ou alterar campos, construtores, setters, Serde, TS/NAPI ou o builder legado `String`.
- Validações limitadas ao XSD PL_010 versionado: padrões de CST/cClassTrib/cCredPres, decimais, alíquotas, competência `YYYY-MM` a partir de `2025-01`, enumeração ZFM `0..4`, escolhas `gIBSCBS`/`gIBSCBSMono`/transferência/ajuste e grupos regular/compra governamental dependentes de `gIBSCBS`.
- Checks: `cargo fmt --all`, `cargo clippy -p fiscal-core --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` (workspace passou; fiscal-core reportou 716 testes) e `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features` passaram.
- Não implementados em T3: `try_build_ibs_cbs_xml`, ligação ao fluxo principal e demais correções de geração, que foram reservadas para T4. Validação normativa fora do schema, alteração de política numérica/motor/vItem continuam fora do escopo; T5–T8 permanecem desmarcadas.

## Apêndice operacional T4

- `try_build_ibs_cbs_xml(&IbsCbsData) -> Result<String, FiscalError>` valida antes de usar o serializer compartilhado; `build_ibs_cbs_xml -> String` permanece disponível para compatibilidade, sem validação garantida, e não descarta grupos em combinações legadas inválidas.
- O caminho `xml_builder::det::build_det` usa o gerador verificado e propaga erros por `build_from_data` até os adaptadores NAPI existentes; gTribRegular/gTribCompraGov são serializados dentro de gIBSCBS, a ordem de créditos/estorno segue o XSD, e IS omite vIS quando não há bloco de valores.
- Checks: `cargo fmt --all`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` (workspace passou; fiscal-core 718 testes) e `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features` passaram. Fixtures de build_det com códigos antigos de dois/ três dígitos foram corrigidas para fronteiras PL_010 válidas sem relaxar asserts.
- T6–T8 permanecem desmarcadas; cargo deny continua pendente somente por RUSTSEC-2026-0543 em chrono, sem exceção/supressão. Nenhuma alteração foi feita em política numérica, vItem, crypto/TLS, chrono ou publicação.

## Apêndice operacional T5

- O gate estrutural reutiliza `fiscal_xsd::schemas::nfe_lote()` com os arquivos embutidos em `crates/fiscal-xsd/schemas/nfe_pl010/`: `enviNFe_v4.00.xsd` (raiz), `leiauteNFe_v4.00.xsd`, `tiposBasico_v4.00.xsd`, `DFeTiposBasicos_v1.00.xsd` e `xmldsig-core-schema_v1.01.xsd`, ligados por `xs:include`/`xs:import` conforme os `schemaLocation` oficiais.
- Fixtures estruturais PL_010 passam com NF-e completa, wrapper `enviNFe`, e assinatura XML sintética somente para satisfazer a cardinalidade do schema; não há certificado real, transmissão ou alegação de conformidade fiscal integral. Foram cobertos ad-valorem, IS com valores, IS ausente, regular/compra governamental, crédito ZFM com `competApur`, estorno e negativo derivado por `cClassTrib` fora do pattern com erro localizado.
- O gate revelou e corrigiu apenas a ordem estrutural de `gEstornoCred` antes da escolha de créditos, em commit T5 separado; APIs, Serde/TS/NAPI, política numérica, vItem e stack crypto/TLS permanecem inalterados. T6–T8 continuam pendentes e cargo deny segue pendente somente por RUSTSEC-2026-0543 em `chrono`, sem supressão.
- Complemento T5 (modelos e negativos): modelo 55 passa no caso completo PL_010; modelo 65 passa pelo mesmo fluxo principal com `InvoiceModel::Nfce`; ad-valorem + IS com valores, grupos regular/compra gov + ZFM + estorno e IS sem bloco de valores foram exercitados. Negativos derivados após validar o positivo cobrem `competApur` removido (elemento obrigatório), `gTribRegular` movido para fora de `gIBSCBS`, ordem invertida entre `gEstornoCred` e crédito ZFM, e cardinalidade/choice com `gIBSCBS` + `gIBSCBSMono`; cada assert verifica o elemento reportado pelo libxml2. O schema real exige `vBCIS` antes de `vIS`, portanto IS sem bloco de valores é rejeitado estruturalmente; não houve relaxamento ou correção de runtime.
- O XSD prova somente estrutura PL_010 e não regras de negócio SEFAZ específicas de modelo, validade de código tributário, assinatura criptográfica ou transmissão; a assinatura das fixtures é sintética apenas para satisfazer a cardinalidade. Os testes `validate`/`try_build` já existentes continuam cobrindo `None`/vazio e combinações inválidas antes do XML, sem duplicação; T6–T8 permanecem desmarcadas.

## Apêndice operacional T8

- Estado aprovado auditado: código em `ff2fa825d1e4d0c4d627c65e2871db95b814384e`, branch `gladson/rtc-t1-base`; docs isolados em `a1ad29f498347a852065cc9c783d569e71414088`, branch `docs/rtc-t7-docs`. Checkouts originais `master`/docs não foram tocados; remotes owner são `gladson/fiscal-rs` e `gladson/fiscal-rs-docs`, enquanto `upstream` JoaoHenriqueBarbosa e `tfiliano` permaneceram sem escrita.
- Gates T8: `cargo fmt --all --check` passou; `cargo clippy --all-targets --all-features -- -D warnings` passou no gate real; `cargo test --workspace --all-features` passou (728 fiscal-core, 65 fiscal-crypto, demais crates e XSD; sem falhas); `cargo test --workspace --doc --all-features` passou (24 fiscal-core, demais doc-tests verdes, 2 ignorados históricos); `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features` passou, com avisos ts-rs históricos não promovidos a rustdoc; `cargo deny check` passa bans/licenses/sources após fixar a dependência test-only `fiscal-xsd` em `version = "0.1.0"`, permanecendo bloqueado exclusivamente por RUSTSEC-2026-0543 em `chrono`, sem supressão.
- Matriz final: T2 escape contextual/C14N/assinatura existente; T3 `validate`/erros tipados/Serde nullable; T4 `try_build`/propagação/layout/IS; T5 XSD PL_010 root `enviNFe_v4.00.xsd` e imports oficiais, modelos 55/65, ad-valorem, regular/compra gov, ZFM/competência, estorno, IS e negativos localizados; T6 contratos Rust/Serde/TS/NAPI, `competApur: string | null`, `config:any`, erro IS antes XML; T7 docs isolados, exemplos e limites. Limites mantidos: XSD não prova regras fiscais SEFAZ específicas, tabelas/códigos normativos, assinatura criptográfica, transmissão ou cálculo/motor; sem OpenSSL/native-tls, RustCrypto/Rustls preservados.
- Riscos/pendências: cargo deny só chrono sem alternativa segura; `fiscal-napi` clippy separado mantém 122 warnings históricos e `match_str_case_mismatch` em `statusServico`, documentados sem supressão; propostas futuras priorizadas são MEI/CRT4, NFS-e Nacional, CT-e RTC, vItem somente com fonte/vigência e motor/tabelas/memória IBS/CBS, com chrono major apenas proposta item57. Reversão é por `git revert` dos commits de entrega, nunca reset compartilhado; T8 concluída e nenhum trabalho T9/T6 adicional foi iniciado.
