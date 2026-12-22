# Requirements — Adequação RTC para NF-e/NFC-e

## Objetivo e decisões aprovadas

Adequar a geração e validação XML RTC de NF-e/NFC-e, incorporando seletivamente as correções úteis da branch dfehub-stable e preservando a API pública e a linha RustCrypto já integrada no repositório remoto.

Esta redação consolida o rascunho de requisitos e as decisões posteriores aprovadas no grupo FiscalRS. Não havia arquivo requirements.md previamente salvo.

- Primeira entrega: NF-e/NFC-e, geração e validação estrutural XML.
- Base nativa fixada: 09499ce3bc7203644e37e5c73825d932d8295d89, após reconciliar o checkout antigo b7474dd42d11f21f2e8d14e682d62f50d75c9240 em ambiente isolado.
- Selecionar e adaptar os trechos necessários de b94e70ea129f82a890b6a19f2ca4f7ebcd98c06c e 9138d345c3aad56c4829d409b74a279f98fdedca; não incorporar integralmente o fork.
- Preservar RustCrypto para certificados e assinaturas, Rustls/ring para TLS e libxml em seu papel existente de XSD.
- Manter construtores, campos, contratos Serde/TS e função String legada; adicionar validação explícita e geração verificada no fluxo principal/NAPI.
- Adiar vItem/ed1402409 até comprovação oficial de regra e vigência, sem ativação automática em 2027 nesta entrega.
- MEI, NFS-e Nacional, CT-e e motor de cálculo ficam como candidatos futuros, não como implementação desta entrega.

## Requisitos consolidados

1. Matriz de aderência: registrar cada requisito com fonte oficial, versão, vigência quando comprovada, regime, documento fiscal, evidência na base, situação e critério de aceite.
2. Separação das referências: distinguir obrigação normativa, comportamento implementado nas calculadoras e funcionalidade futura. A comparação considera legislação e notas técnicas aplicáveis; o roadmap das calculadoras, sozinho, não comprova uma obrigação.
3. XML e validações: cobrir campos obrigatórios, combinações permitidas, ordem dos grupos, códigos e totais no limite das correções selecionadas e dos schemas PL_010. Rejeitar entradas inválidas no caminho verificado sem omissão silenciosa de dados.
4. Crédito ZFM: quando o grupo existir, exigir competApur válido conforme o XSD versionado. Ausência deve produzir erro tipado; valores fictícios e panic não são alternativas de tratamento.
5. Compatibilidade: preservar GCredPresIbsZfmData.compet_apur como Option<String>, construtor de dois argumentos, setter e representação Serde/TS. Adicionar validate e try_build_ibs_cbs_xml com Result, usando o caminho verificado em build_det/build_from_data e propagando erros pelo mecanismo NAPI existente.
6. Legado: manter e descontinuar build_ibs_cbs_xml -> String, documentando expressamente que chamadas diretas à função antiga não têm garantia de validação.
7. Qualidade: comprovar as correções com testes unitários, fixtures positivas e negativas, XSD e compatibilidade de bindings, além dos checks obrigatórios existentes.
8. Documentação: descrever responsabilidades do FiscalRS e do sistema consumidor, limites de cobertura, exemplos, erros e migração para a API validada.

## Limites e fontes fixadas

- Referência do fork: https://github.com/tfiliano/fiscal-rs/tree/9138d345c3aad56c4829d409b74a279f98fdedca
- Calculadora regular: https://github.com/ReceitaFederal/calculadora-rtc-regime-regular/tree/0d4b073da96db8d015e50736d1552bbc7623224e
- Calculadora Simples: https://github.com/ReceitaFederal/calculadora-rtc-simples-nacional/tree/a926d5a76095ac0295a6612a9a54db7ffead2396
- Migração nativa existente: https://github.com/JoaoHenriqueBarbosa/fiscal-rs/pull/51
- A ausência de motor próprio não é, por si, prova de violação normativa. Esta entrega não promete cálculo completo regular/Simples nem conformidade tributária integral.
- Não alterar algoritmos, digests ou políticas estabelecidas de assinatura. As correções XML/C14N são funcionais e de interoperabilidade.

## Aceite

Os critérios detalhados de design.md e os checkpoints de tasks.md devem ser cumpridos. Preservar o estado local preexistente e registrar evidências por tarefa, sem declarar como aprovados checks que falharam ou que ainda não foram executados.
