//! NFS-e Via para o Node.js. **Experimental**, como o crate `fiscalbr-nfse-via`.
//!
//! Os dados chegam como JSON e passam por dois passos: primeiro pelos tipos
//! deste módulo, que são os mesmos do `index.d.ts` e recusam campo desconhecido
//! e número quebrado; depois pelos tipos do crate, que conferem o conteúdo.

use std::time::Duration;

use fiscal_nfse_via::calculo::EntradaCalculo;
use fiscal_nfse_via::cliente::{
    ClienteVia, Configuracao, Contrato, EnvioSubstituicao, Recebimento, ResultadoConsulta,
};
use fiscal_nfse_via::{ChaveAcesso, Notificacao, ViaError};
use napi::bindgen_prelude::{Buffer, JsObjectValue, Object, ToNapiValue};
use napi::{Env, JsError, JsValue, sys};
use napi_derive::napi;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

// ── Nota ────────────────────────────────────────────────────────────────────

/// Dados da NFS-e Via, leiaute 1.01, com os nomes de campo do leiaute.
///
/// Dinheiro é inteiro em centavos: `3000` é R$ 30,00. Alíquota é inteiro em
/// centésimos de ponto percentual: `175` é 1,75%. Data e hora são texto com
/// fuso, como `2026-12-27T10:05:00-03:00`.
///
/// @experimental Não validado no Ambiente Nacional.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseVia {
    /// Ambiente: 1 produção, 2 homologação.
    #[napi(ts_type = "'1' | '2'")]
    pub tp_amb: String,
    /// Versão do aplicativo emissor, com até 20 caracteres.
    pub ver_aplic: String,
    /// Situação: 100 gerada, 101 de substituição, 102 de decisão judicial.
    #[napi(ts_type = "'100' | '101' | '102'")]
    pub c_stat: String,
    /// Data e hora de emissão.
    pub dh_emi: String,
    /// Data e hora da passagem do veículo.
    pub dh_compet: String,
    /// Nota substituída, quando houver.
    pub subst: Option<NfseViaSubstituicao>,
    /// Concessionária.
    pub fornec: NfseViaFornecedor,
    /// Serviço prestado.
    pub serv: NfseViaServico,
    /// Valores e tributos. Use o resultado de `calcularNfseVia`.
    pub valores: NfseViaValores,
}

/// Nota substituída.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaSubstituicao {
    /// Chave da nota substituída.
    pub ch_substda: String,
    /// Motivo: 03 e 04 imunidade ou isenção, 06 cadastro do trecho, 07 erro no
    /// veículo, 99 outros.
    #[napi(ts_type = "'03' | '04' | '06' | '07' | '99'")]
    pub c_motivo: String,
    /// Descrição do motivo, de 15 a 255 caracteres.
    pub x_motivo: Option<String>,
}

/// Concessionária.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaFornecedor {
    /// CNPJ, sem pontuação.
    pub cnpj: String,
    /// Nome empresarial.
    pub x_nome: Option<String>,
    /// Código IBGE do município do endereço.
    pub c_mun: String,
}

/// Serviço de exploração de via.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaServico {
    /// Código do trecho de concessão, com 7 dígitos.
    pub c_loc_oper: String,
    /// Nome do trecho no cadastro.
    pub x_loc_oper: String,
    /// Código da praça de pedágio, com 7 dígitos.
    pub c_praca_emi: String,
    /// Nome da praça.
    pub x_praca_emi: String,
    /// Quilômetro da praça, em milionésimos: `10500000` é o km 10,5.
    pub km_praca_emi: i64,
    /// Código IBGE do município da praça.
    pub c_loc_emi: String,
    /// Nome do município da praça.
    pub x_loc_emi: String,
    /// Número sequencial da nota, com até 13 dígitos.
    pub n_nfse_via: i64,
    /// Série, com 3 caracteres.
    pub serie: String,
    /// Passagem do veículo.
    pub expl_via: NfseViaExploracao,
}

/// Passagem do veículo.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaExploracao {
    /// Categoria do veículo.
    #[napi(
        ts_type = "'00' | '01' | '02' | '03' | '04' | '05' | '06' | '07' | '08' | '09' | '10' | '11' | '12' | '99'"
    )]
    pub categ_veic: String,
    /// Sentido da passagem: ângulo de 0 a 359 a partir do norte.
    pub sentido: i64,
    /// Placa, com até 10 caracteres.
    pub placa: String,
    /// Código de acesso gerado pela concessionária, com 17 caracteres.
    pub cod_acesso_ped: String,
    /// Modalidade: 1 fluxo livre, 2 manual, 3 automático, 4 semiautomático, 5
    /// outros.
    #[napi(ts_type = "'1' | '2' | '3' | '4' | '5'")]
    pub mod_passagem: String,
    /// Código do contrato, com 4 caracteres.
    pub cod_contrato: String,
    /// Texto livre.
    pub x_inf_comp: Option<String>,
}

/// Valores do serviço e tributos.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaValores {
    /// Valor do serviço, em centavos.
    pub v_serv: i64,
    /// Pagamento: 1 débito, 2 crédito, 3 dinheiro, 4 eletrônico, 5 posterior, 6
    /// sem cobrança.
    #[napi(ts_type = "'1' | '2' | '3' | '4' | '5' | '6'")]
    pub mod_pagamento: String,
    /// Desconto incondicionado, em centavos.
    pub v_desc_incond: Option<i64>,
    /// Desconto condicionado, em centavos.
    pub v_desc_cond: Option<i64>,
    /// ISSQN.
    pub issqn: NfseViaIssqn,
    /// PIS e COFINS.
    pub piscofins: Option<NfseViaPisCofins>,
    /// IBS e CBS.
    pub ibscbs: Option<NfseViaIbsCbs>,
}

/// ISSQN.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaIssqn {
    /// Base de cálculo, em centavos.
    pub v_bc: i64,
    /// Alíquota efetiva: `175` é 1,75%.
    pub p_aliq: i64,
    /// Valor, em centavos.
    pub v_issqn: i64,
}

/// PIS e COFINS.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaPisCofins {
    /// Situação tributária.
    #[napi(ts_type = "'00' | '01' | '02' | '06' | '07' | '08' | '09' | '49' | '98'")]
    pub cst: String,
    /// Base de cálculo, em centavos.
    pub v_bc_pis_cofins: Option<i64>,
    /// Alíquota do PIS.
    pub p_aliq_pis: Option<i64>,
    /// Alíquota da COFINS.
    pub p_aliq_cofins: Option<i64>,
    /// Valor do PIS, em centavos.
    pub v_pis: Option<i64>,
    /// Valor da COFINS, em centavos.
    pub v_cofins: Option<i64>,
}

/// IBS e CBS.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaIbsCbs {
    /// Base de cálculo, em centavos.
    pub v_bc: i64,
    /// Valor líquido, em centavos.
    pub v_liq: i64,
    /// Valor total da nota, com IBS e CBS, em centavos.
    pub v_tot_nf: i64,
    /// Valor total do IBS, em centavos.
    pub v_ibs_tot: i64,
    /// Alíquota efetiva do IBS estadual.
    pub p_aliq_efet_uf: i64,
    /// Valor do IBS estadual, em centavos.
    pub v_ibs_uf: i64,
    /// Alíquota efetiva do IBS municipal.
    pub p_aliq_efet_mun: i64,
    /// Valor do IBS municipal, em centavos.
    pub v_ibs_mun: i64,
    /// Alíquota da CBS.
    pub p_aliq_cbs: i64,
    /// Valor da CBS, em centavos.
    pub v_cbs: i64,
}

/// Nota gerada, ainda sem assinatura.
///
/// @experimental
#[napi(object)]
pub struct NfseViaGerada {
    /// XML da nota.
    pub xml: String,
    /// Chave de acesso, com 50 posições.
    pub chave: String,
}

// ── Cálculo ─────────────────────────────────────────────────────────────────

/// Entrada de `calcularNfseVia`. Dinheiro em centavos; `175` é 1,75%.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaEntradaCalculo {
    /// Valor do serviço, em centavos.
    pub v_serv: i64,
    /// Pagamento: 1 débito, 2 crédito, 3 dinheiro, 4 eletrônico, 5 posterior, 6
    /// sem cobrança.
    #[napi(ts_type = "'1' | '2' | '3' | '4' | '5' | '6'")]
    pub mod_pagamento: String,
    /// Desconto incondicionado, em centavos.
    pub v_desc_incond: Option<i64>,
    /// Desconto condicionado, em centavos.
    pub v_desc_cond: Option<i64>,
    /// Alíquota efetiva do ISSQN, do cadastro do trecho.
    pub p_aliq_issqn: i64,
    /// PIS e COFINS já apurados.
    pub piscofins: Option<NfseViaPisCofins>,
    /// Alíquotas do IBS e da CBS. Sem elas, o grupo fica fora da nota.
    pub aliquotas_ibscbs: Option<NfseViaAliquotas>,
}

/// Alíquotas do IBS e da CBS, do cadastro do trecho.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaAliquotas {
    /// IBS estadual.
    pub p_aliq_efet_uf: i64,
    /// IBS municipal.
    pub p_aliq_efet_mun: i64,
    /// CBS.
    pub p_aliq_cbs: i64,
}

// ── Eventos ─────────────────────────────────────────────────────────────────

/// Evento vinculado a uma NFS-e Via.
///
/// @experimental Não validado no Ambiente Nacional.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaEvento {
    /// Ambiente: 1 produção, 2 homologação.
    #[napi(ts_type = "'1' | '2'")]
    pub tp_amb: String,
    /// Versão do aplicativo emissor, com até 20 caracteres.
    pub ver_aplic: String,
    /// Data e hora do evento, com fuso.
    pub dh_evento: String,
    /// Chave da nota que recebe o evento.
    pub ch_nfse_via: String,
    /// Parte específica do evento.
    pub detalhe: NfseViaDetalheEvento,
}

/// Parte específica do evento. Informe exatamente um dos campos.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaDetalheEvento {
    /// Cancelamento por serviço não prestado (101101).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancelamento: Option<NfseViaCancelamento>,
    /// Cancelamento por substituição (105102).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancelamento_por_substituicao: Option<NfseViaCancelamentoPorSubstituicao>,
    /// Manifestação do adquirente com aceite (203202). O XSD oficial recusa
    /// hoje qualquer manifestação.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifestacao_aceite: Option<NfseViaManifestacaoAceite>,
    /// Manifestação do adquirente com rejeição (203204). O XSD oficial recusa
    /// hoje qualquer manifestação.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifestacao_rejeicao: Option<NfseViaManifestacaoRejeicao>,
}

/// Cancelamento por serviço não prestado.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaCancelamento {
    /// Descrição do motivo, de 15 a 255 caracteres.
    pub x_motivo: String,
}

/// Cancelamento por substituição.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaCancelamentoPorSubstituicao {
    /// Descrição do motivo, de 15 a 255 caracteres.
    pub x_motivo: Option<String>,
    /// Chave da nota substituta.
    pub ch_substituta: String,
}

/// Manifestação do adquirente com aceite.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaManifestacaoAceite {
    /// Quem se manifesta.
    pub adquirente: NfseViaAdquirente,
}

/// Manifestação do adquirente com rejeição.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaManifestacaoRejeicao {
    /// Quem se manifesta.
    pub adquirente: NfseViaAdquirente,
    /// Motivo: 1 duplicidade, 2 passagem não ocorreu, 3 data, 4 categoria, 5
    /// placa, 6 valor do serviço, 7 pagamento, 8 deduções, 99 outros.
    #[napi(ts_type = "'1' | '2' | '3' | '4' | '5' | '6' | '7' | '8' | '99'")]
    pub c_cod_motivo_rejeicao: String,
    /// Descrição, de 15 a 55 caracteres. Só é aceita com o motivo 99.
    pub x_motivo_rejeita: Option<String>,
}

/// Adquirente do serviço.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseViaAdquirente {
    /// CPF ou CNPJ.
    pub documento: NfseViaDocumento,
    /// Nome ou razão social, de 2 a 60 caracteres.
    pub x_razao_social: String,
}

/// Documento do adquirente. Informe exatamente um dos campos.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NfseViaDocumento {
    /// CPF, sem pontuação.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpf: Option<String>,
    /// CNPJ, sem pontuação.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cnpj: Option<String>,
}

// ── Funções ─────────────────────────────────────────────────────────────────

/// Gera a chave de acesso e o XML da nota, sem assinatura.
///
/// `ambGer` é o ambiente gerador, de 1 dígito, e `codigoNumerico` é um número
/// de até 7 dígitos escolhido pelo emitente.
///
/// @experimental Não validado no Ambiente Nacional.
#[napi(ts_return_type = "NfseViaGerada")]
pub fn build_nfse_via_xml(
    #[napi(ts_arg_type = "NfseVia")] nota: Value,
    #[napi(ts_arg_type = "number")] amb_ger: Value,
    #[napi(ts_arg_type = "number")] codigo_numerico: Value,
) -> Retorno<NfseViaGerada> {
    let gerar = || {
        let nota: fiscal_nfse_via::NfseVia = converter::<NfseVia, _>(nota)?;
        let chave = nota
            .componentes_chave(
                ler("ambGer", amb_ger)?,
                ler("codigoNumerico", codigo_numerico)?,
            )?
            .gerar()?;
        Ok(NfseViaGerada {
            xml: fiscal_nfse_via::build_nfse_via_xml(&nota, &chave)?,
            chave: chave.into(),
        })
    };
    Retorno(gerar())
}

/// Gera o XML do evento, sem assinatura.
///
/// @experimental Não validado no Ambiente Nacional.
#[napi(ts_return_type = "string")]
pub fn build_nfse_via_evento_xml(
    #[napi(ts_arg_type = "NfseViaEvento")] evento: Value,
) -> Retorno<String> {
    let gerar = || {
        let evento = converter::<NfseViaEvento, _>(evento)?;
        Ok(fiscal_nfse_via::build_evento_via_xml(&evento)?)
    };
    Retorno(gerar())
}

/// Calcula ISSQN, IBS e CBS com as fórmulas do Anexo IV v1.00.05.
///
/// O resultado vai em `valores`, na nota. O arredondamento, com meio centavo
/// para cima, depende de confirmação oficial.
///
/// @experimental Não validado no Ambiente Nacional.
#[napi(ts_return_type = "NfseViaValores")]
pub fn calcular_nfse_via(
    #[napi(ts_arg_type = "NfseViaEntradaCalculo")] entrada: Value,
    dh_compet: String,
) -> Retorno<Value> {
    let calcular = || {
        let entrada: EntradaCalculo = converter::<NfseViaEntradaCalculo, _>(entrada)?;
        let valores = entrada.calcular(ler("dhCompet", dh_compet.into())?)?;
        Ok(para_camel(interno(serde_json::to_value(valores))?))
    };
    Retorno(calcular())
}

/// Assina o XML da nota. O XSD oficial só aceita `sha1`.
///
/// @experimental Não validado no Ambiente Nacional.
#[napi(ts_return_type = "string")]
pub fn sign_nfse_via_xml_with_algorithm(
    xml: String,
    private_key: String,
    certificate: String,
    #[napi(ts_arg_type = "'sha1' | 'sha256'")] algorithm: String,
) -> napi::Result<String> {
    let algorithm = crate::certificate::parse_signature_algorithm(&algorithm)?;
    fiscal_crypto::certificate::sign_nfse_via_xml_with_algorithm(
        &xml,
        &private_key,
        &certificate,
        algorithm,
    )
    .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// Assina o XML do evento. O XSD oficial só aceita `sha1`.
///
/// @experimental Não validado no Ambiente Nacional.
#[napi(ts_return_type = "string")]
pub fn sign_nfse_via_evento_xml_with_algorithm(
    xml: String,
    private_key: String,
    certificate: String,
    #[napi(ts_arg_type = "'sha1' | 'sha256'")] algorithm: String,
) -> napi::Result<String> {
    let algorithm = crate::certificate::parse_signature_algorithm(&algorithm)?;
    fiscal_crypto::certificate::sign_nfse_via_evento_xml_with_algorithm(
        &xml,
        &private_key,
        &certificate,
        algorithm,
    )
    .map_err(|e| napi::Error::from_reason(e.to_string()))
}

// ── Cliente ─────────────────────────────────────────────────────────────────

/// Configuração de `NfseViaClient`.
///
/// @experimental
#[napi(object)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseViaConfiguracao {
    /// Ambiente: 1 produção, 2 homologação. Precisa ser o `tpAmb` dos XMLs.
    #[napi(ts_type = "'1' | '2'")]
    pub ambiente: String,
    /// Endereço do servidor, sempre `https`. O padrão é o oficial do ambiente.
    pub url_base: Option<String>,
    /// Autoridades certificadoras aceitas além das do sistema, em PEM.
    pub ca_adicional_pem: Option<String>,
    /// Tempo máximo para conectar, em milissegundos. O padrão é 15000.
    pub tempo_conexao_ms: Option<u32>,
    /// Tempo máximo do pedido inteiro, em milissegundos. O padrão é 60000.
    pub tempo_total_ms: Option<u32>,
    /// Rotas e campos diferentes dos provisórios.
    pub contrato: Option<NfseViaContrato>,
}

/// Declara o contrato: todo campo é opcional e troca o valor provisório.
macro_rules! contrato {
    ($($(#[$doc:meta])* $campo:ident,)+) => {
        /// Rotas e campos da API REST, **pendentes de confirmação no Swagger**.
        ///
        /// Informe só o que mudar. Os campos do JSON são JSON Pointers:
        /// `/dados/protocolo` é o `protocolo` dentro de `dados`.
        ///
        /// @experimental
        #[napi(object)]
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct NfseViaContrato {
            $($(#[$doc])* pub $campo: Option<String>,)+
        }

        impl NfseViaContrato {
            fn aplicar(self, contrato: &mut Contrato) {
                $(if let Some(valor) = self.$campo {
                    contrato.$campo = valor;
                })+
            }
        }
    };
}

contrato! {
    /// Rota de envio da nota.
    rota_nota,
    /// Rota de envio do cancelamento.
    rota_cancelamento,
    /// Rota de envio da substituição.
    rota_substituicao,
    /// Rota da consulta por protocolo, com `{valor}` no lugar dele.
    rota_consulta_protocolo,
    /// Rota da consulta por chave ou evento, com `{valor}` no lugar deles.
    rota_consulta_chave,
    /// CNPJ da concessionária no pedido.
    pedido_cnpj,
    /// Chave de acesso no pedido.
    pedido_chave,
    /// XML da nota no pedido.
    pedido_nota,
    /// XML do evento no pedido.
    pedido_evento,
    /// Indicador de sucesso na resposta.
    resposta_sucesso,
    /// Protocolo na resposta.
    resposta_protocolo,
    /// Dados da resposta.
    resposta_dados,
    /// Texto da situação do documento, na consulta.
    resposta_situacao,
    /// Texto que indica documento validado.
    situacao_validada,
    /// Lista de mensagens na resposta.
    resposta_notificacoes,
    /// Tipo, dentro de cada mensagem.
    notificacao_tipo,
    /// Código, dentro de cada mensagem.
    notificacao_codigo,
    /// Texto, dentro de cada mensagem.
    notificacao_mensagem,
}

/// Nota substituta e evento 105102, já assinados.
///
/// @experimental
#[napi(object)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseViaEnvioSubstituicao {
    /// Chave da nota substituída.
    pub chave_substituida: String,
    /// Chave da nota substituta.
    pub chave_substituta: String,
    /// XML da nota substituta.
    pub nota: String,
    /// XML do evento de cancelamento por substituição.
    pub evento: String,
}

/// Mensagem do Ambiente Nacional.
///
/// @experimental
#[napi(object)]
pub struct NfseViaNotificacao {
    /// Código do erro ou do aviso.
    pub codigo: String,
    /// Texto.
    pub mensagem: String,
}

/// Confirmação de que o documento foi recebido. **Não** é autorização.
///
/// @experimental
#[napi(object)]
pub struct NfseViaRecebimento {
    /// Protocolo de recepção, usado em `consultarProtocolo`.
    pub protocolo: String,
    /// Avisos que vieram junto.
    pub notificacoes: Vec<NfseViaNotificacao>,
    /// Resposta completa.
    #[napi(ts_type = "unknown")]
    pub resposta: Value,
}

/// O que o Ambiente Nacional sabe do documento consultado.
///
/// @experimental
#[napi(object)]
pub struct NfseViaResultadoConsulta {
    /// Só `validado` confirma a nota ou o evento. Com `semRegistro` logo depois
    /// de um envio, repita a consulta antes de reenviar.
    #[napi(ts_type = "'validado' | 'rejeitado' | 'semConclusao' | 'semRegistro'")]
    pub situacao: String,
    /// Motivos da rejeição.
    pub notificacoes: Vec<NfseViaNotificacao>,
    /// Resposta completa. Falta quando não há registro.
    #[napi(ts_type = "unknown")]
    pub resposta: Option<Value>,
}

/// Propriedades dos erros da NFS-e Via, além das de `Error`.
///
/// Com `ENVIO_INCERTO`, o documento pode ter chegado: consulte pelo
/// `identificador` antes de reenviar.
///
/// @experimental
#[napi(object)]
pub struct NfseViaErro {
    /// Tipo do erro.
    #[napi(
        ts_type = "'ENTRADA_INVALIDA' | 'CERTIFICADO' | 'SEM_CONEXAO' | 'ENVIO_INCERTO' | 'REJEICAO' | 'SEM_RESPOSTA' | 'RESPOSTA_ILEGIVEL' | 'HTTP_INESPERADO' | 'DESCONHECIDO'"
    )]
    pub code: String,
    /// Texto do erro.
    pub message: String,
    /// Campo com problema, em `ENTRADA_INVALIDA`.
    pub campo: Option<String>,
    /// Chave da nota ou identificador do evento, em `ENVIO_INCERTO`.
    pub identificador: Option<String>,
    /// Status HTTP, em `REJEICAO` e `HTTP_INESPERADO`.
    pub http: Option<u32>,
    /// Motivos informados, em `REJEICAO`.
    pub notificacoes: Option<Vec<NfseViaNotificacao>>,
}

/// Cliente REST da concessionária, com autenticação mútua.
///
/// As rotas e os campos estão pendentes de confirmação no Swagger e podem ser
/// trocados em `contrato`. O certificado do servidor é sempre conferido e nenhum
/// envio é repetido sozinho. Os erros têm as propriedades de `NfseViaErro`.
///
/// @experimental Nunca usado contra o Ambiente Nacional.
#[napi]
pub struct NfseViaClient {
    inner: ClienteVia,
}

#[napi]
impl NfseViaClient {
    /// Prepara o cliente com o e-CNPJ da concessionária (`.pfx` ou `.p12`).
    ///
    /// @experimental
    #[napi(constructor)]
    pub fn new(
        env: Env,
        pfx_buffer: Buffer,
        passphrase: String,
        #[napi(ts_arg_type = "NfseViaConfiguracao")] configuracao: Value,
    ) -> napi::Result<Self> {
        criar_cliente(&pfx_buffer, &passphrase, configuracao)
            .map(|inner| Self { inner })
            .map_err(|e| e.para_js(env.raw()))
    }

    /// Envia uma nota assinada.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseViaRecebimento>")]
    pub async fn enviar_nota(&self, chave: String, xml: String) -> Retorno<NfseViaRecebimento> {
        let enviar = async || {
            let chave: ChaveAcesso = chave.parse()?;
            Ok(self.inner.enviar_nota(&chave, &xml).await?.into())
        };
        Retorno(enviar().await)
    }

    /// Envia um evento de cancelamento (101101) assinado.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseViaRecebimento>")]
    pub async fn cancelar(&self, chave: String, evento: String) -> Retorno<NfseViaRecebimento> {
        let enviar = async || {
            let chave: ChaveAcesso = chave.parse()?;
            Ok(self.inner.cancelar(&chave, &evento).await?.into())
        };
        Retorno(enviar().await)
    }

    /// Envia a nota substituta e o evento 105102 no mesmo pedido.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseViaRecebimento>")]
    pub async fn substituir(
        &self,
        #[napi(ts_arg_type = "NfseViaEnvioSubstituicao")] envio: Value,
    ) -> Retorno<NfseViaRecebimento> {
        let enviar = async || {
            let envio: NfseViaEnvioSubstituicao = ler("", envio)?;
            let envio = EnvioSubstituicao {
                chave_substituida: &envio.chave_substituida.parse()?,
                chave_substituta: &envio.chave_substituta.parse()?,
                nota: &envio.nota,
                evento: &envio.evento,
            };
            Ok(self.inner.substituir(envio).await?.into())
        };
        Retorno(enviar().await)
    }

    /// Consulta o resultado pelo protocolo de recepção.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseViaResultadoConsulta>")]
    pub async fn consultar_protocolo(
        &self,
        protocolo: String,
    ) -> Retorno<NfseViaResultadoConsulta> {
        let resultado = self.inner.consultar_protocolo(&protocolo).await;
        Retorno(resultado.map(Into::into).map_err(Into::into))
    }

    /// Consulta o resultado de uma nota pela chave de acesso.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseViaResultadoConsulta>")]
    pub async fn consultar_chave(&self, chave: String) -> Retorno<NfseViaResultadoConsulta> {
        let consultar = async || {
            let chave: ChaveAcesso = chave.parse()?;
            Ok(self.inner.consultar_chave(&chave).await?.into())
        };
        Retorno(consultar().await)
    }

    /// Consulta o resultado de um evento da nota.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseViaResultadoConsulta>")]
    pub async fn consultar_evento(
        &self,
        chave: String,
        #[napi(ts_arg_type = "'101101' | '105102' | '203202' | '203204'")] tipo: String,
    ) -> Retorno<NfseViaResultadoConsulta> {
        let consultar = async || {
            let chave: ChaveAcesso = chave.parse()?;
            let tipo = ler("tipo", tipo.into())?;
            Ok(self.inner.consultar_evento(&chave, tipo).await?.into())
        };
        Retorno(consultar().await)
    }
}

fn criar_cliente(pfx: &[u8], senha: &str, configuracao: Value) -> Result<ClienteVia, Erro> {
    let dados: NfseViaConfiguracao = ler("", configuracao)?;
    let certificado = fiscal_crypto::certificate::load_certificate(pfx, senha)
        .map_err(|e| ViaError::Certificado(e.to_string()))?;
    let mut config = Configuracao::nova(ler("ambiente", dados.ambiente.into())?);
    if let Some(url) = dados.url_base {
        config.url_base = url;
    }
    config.ca_adicional_pem = dados.ca_adicional_pem;
    let tempo = |ms: u32| Duration::from_millis(ms.into());
    if let Some(ms) = dados.tempo_conexao_ms {
        config.tempo_conexao = tempo(ms);
    }
    if let Some(ms) = dados.tempo_total_ms {
        config.tempo_total = tempo(ms);
    }
    if let Some(contrato) = dados.contrato {
        contrato.aplicar(&mut config.contrato);
    }
    Ok(ClienteVia::novo(&certificado, config)?)
}

// ── Conversões ──────────────────────────────────────────────────────────────

impl From<Notificacao> for NfseViaNotificacao {
    fn from(n: Notificacao) -> Self {
        Self {
            codigo: n.codigo,
            mensagem: n.mensagem,
        }
    }
}

fn notificacoes(lista: Vec<Notificacao>) -> Vec<NfseViaNotificacao> {
    lista.into_iter().map(Into::into).collect()
}

impl From<Recebimento> for NfseViaRecebimento {
    fn from(r: Recebimento) -> Self {
        Self {
            protocolo: r.protocolo,
            notificacoes: notificacoes(r.notificacoes),
            resposta: r.resposta,
        }
    }
}

impl From<ResultadoConsulta> for NfseViaResultadoConsulta {
    fn from(r: ResultadoConsulta) -> Self {
        let (situacao, lista, resposta) = match r {
            ResultadoConsulta::Validado { resposta } => ("validado", vec![], Some(resposta)),
            ResultadoConsulta::Rejeitado {
                notificacoes,
                resposta,
            } => ("rejeitado", notificacoes, Some(resposta)),
            ResultadoConsulta::SemConclusao { resposta } => {
                ("semConclusao", vec![], Some(resposta))
            }
            ResultadoConsulta::SemRegistro => ("semRegistro", vec![], None),
        };
        Self {
            situacao: situacao.into(),
            notificacoes: notificacoes(lista),
            resposta,
        }
    }
}

/// Lê um valor vindo do JavaScript. O erro diz em qual campo está o problema.
fn ler<T: DeserializeOwned>(nome: &str, valor: Value) -> Result<T, Erro> {
    serde_path_to_error::deserialize(valor).map_err(|e| {
        let campo = match e.path().to_string() {
            p if p == "." => nome.to_owned(),
            p => camel(&p),
        };
        Erro::Entrada {
            campo,
            motivo: e.into_inner().to_string(),
        }
    })
}

/// Passa pelo tipo `T`, do `index.d.ts`, e chega ao tipo `U`, do crate.
fn converter<T: DeserializeOwned + Serialize, U: DeserializeOwned>(
    valor: Value,
) -> Result<U, Erro> {
    let conferido: T = ler("", valor)?;
    ler("", interno(serde_json::to_value(conferido))?)
}

fn interno<T>(resultado: serde_json::Result<T>) -> Result<T, Erro> {
    resultado.map_err(|e| Erro::Entrada {
        campo: String::new(),
        motivo: e.to_string(),
    })
}

/// `v_bc_pis_cofins` vira `vBcPisCofins`.
fn camel(nome: &str) -> String {
    let mut maiuscula = false;
    let mut saida = String::with_capacity(nome.len());
    for c in nome.chars() {
        if c == '_' {
            maiuscula = true;
        } else if std::mem::take(&mut maiuscula) {
            saida.push(c.to_ascii_uppercase());
        } else {
            saida.push(c);
        }
    }
    saida
}

/// Passa as chaves para camelCase e retira os campos sem valor.
fn para_camel(valor: Value) -> Value {
    match valor {
        Value::Object(campos) => campos
            .into_iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (camel(&k), para_camel(v)))
            .collect(),
        outro => outro,
    }
}

// ── Erros ───────────────────────────────────────────────────────────────────

/// Erro deste módulo, antes de virar um `Error` do JavaScript.
pub enum Erro {
    /// Dado com formato errado.
    Entrada {
        /// Caminho do campo; vazio quando o problema é o objeto inteiro.
        campo: String,
        /// O que está errado.
        motivo: String,
    },
    /// Erro do crate.
    Via(ViaError),
}

impl From<ViaError> for Erro {
    fn from(e: ViaError) -> Self {
        Self::Via(e)
    }
}

impl Erro {
    fn dados(self) -> NfseViaErro {
        let mut dados = NfseViaErro {
            code: "ENTRADA_INVALIDA".into(),
            message: String::new(),
            campo: None,
            identificador: None,
            http: None,
            notificacoes: None,
        };
        let erro = match self {
            Self::Entrada { campo, motivo } if campo.is_empty() => {
                dados.message = format!("dados inválidos: {motivo}");
                return dados;
            }
            Self::Entrada { campo, motivo } => {
                dados.message = format!("campo {campo} inválido: {motivo}");
                dados.campo = Some(campo);
                return dados;
            }
            Self::Via(erro) => erro,
        };
        dados.message = erro.to_string();
        let code = match erro {
            ViaError::EntradaInvalida { campo, .. } => {
                dados.campo = Some(campo.into());
                "ENTRADA_INVALIDA"
            }
            ViaError::Certificado(_) => "CERTIFICADO",
            ViaError::SemConexao(_) => "SEM_CONEXAO",
            ViaError::EnvioIncerto { identificador, .. } => {
                dados.identificador = Some(identificador);
                "ENVIO_INCERTO"
            }
            ViaError::Rejeicao {
                http,
                notificacoes: lista,
            } => {
                dados.http = Some(http.into());
                dados.notificacoes = Some(notificacoes(lista));
                "REJEICAO"
            }
            ViaError::SemResposta(_) => "SEM_RESPOSTA",
            ViaError::RespostaIlegivel(_) => "RESPOSTA_ILEGIVEL",
            ViaError::HttpInesperado(http) => {
                dados.http = Some(http.into());
                "HTTP_INESPERADO"
            }
            _ => "DESCONHECIDO",
        };
        dados.code = code.into();
        dados
    }

    /// Cria o `Error` do JavaScript com as propriedades de [`NfseViaErro`].
    fn para_js(self, env: sys::napi_env) -> napi::Error {
        let dados = self.dados();
        let montar = || -> napi::Result<napi::Error> {
            let erro = napi::Error::new(dados.code, dados.message);
            // SAFETY: `env` é o da chamada em curso, na thread do JavaScript, e
            // `into_value` devolve um objeto dele.
            let mut objeto = unsafe {
                let valor = JsError::from(erro).into_value(env);
                Object::from_raw(env, valor)
            };
            if let Some(campo) = dados.campo {
                objeto.set_named_property("campo", campo)?;
            }
            if let Some(identificador) = dados.identificador {
                objeto.set_named_property("identificador", identificador)?;
            }
            if let Some(http) = dados.http {
                objeto.set_named_property("http", http)?;
            }
            if let Some(notificacoes) = dados.notificacoes {
                objeto.set_named_property("notificacoes", notificacoes)?;
            }
            Ok(napi::Error::from(objeto.to_unknown()))
        };
        montar().unwrap_or_else(|e| e)
    }
}

/// Resultado de uma função exportada. Diferente de `napi::Result`, leva ao
/// JavaScript um erro com propriedades, inclusive nas funções assíncronas.
pub struct Retorno<T>(Result<T, Erro>);

impl<T: ToNapiValue> ToNapiValue for Retorno<T> {
    unsafe fn to_napi_value(env: sys::napi_env, valor: Self) -> napi::Result<sys::napi_value> {
        match valor.0 {
            // SAFETY: repassa o `env` recebido.
            Ok(v) => unsafe { T::to_napi_value(env, v) },
            Err(e) => Err(e.para_js(env)),
        }
    }
}
