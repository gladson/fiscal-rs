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
- [ ] **T2. Adaptar as correções de escape XML — senior-3.2.** Incorporar somente os trechos necessários de b94e70e, preservando interfaces. Testar texto, atributos, aspas e > dentro de atributos, incluindo interoperabilidade das assinaturas existentes.
- [ ] **T3. Adicionar validação dos dados RTC — senior-3.2.** Implementar validate, preservando a estrutura pública. Rejeitar competência ZFM ausente ou inválida e combinações incompatíveis, com erros tipados, sem omissão de dados ou valores inventados.
- [ ] **T4. Corrigir a geração e propagar erros — senior-3.2.** Implementar try_build_ibs_cbs_xml, adaptar as correções de ordem e posicionamento dos grupos e usar o caminho validado em build_det/build_from_data. Dados inválidos devem retornar erro antes da emissão.
- [ ] **T5. Comprovar conformidade estrutural — senior-3.2.** Reutilizar fiscal-xsd e os schemas PL_010. Cobrir grupos alterados, ZFM, estorno e IS, com fixtures válidas e inválidas. Resultados de sucesso devem passar pelo XSD; entradas inválidas devem ser rejeitadas.
- [ ] **T6. Verificar contratos e bindings — senior-3.1.** Confirmar compatibilidade de construtores, campos, Serde, exports e TypeScript. Verificar a propagação dos erros pelo NAPI e registrar as mudanças de comportamento para entradas inválidas.
- [ ] **T7. Atualizar a documentação — senior-3.1.** Documentar a API validada, exemplos de uso e erros, migração da função legada, cobertura RTC e limitações. Alinhar documentação de certificados e transporte à stack nativa existente.
- [ ] **T8. Validar a entrega integrada — senior-3.2; validação pelo Techlead3.** Executar os checks exigidos, apresentar evidências e revisar o diff completo. Registrar conflitos resolvidos, dependências incorporadas e instruções de reversão.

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

## Registro de autorização

O owner aprovou a continuação após design e tasks e autorizou a execução no grupo FiscalRS. O modo de planejamento terminou. Cada tarefa será marcada como concluída somente após o checkpoint técnico correspondente.
