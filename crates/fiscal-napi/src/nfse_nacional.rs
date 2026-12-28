//! NFS-e Nacional 1.02 para o Node.js. **Experimental**, como o cliente do crate
//! `fiscalbr-nfse`.
//!
//! Os dados passam primeiro pelos tipos deste módulo, que são os mesmos do
//! `index.d.ts` e recusam campo desconhecido, e depois pelos tipos do crate.

use std::time::Duration;

use fiscal_core::FiscalDate;
use fiscal_nfse::evento_102::{PedidoEvento, build_evento_xml};
use fiscal_nfse::national_client::{
    Ambiente, Cliente, Configuracao, Contrato, CorpoResposta, DocumentoDfe, DpsConsultada, Erro,
    EventoRegistrado, FiltroDfe, LoteDfe, Mensagem, NfseConsultada, NfseEmitida, Servico,
};
use fiscal_nfse::nfse_102::{
    BuildError, DpsBuildData, Substituicao, build_dps_substituta_xml, build_dps_xml, id_dps,
};
use napi::Env;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::retorno::{Falha, Retorno, camel, converter, ler};

// ── DPS ─────────────────────────────────────────────────────────────────────

/// Dados da DPS, leiaute 1.02, com os nomes de campo do leiaute.
///
/// Dinheiro e percentual são **texto** com duas casas: `'100.00'` é R$ 100,00 e
/// `'5.00'` é 5%. É diferente da NF-e e da NFS-e Via, que usam inteiros.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalDps {
    /// Identificação da DPS.
    pub ide: NfseNacionalIde,
    /// Prestador do serviço.
    pub prest: NfseNacionalPrestador,
    /// Tomador do serviço.
    pub toma: Option<NfseNacionalPessoa>,
    /// Destinatário: 0 é o próprio tomador, 1 é outra pessoa.
    #[napi(ts_type = "'0' | '1'")]
    pub ind_dest: String,
    /// Destinatário, quando não é o tomador.
    pub dest: Option<NfseNacionalDestinatario>,
    /// Intermediário do serviço.
    pub interm: Option<NfseNacionalPessoa>,
    /// Serviço prestado.
    pub serv: NfseNacionalServico,
    /// Valores e tributos.
    pub valores: NfseNacionalValores,
    /// IBS e CBS declarados. Os valores são calculados pelo sistema.
    pub ibscbs: Option<NfseNacionalIbsCbs>,
}

/// Identificação da DPS.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalIde {
    /// Ambiente: 1 produção, 2 homologação.
    #[napi(ts_type = "'1' | '2'")]
    pub tp_amb: String,
    /// Data e hora de emissão, com fuso, como `2026-12-20T10:00:00-03:00`.
    pub dh_emi: String,
    /// Versão do aplicativo emissor, com até 20 caracteres.
    pub ver_aplic: String,
    /// Série, com até 5 dígitos.
    pub serie: String,
    /// Número da DPS, com até 15 dígitos.
    pub n_dps: i64,
    /// Data de competência, AAAA-MM-DD.
    pub d_compet: String,
    /// Emitente: 1 prestador, 2 tomador, 3 intermediário.
    #[napi(ts_type = "'1' | '2' | '3'")]
    pub tp_emit: String,
    /// Finalidade: 0 é a NFS-e regular.
    #[napi(ts_type = "'0'")]
    pub fin_nfse: String,
    /// Código IBGE do município emissor.
    pub c_loc_emi: String,
    /// Motivo da emissão pelo tomador ou pelo intermediário: 1 importação, 2
    /// obrigação municipal, 3 recusa do prestador, 4 rejeição da nota do prestador.
    #[napi(ts_type = "'1' | '2' | '3' | '4'")]
    pub c_motivo_emis_ti: Option<String>,
}

/// Documento de uma pessoa. Informe exatamente um dos campos.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(
    rename_all(deserialize = "camelCase", serialize = "PascalCase"),
    deny_unknown_fields
)]
pub struct NfseNacionalDocumento {
    /// CNPJ, sem pontuação.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cnpj: Option<String>,
    /// CPF, sem pontuação.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpf: Option<String>,
    /// Número de identificação fiscal no exterior.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nif: Option<String>,
    /// Motivo para não informar o NIF: 0 não informado na origem, 1 dispensado, 2
    /// não exigido.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[napi(ts_type = "'0' | '1' | '2'")]
    pub nao_informado: Option<String>,
}

/// Prestador do serviço.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalPrestador {
    /// CNPJ, CPF ou identificação no exterior.
    pub doc: NfseNacionalDocumento,
    /// Inscrição municipal.
    pub im: Option<String>,
    /// Nome ou razão social.
    pub x_nome: Option<String>,
    /// Endereço.
    pub end: Option<NfseNacionalEndereco>,
    /// Telefone, só com dígitos.
    pub fone: Option<String>,
    /// E-mail.
    pub email: Option<String>,
    /// Regime tributário.
    pub reg_trib: NfseNacionalRegTrib,
}

/// Regime tributário do prestador.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalRegTrib {
    /// Simples Nacional: 1 não optante, 2 MEI, 3 ME ou EPP.
    #[napi(ts_type = "'1' | '2' | '3'")]
    pub op_simp_nac: String,
    /// Apuração da ME ou EPP: 1 tudo pelo Simples, 2 ISSQN por fora, 3 tudo por
    /// fora.
    #[napi(ts_type = "'1' | '2' | '3'")]
    pub reg_ap_trib_sn: Option<String>,
    /// Regime especial: 0 nenhum, 1 cooperativa, 2 estimativa, 3 microempresa
    /// municipal, 4 notário ou registrador, 5 autônomo, 6 sociedade de
    /// profissionais, 9 outros.
    #[napi(ts_type = "'0' | '1' | '2' | '3' | '4' | '5' | '6' | '9'")]
    pub reg_esp_trib: String,
}

/// Tomador ou intermediário.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalPessoa {
    /// CNPJ, CPF ou identificação no exterior.
    pub doc: NfseNacionalDocumento,
    /// Nome ou razão social.
    pub x_nome: Option<String>,
    /// Endereço.
    pub end: Option<NfseNacionalEndereco>,
    /// Telefone, só com dígitos.
    pub fone: Option<String>,
    /// E-mail.
    pub email: Option<String>,
}

/// Destinatário do serviço.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalDestinatario {
    /// CNPJ, CPF ou identificação no exterior.
    pub doc: NfseNacionalDocumento,
    /// Nome ou razão social.
    pub x_nome: String,
    /// Endereço.
    pub end: Option<NfseNacionalEndereco>,
    /// Telefone, só com dígitos.
    pub fone: Option<String>,
    /// E-mail.
    pub email: Option<String>,
}

/// Endereço. Informe `nacional` ou `exterior`, nunca os dois.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalEndereco {
    /// Município e CEP no Brasil.
    pub nacional: Option<NfseNacionalEnderecoNacional>,
    /// País e cidade no exterior.
    pub exterior: Option<NfseNacionalEnderecoExterior>,
    /// Logradouro.
    pub x_lgr: String,
    /// Número.
    pub nro: String,
    /// Complemento.
    pub x_cpl: Option<String>,
    /// Bairro.
    pub x_bairro: String,
}

/// Município e CEP.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalEnderecoNacional {
    /// Código IBGE do município.
    pub c_mun: String,
    /// CEP, com 8 dígitos.
    pub cep: String,
}

/// País e cidade no exterior.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalEnderecoExterior {
    /// Código ISO do país, com 2 letras.
    pub c_pais: String,
    /// Código postal.
    pub c_end: Option<String>,
    /// Cidade.
    pub x_cidade: String,
    /// Estado, província ou região.
    pub x_est: Option<String>,
}

/// Serviço prestado. Informe `cLocPrestacao` ou `cPaisPrestacao`.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalServico {
    /// Código IBGE do município da prestação.
    pub c_loc_prestacao: Option<String>,
    /// Código ISO do país da prestação, com 2 letras.
    pub c_pais_prestacao: Option<String>,
    /// Código de tributação nacional, com 6 dígitos.
    pub c_trib_nac: String,
    /// Código de tributação municipal.
    pub c_trib_mun: Option<String>,
    /// Código NBS.
    pub c_nbs: Option<String>,
    /// Código interno do contribuinte.
    pub c_int_contrib: Option<String>,
    /// Descrição do serviço.
    pub x_desc_serv: String,
}

/// Valores do serviço.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalValores {
    /// Valor do serviço, como `'100.00'`.
    pub v_serv: String,
    /// Tributos. O leiaute exige este grupo.
    pub trib: Option<NfseNacionalTributacao>,
}

/// Tributos.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalTributacao {
    /// ISSQN.
    pub trib_mun: NfseNacionalTribMun,
    /// Tributos federais.
    pub trib_fed: Option<NfseNacionalTribFed>,
    /// Total aproximado dos tributos. Só existe o valor 0, não informado.
    #[napi(ts_type = "'0'")]
    pub ind_tot_trib: String,
}

/// ISSQN.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalTribMun {
    /// Tributação: 1 tributável, 2 imunidade, 3 exportação, 4 não incidência.
    #[napi(ts_type = "'1' | '2' | '3' | '4'")]
    pub trib_issqn: String,
    /// Retenção: 1 não retido, 2 pelo tomador, 3 pelo intermediário.
    #[napi(ts_type = "'1' | '2' | '3'")]
    pub tp_ret_issqn: String,
    /// Alíquota, como `'5.00'`.
    pub p_aliq: Option<String>,
}

/// Tributos federais.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalTribFed {
    /// PIS e COFINS.
    pub piscofins: Option<NfseNacionalPisCofins>,
    /// Contribuição previdenciária retida.
    pub v_ret_cp: Option<String>,
    /// IRRF retido.
    pub v_ret_irrf: Option<String>,
    /// CSLL retida.
    pub v_ret_csll: Option<String>,
}

/// PIS e COFINS.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalPisCofins {
    /// Situação tributária, com 2 dígitos.
    pub cst: String,
    /// Base de cálculo.
    pub v_bc: Option<String>,
    /// Alíquota do PIS.
    pub p_aliq_pis: Option<String>,
    /// Alíquota da COFINS.
    pub p_aliq_cofins: Option<String>,
    /// Valor do PIS.
    pub v_pis: Option<String>,
    /// Valor da COFINS.
    pub v_cofins: Option<String>,
    /// Retenção de PIS, COFINS e CSLL, de 0 a 9, conforme o leiaute.
    #[napi(ts_type = "'0' | '1' | '2' | '3' | '4' | '5' | '6' | '7' | '8' | '9'")]
    pub tp_ret: Option<String>,
}

/// IBS e CBS declarados pelo emitente.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalIbsCbs {
    /// Uso ou consumo pessoal: 0 não, 1 sim.
    #[napi(ts_type = "'0' | '1'")]
    pub ind_final: Option<String>,
    /// Código indicador da operação, com 6 dígitos.
    pub c_ind_op: Option<String>,
    /// Situação tributária, com 3 dígitos.
    pub cst: String,
    /// Classificação tributária, com 6 dígitos.
    pub c_class_trib: String,
    /// Crédito presumido, tributação regular e diferimento.
    pub g_ibscbs: Option<NfseNacionalIbsCbsSituacao>,
}

/// Crédito presumido, tributação regular e diferimento.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalIbsCbsSituacao {
    /// Código do crédito presumido, com 2 dígitos.
    pub c_cred_pres: Option<String>,
    /// Situação da tributação regular. Exige `cClassTribReg`.
    pub cst_reg: Option<String>,
    /// Classificação da tributação regular. Exige `cstReg`.
    pub c_class_trib_reg: Option<String>,
    /// Diferimento do IBS estadual. Informe os três ou nenhum.
    pub p_dif_uf: Option<String>,
    /// Diferimento do IBS municipal.
    pub p_dif_mun: Option<String>,
    /// Diferimento da CBS.
    pub p_dif_cbs: Option<String>,
}

/// Nota que a DPS substitui.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalSubstituicao {
    /// Chave da NFS-e substituída.
    pub ch_substda: String,
    /// Motivo: 01 saída do Simples Nacional, 02 entrada no Simples Nacional, 03
    /// inclusão e 04 exclusão retroativa de imunidade ou isenção, 05 rejeição
    /// pelo tomador ou pelo intermediário, 99 outros.
    #[napi(ts_type = "'01' | '02' | '03' | '04' | '05' | '99'")]
    pub c_motivo: String,
    /// Descrição, de 15 a 255 caracteres. Obrigatória no motivo 99.
    pub x_motivo: Option<String>,
}

// ── Eventos ─────────────────────────────────────────────────────────────────

/// Pedido de registro de evento, leiaute 1.02.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalEvento {
    /// Ambiente: 1 produção, 2 homologação.
    #[napi(ts_type = "'1' | '2'")]
    pub tp_amb: String,
    /// Versão do aplicativo emissor, com até 20 caracteres.
    pub ver_aplic: String,
    /// Data e hora do evento, com fuso.
    pub dh_evento: String,
    /// CNPJ ou CPF de quem pede: uma das partes da nota, e não o procurador.
    pub autor: NfseNacionalDocumento,
    /// Chave da NFS-e que recebe o evento.
    pub ch_nfse: String,
    /// Parte específica do evento.
    pub detalhe: NfseNacionalDetalheEvento,
}

/// Parte específica do evento. Informe exatamente um dos campos.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalDetalheEvento {
    /// Cancelamento (101101).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancelamento: Option<NfseNacionalMotivoCancelamento>,
    /// Pedido para o município analisar um cancelamento (101103), quando o
    /// cancelamento direto não é mais permitido.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solicitacao_analise_fiscal: Option<NfseNacionalMotivoCancelamento>,
    /// Confirmação da nota (202201, 203202 ou 204203).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmacao: Option<NfseNacionalConfirmacao>,
    /// Rejeição da nota (202205, 203206 ou 204207).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rejeicao: Option<NfseNacionalRejeicao>,
}

/// Motivo do cancelamento.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalMotivoCancelamento {
    /// Motivo: 1 erro na emissão, 2 serviço não prestado, 9 outros.
    #[napi(ts_type = "'1' | '2' | '9'")]
    pub c_motivo: String,
    /// Descrição, de 15 a 255 caracteres.
    pub x_motivo: String,
}

/// Confirmação da nota.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalConfirmacao {
    /// Quem confirma.
    #[napi(ts_type = "'prestador' | 'tomador' | 'intermediario'")]
    pub papel: String,
}

/// Rejeição da nota.
///
/// @experimental
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct NfseNacionalRejeicao {
    /// Quem rejeita.
    #[napi(ts_type = "'prestador' | 'tomador' | 'intermediario'")]
    pub papel: String,
    /// Motivo: 1 duplicidade, 2 já emitida pelo tomador, 3 fato gerador não
    /// ocorreu, 4 erro de responsabilidade tributária, 5 erro de valor ou de data,
    /// 9 outros.
    #[napi(ts_type = "'1' | '2' | '3' | '4' | '5' | '9'")]
    pub c_motivo: String,
    /// Descrição, de 15 a 255 caracteres. Obrigatória no motivo 9.
    pub x_motivo: Option<String>,
}

// ── Funções ─────────────────────────────────────────────────────────────────

/// DPS gerada, ainda sem assinatura.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalDpsGerada {
    /// XML da DPS.
    pub xml: String,
    /// Identificador da DPS. Guarde antes de enviar: é com ele que se consulta se
    /// a nota foi gerada.
    pub id: String,
}

/// Gera o XML da DPS 1.02, sem assinatura.
///
/// Com `substituicao`, a DPS substitui outra nota, e o Sistema Nacional cancela a
/// anterior sozinho. Nenhum tributo é calculado.
///
/// @experimental Não validado no Sistema Nacional.
#[napi(ts_return_type = "NfseNacionalDpsGerada")]
pub fn build_nfse_nacional_dps_xml(
    #[napi(ts_arg_type = "NfseNacionalDps")] dps: Value,
    #[napi(ts_arg_type = "NfseNacionalSubstituicao")] substituicao: Option<Value>,
) -> Retorno<NfseNacionalDpsGerada> {
    let gerar = || {
        let dps: DpsBuildData = converter::<NfseNacionalDps, _>(dps)?;
        let xml = match substituicao {
            Some(s) => {
                let s: Substituicao = converter::<NfseNacionalSubstituicao, _>(s)?;
                build_dps_substituta_xml(&dps, &s)?
            }
            None => build_dps_xml(&dps)?,
        };
        let id = id_dps(&dps)?;
        Ok(NfseNacionalDpsGerada { xml, id })
    };
    Retorno(gerar())
}

/// Gera o XML do pedido de registro de evento, sem assinatura.
///
/// @experimental Não validado no Sistema Nacional.
#[napi(ts_return_type = "string")]
pub fn build_nfse_nacional_evento_xml(
    #[napi(ts_arg_type = "NfseNacionalEvento")] evento: Value,
) -> Retorno<String> {
    let gerar = || {
        let evento: PedidoEvento = converter::<NfseNacionalEvento, _>(evento)?;
        Ok(build_evento_xml(&evento)?)
    };
    Retorno(gerar())
}

/// Assina o XML da DPS. Os manuais não dizem qual algoritmo é exigido.
///
/// @experimental Não validado no Sistema Nacional.
#[napi(ts_return_type = "string")]
pub fn sign_nfse_nacional_dps_xml_with_algorithm(
    xml: String,
    private_key: String,
    certificate: String,
    #[napi(ts_arg_type = "'sha1' | 'sha256'")] algorithm: String,
) -> napi::Result<String> {
    let algorithm = crate::certificate::parse_signature_algorithm(&algorithm)?;
    fiscal_crypto::certificate::sign_dps_xml_with_algorithm(
        &xml,
        &private_key,
        &certificate,
        algorithm,
    )
    .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// Assina o XML do pedido de registro de evento. Os manuais não dizem qual
/// algoritmo é exigido.
///
/// @experimental Não validado no Sistema Nacional.
#[napi(ts_return_type = "string")]
pub fn sign_nfse_nacional_evento_xml_with_algorithm(
    xml: String,
    private_key: String,
    certificate: String,
    #[napi(ts_arg_type = "'sha1' | 'sha256'")] algorithm: String,
) -> napi::Result<String> {
    let algorithm = crate::certificate::parse_signature_algorithm(&algorithm)?;
    fiscal_crypto::certificate::sign_nfse_evento_xml_with_algorithm(
        &xml,
        &private_key,
        &certificate,
        algorithm,
    )
    .map_err(|e| napi::Error::from_reason(e.to_string()))
}

// ── Configuração ────────────────────────────────────────────────────────────

/// Configuração de `NfseNacionalClient` e de `NfseAdnClient`.
///
/// @experimental
#[napi(object)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseNacionalConfiguracao {
    /// Ambiente: 1 produção, 2 homologação. Precisa ser o `tpAmb` dos XMLs.
    #[napi(ts_type = "'1' | '2'")]
    pub ambiente: String,
    /// Endereço do servidor, sempre `https`. O padrão é o publicado no portal.
    pub url_base: Option<String>,
    /// Autoridades certificadoras aceitas além das do sistema, em PEM.
    pub ca_adicional_pem: Option<String>,
    /// Tempo máximo para conectar, em milissegundos. O padrão é 15000.
    pub tempo_conexao_ms: Option<u32>,
    /// Tempo máximo do pedido inteiro, em milissegundos. O padrão é 60000.
    pub tempo_total_ms: Option<u32>,
    /// Tamanho máximo, em bytes, da resposta e de cada XML descompactado. O padrão
    /// é 16 MiB.
    pub limite_resposta: Option<u32>,
    /// Rotas e campos diferentes dos provisórios.
    pub contrato: Option<NfseNacionalContrato>,
}

/// Declara o contrato: todo campo é opcional e troca o valor provisório.
macro_rules! contrato {
    ($($(#[$doc:meta])* $campo:ident,)+) => {
        /// Rotas e campos das APIs nacionais, **pendentes de confirmação no
        /// Swagger**.
        ///
        /// Informe só o que mudar. Os campos do JSON são caminhos:
        /// `/dados/chaveAcesso` é o `chaveAcesso` dentro de `dados`.
        ///
        /// @experimental
        #[napi(object)]
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct NfseNacionalContrato {
            $($(#[$doc])* pub $campo: Option<String>,)+
        }

        impl NfseNacionalContrato {
            fn aplicar(self, contrato: &mut Contrato) {
                $(if let Some(valor) = self.$campo {
                    contrato.$campo = valor;
                })+
            }
        }
    };
}

contrato! {
    /// Sefin: envio da DPS.
    rota_emissao,
    /// Sefin: consulta da NFS-e. `{chave}` dá lugar à chave de acesso.
    rota_nfse,
    /// Sefin: consulta da DPS. `{id}` dá lugar ao identificador.
    rota_dps,
    /// Sefin: envio do pedido de registro de evento, com `{chave}`.
    rota_eventos,
    /// Sefin: consulta de um evento, com `{chave}`, `{tipo}` e `{sequencia}`.
    rota_evento,
    /// ADN: distribuição de documentos, com `{nsu}`.
    rota_dfe,
    /// ADN: primeiro NSU de um dia, com `{data}` em AAAA-MM-DD.
    rota_primeiro_nsu,
    /// ADN: eventos de uma NFS-e, com `{chave}`.
    rota_eventos_adn,
    /// ADN: parâmetro com o CNPJ consultado.
    parametro_cnpj,
    /// ADN: parâmetro com o CPF consultado.
    parametro_cpf,
    /// ADN: parâmetro que pede vários documentos ou um só.
    parametro_lote,
    /// XML da DPS no pedido.
    pedido_dps,
    /// XML do pedido de registro de evento no pedido.
    pedido_evento,
    /// XML da NFS-e na resposta.
    resposta_nfse,
    /// XML do evento na resposta.
    resposta_evento,
    /// Chave de acesso na resposta e em cada documento do ADN.
    resposta_chave,
    /// Identificador da DPS na resposta.
    resposta_id_dps,
    /// Avisos na resposta.
    resposta_alertas,
    /// Lista de erros na resposta.
    resposta_erros,
    /// Erro único na resposta.
    resposta_erro,
    /// Código, dentro de cada mensagem.
    mensagem_codigo,
    /// Texto, dentro de cada mensagem.
    mensagem_descricao,
    /// Detalhe, dentro de cada mensagem.
    mensagem_complemento,
    /// ADN: situação do processamento.
    adn_situacao,
    /// ADN: situação que indica documentos encontrados.
    adn_localizados,
    /// ADN: situação que indica que não há documento.
    adn_sem_documentos,
    /// ADN: como a consulta foi autorizada.
    adn_tipo_consulta,
    /// ADN: lista de documentos.
    adn_documentos,
    /// ADN: primeiro NSU do dia.
    adn_primeiro_nsu,
    /// NSU, dentro de cada documento.
    documento_nsu,
    /// Tipo do documento, dentro de cada documento.
    documento_tipo,
    /// Tipo do evento, dentro de cada documento.
    documento_tipo_evento,
    /// XML, dentro de cada documento.
    documento_xml,
    /// Data de geração do NSU, dentro de cada documento.
    documento_data,
}

/// Certificado e configuração viram o cliente do crate.
fn criar_cliente(
    pfx: &[u8],
    senha: &str,
    configuracao: Value,
    servico: Servico,
) -> Result<Cliente, Falha> {
    let dados: NfseNacionalConfiguracao = ler("", configuracao)?;
    let ambiente = match dados.ambiente.as_str() {
        "1" => Ambiente::Producao,
        "2" => Ambiente::Homologacao,
        _ => return Err(Falha::entrada("ambiente", "esperado 1 ou 2")),
    };
    let certificado = fiscal_crypto::certificate::load_certificate(pfx, senha)
        .map_err(|e| Erro::Certificado(e.to_string()))?;
    let mut config = Configuracao::nova(ambiente, servico);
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
    if let Some(bytes) = dados.limite_resposta {
        config.limite_resposta = bytes as usize;
    }
    if let Some(contrato) = dados.contrato {
        contrato.aplicar(&mut config.contrato);
    }
    Ok(Cliente::novo(&certificado, config)?)
}

// ── Respostas ───────────────────────────────────────────────────────────────

/// Erro ou aviso do Sistema Nacional.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalMensagem {
    /// Código, como `E0714`. Vazio quando não foi informado.
    pub codigo: String,
    /// Texto.
    pub descricao: String,
    /// Detalhe do caso.
    pub complemento: Option<String>,
}

/// NFS-e gerada a partir da DPS enviada.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalEmitida {
    /// Chave de acesso, com 50 posições.
    pub chave: String,
    /// XML da NFS-e.
    pub xml: String,
    /// Avisos que vieram junto.
    pub alertas: Vec<NfseNacionalMensagem>,
    /// Resposta completa.
    #[napi(ts_type = "unknown")]
    pub resposta: Value,
}

/// NFS-e consultada pela chave.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalConsultada {
    /// XML da NFS-e. Ele não diz se a nota foi cancelada: consulte os eventos.
    pub xml: String,
    /// Resposta completa.
    #[napi(ts_type = "unknown")]
    pub resposta: Value,
}

/// NFS-e gerada a partir de uma DPS.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalDpsConsultada {
    /// Chave de acesso da NFS-e.
    pub chave: String,
    /// Resposta completa.
    #[napi(ts_type = "unknown")]
    pub resposta: Value,
}

/// Evento registrado na NFS-e.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalEventoRegistrado {
    /// XML do evento gerado pelo Sistema Nacional.
    pub xml: String,
    /// Resposta completa.
    #[napi(ts_type = "unknown")]
    pub resposta: Value,
}

/// De quem são os documentos pedidos ao ADN. Sem CNPJ nem CPF, são os do titular
/// do certificado.
///
/// @experimental
#[napi(object)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseNacionalFiltroDfe {
    /// CNPJ completo. Com outra raiz que não a do certificado, exige procuração.
    pub cnpj: Option<String>,
    /// CPF. Se não é o do certificado, exige procuração.
    pub cpf: Option<String>,
    /// `false` pede um documento só. Sem valor, fica o padrão do servidor.
    pub lote: Option<bool>,
}

/// Documentos devolvidos pelo ADN.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalLoteDfe {
    /// Documentos, na ordem recebida. Vazio quando não há nenhum.
    pub documentos: Vec<NfseNacionalDocumentoDfe>,
    /// Maior NSU do lote, ponto de partida da próxima consulta.
    pub ultimo_nsu: Option<i64>,
    /// Erros e avisos que vieram junto. Com o lote vazio, dizem o motivo.
    pub mensagens: Vec<NfseNacionalMensagem>,
    /// Como a consulta foi autorizada: `InscricaoCertificado`, `CnpjBase` ou
    /// `Procuracao`.
    pub tipo_consulta: Option<String>,
    /// Resposta completa.
    #[napi(ts_type = "unknown")]
    pub resposta: Value,
}

/// Documento distribuído pelo ADN.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalDocumentoDfe {
    /// Número sequencial do documento para o contribuinte.
    pub nsu: i64,
    /// Chave de acesso da NFS-e.
    pub chave: Option<String>,
    /// Tipo do documento, como `NFSE` ou `EVENTO`.
    pub tipo: Option<String>,
    /// Tipo do evento, como `CANCELAMENTO`.
    pub tipo_evento: Option<String>,
    /// Data de geração do NSU, como veio.
    pub data_geracao: Option<String>,
    /// XML do documento.
    pub xml: String,
}

/// Propriedades dos erros da NFS-e Nacional, além das de `Error`.
///
/// Com `ENVIO_INCERTO`, o documento pode ter chegado: consulte pelo
/// `identificador` antes de reenviar.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalErro {
    /// Tipo do erro.
    #[napi(
        ts_type = "'ENTRADA_INVALIDA' | 'CERTIFICADO' | 'SEM_CONEXAO' | 'ENVIO_INCERTO' | 'REJEICAO' | 'SEM_RESPOSTA' | 'LIMITE_RESPOSTA' | 'RESPOSTA_ILEGIVEL' | 'HTTP_INESPERADO' | 'DESCONHECIDO'"
    )]
    pub code: String,
    /// Texto do erro.
    pub message: String,
    /// Campo com problema, em `ENTRADA_INVALIDA`.
    pub campo: Option<String>,
    /// Identificador da DPS ou do pedido de evento, em `ENVIO_INCERTO`.
    pub identificador: Option<String>,
    /// Status HTTP, em `REJEICAO` e `HTTP_INESPERADO`.
    pub http: Option<u32>,
    /// Motivos informados, em `REJEICAO`.
    pub mensagens: Option<Vec<NfseNacionalMensagem>>,
    /// Resposta completa, em `REJEICAO` e, se for JSON, em `HTTP_INESPERADO`.
    #[napi(ts_type = "unknown")]
    pub resposta: Option<Value>,
}

// ── Clientes ────────────────────────────────────────────────────────────────

/// Cliente da Sefin Nacional, com autenticação mútua: emissão, consultas e
/// eventos.
///
/// Os campos do JSON estão pendentes de confirmação no Swagger e podem ser
/// trocados em `contrato`. O certificado do servidor é sempre conferido e nenhum
/// envio é repetido sozinho. Os erros têm as propriedades de `NfseNacionalErro`.
///
/// @experimental Nunca usado contra os servidores oficiais.
#[napi]
pub struct NfseNacionalClient {
    inner: Cliente,
}

#[napi]
impl NfseNacionalClient {
    /// Prepara o cliente com o certificado do contribuinte (`.pfx` ou `.p12`).
    ///
    /// @experimental
    #[napi(constructor)]
    pub fn new(
        env: Env,
        pfx_buffer: Buffer,
        passphrase: String,
        #[napi(ts_arg_type = "NfseNacionalConfiguracao")] configuracao: Value,
    ) -> napi::Result<Self> {
        criar_cliente(&pfx_buffer, &passphrase, configuracao, Servico::Sefin)
            .map(|inner| Self { inner })
            .map_err(|e| e.para_js(env.raw()))
    }

    /// Envia uma DPS assinada e devolve a NFS-e.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseNacionalEmitida>")]
    pub async fn emitir_dps(&self, xml: String) -> Retorno<NfseNacionalEmitida> {
        let nota = self.inner.emitir_dps(&xml).await;
        Retorno(nota.map(Into::into).map_err(Into::into))
    }

    /// Consulta a NFS-e pela chave. Devolve `null` se ela não existe.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseNacionalConsultada | null>")]
    pub async fn consultar_nfse(&self, chave: String) -> Retorno<Option<NfseNacionalConsultada>> {
        let nota = self.inner.consultar_nfse(&chave).await;
        Retorno(nota.map(|n| n.map(Into::into)).map_err(Into::into))
    }

    /// Consulta a chave da NFS-e pelo identificador da DPS. Devolve `null` se
    /// nenhuma nota foi gerada. O servidor só responde a quem é parte da nota.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseNacionalDpsConsultada | null>")]
    pub async fn consultar_dps(&self, id: String) -> Retorno<Option<NfseNacionalDpsConsultada>> {
        let dps = self.inner.consultar_dps(&id).await;
        Retorno(dps.map(|d| d.map(Into::into)).map_err(Into::into))
    }

    /// Diz se a DPS já gerou uma NFS-e. Serve para qualquer certificado válido.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<boolean>")]
    pub async fn dps_gerou_nfse(&self, id: String) -> Retorno<bool> {
        Retorno(self.inner.dps_gerou_nfse(&id).await.map_err(Into::into))
    }

    /// Envia um pedido de registro de evento assinado.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseNacionalEventoRegistrado>")]
    pub async fn registrar_evento(&self, xml: String) -> Retorno<NfseNacionalEventoRegistrado> {
        let evento = self.inner.registrar_evento(&xml).await;
        Retorno(evento.map(Into::into).map_err(Into::into))
    }

    /// Consulta um evento da nota. `sequencia` começa em 1, que é o padrão.
    /// Devolve `null` se o evento não existe.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseNacionalEventoRegistrado | null>")]
    pub async fn consultar_evento(
        &self,
        chave: String,
        tipo: String,
        #[napi(ts_arg_type = "number")] sequencia: Option<Value>,
    ) -> Retorno<Option<NfseNacionalEventoRegistrado>> {
        let consultar = async || {
            let sequencia = sequencia.map_or(Ok(1), |s| ler("sequencia", s))?;
            let evento = self.inner.consultar_evento(&chave, &tipo, sequencia);
            Ok(evento.await?.map(Into::into))
        };
        Retorno(consultar().await)
    }
}

/// Cliente do ADN, com autenticação mútua: distribuição de documentos por NSU.
///
/// Valem as mesmas observações de `NfseNacionalClient`.
///
/// @experimental Nunca usado contra os servidores oficiais.
#[napi]
pub struct NfseAdnClient {
    inner: Cliente,
}

#[napi]
impl NfseAdnClient {
    /// Prepara o cliente com o certificado do contribuinte (`.pfx` ou `.p12`).
    ///
    /// @experimental
    #[napi(constructor)]
    pub fn new(
        env: Env,
        pfx_buffer: Buffer,
        passphrase: String,
        #[napi(ts_arg_type = "NfseNacionalConfiguracao")] configuracao: Value,
    ) -> napi::Result<Self> {
        criar_cliente(&pfx_buffer, &passphrase, configuracao, Servico::Adn)
            .map(|inner| Self { inner })
            .map_err(|e| e.para_js(env.raw()))
    }

    /// Pede os documentos a partir de um NSU.
    ///
    /// Falta confirmar se o documento do próprio NSU entra na resposta: confira o
    /// primeiro NSU de cada lote.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseNacionalLoteDfe>")]
    pub async fn distribuir_dfe(
        &self,
        #[napi(ts_arg_type = "number")] nsu: Value,
        #[napi(ts_arg_type = "NfseNacionalFiltroDfe")] filtro: Option<Value>,
    ) -> Retorno<NfseNacionalLoteDfe> {
        let consultar = async || {
            let nsu = ler("nsu", nsu)?;
            let filtro: Option<NfseNacionalFiltroDfe> =
                filtro.map(|f| ler("filtro", f)).transpose()?;
            let filtro = filtro.map_or_else(FiltroDfe::default, |f| FiltroDfe {
                cnpj: f.cnpj,
                cpf: f.cpf,
                lote: f.lote,
            });
            self.inner.distribuir_dfe(nsu, &filtro).await?.try_into()
        };
        Retorno(consultar().await)
    }

    /// Consulta os eventos de uma NFS-e.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<NfseNacionalLoteDfe>")]
    pub async fn eventos_da_nfse(&self, chave: String) -> Retorno<NfseNacionalLoteDfe> {
        let consultar = async || self.inner.eventos_da_nfse(&chave).await?.try_into();
        Retorno(consultar().await)
    }

    /// Consulta o primeiro NSU de um dia, em AAAA-MM-DD. Devolve `null` se não
    /// houve documento.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<number | null>")]
    pub async fn primeiro_nsu(&self, data: String) -> Retorno<Option<i64>> {
        let consultar = async || {
            let data: FiscalDate = ler("data", data.into())?;
            let nsu = self.inner.primeiro_nsu(data).await?;
            nsu.map(numero).transpose()
        };
        Retorno(consultar().await)
    }
}

// ── Conversões ──────────────────────────────────────────────────────────────

/// Passa o NSU para um número que o JavaScript representa sem perda.
fn numero(nsu: u64) -> Result<i64, Falha> {
    const MAXIMO: i64 = (1 << 53) - 1;
    i64::try_from(nsu)
        .ok()
        .filter(|n| *n <= MAXIMO)
        .ok_or_else(|| Erro::RespostaIlegivel(format!("NSU grande demais: {nsu}")).into())
}

impl From<Mensagem> for NfseNacionalMensagem {
    fn from(m: Mensagem) -> Self {
        Self {
            codigo: m.codigo,
            descricao: m.descricao,
            complemento: m.complemento,
        }
    }
}

fn mensagens(lista: Vec<Mensagem>) -> Vec<NfseNacionalMensagem> {
    lista.into_iter().map(Into::into).collect()
}

impl From<NfseEmitida> for NfseNacionalEmitida {
    fn from(n: NfseEmitida) -> Self {
        Self {
            chave: n.chave,
            xml: n.xml,
            alertas: mensagens(n.alertas),
            resposta: n.resposta,
        }
    }
}

impl From<NfseConsultada> for NfseNacionalConsultada {
    fn from(n: NfseConsultada) -> Self {
        Self {
            xml: n.xml,
            resposta: n.resposta,
        }
    }
}

impl From<DpsConsultada> for NfseNacionalDpsConsultada {
    fn from(d: DpsConsultada) -> Self {
        Self {
            chave: d.chave,
            resposta: d.resposta,
        }
    }
}

impl From<EventoRegistrado> for NfseNacionalEventoRegistrado {
    fn from(e: EventoRegistrado) -> Self {
        Self {
            xml: e.xml,
            resposta: e.resposta,
        }
    }
}

impl TryFrom<DocumentoDfe> for NfseNacionalDocumentoDfe {
    type Error = Falha;

    fn try_from(d: DocumentoDfe) -> Result<Self, Falha> {
        Ok(Self {
            nsu: numero(d.nsu)?,
            chave: d.chave,
            tipo: d.tipo,
            tipo_evento: d.tipo_evento,
            data_geracao: d.data_geracao,
            xml: d.xml,
        })
    }
}

impl TryFrom<LoteDfe> for NfseNacionalLoteDfe {
    type Error = Falha;

    fn try_from(l: LoteDfe) -> Result<Self, Falha> {
        Ok(Self {
            ultimo_nsu: l.ultimo_nsu().map(numero).transpose()?,
            documentos: l
                .documentos
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            mensagens: mensagens(l.mensagens),
            tipo_consulta: l.tipo_consulta,
            resposta: l.resposta,
        })
    }
}

impl From<BuildError> for Falha {
    fn from(e: BuildError) -> Self {
        Self::entrada(&camel(e.field), format_args!("{} ({})", e.rule, e.value))
    }
}

impl From<Erro> for Falha {
    /// As propriedades são as de [`NfseNacionalErro`].
    fn from(erro: Erro) -> Self {
        let falha = |code| Self::nova(code, erro.to_string());
        match &erro {
            Erro::Entrada { campo, .. } => falha("ENTRADA_INVALIDA").com("campo", camel(campo)),
            Erro::Certificado(_) => falha("CERTIFICADO"),
            Erro::SemConexao(_) => falha("SEM_CONEXAO"),
            Erro::EnvioIncerto { identificador, .. } => {
                falha("ENVIO_INCERTO").com("identificador", identificador.as_str())
            }
            Erro::Rejeicao {
                http,
                mensagens,
                resposta,
            } => {
                let lista: Vec<Value> = mensagens
                    .iter()
                    .map(|m| {
                        let mut mensagem = json!({"codigo": m.codigo, "descricao": m.descricao});
                        if let Some(complemento) = &m.complemento {
                            mensagem["complemento"] = complemento.as_str().into();
                        }
                        mensagem
                    })
                    .collect();
                falha("REJEICAO")
                    .com("http", *http)
                    .com("mensagens", lista)
                    .com("resposta", resposta.clone())
            }
            Erro::SemResposta(_) => falha("SEM_RESPOSTA"),
            Erro::LimiteResposta(_) => falha("LIMITE_RESPOSTA"),
            Erro::RespostaIlegivel(_) => falha("RESPOSTA_ILEGIVEL"),
            Erro::Http(resposta) => {
                let falha = falha("HTTP_INESPERADO").com("http", resposta.status);
                match &resposta.corpo {
                    CorpoResposta::Json(corpo) => falha.com("resposta", corpo.clone()),
                    _ => falha,
                }
            }
            _ => falha("DESCONHECIDO"),
        }
    }
}
