//! Modelo **comum** de NFS-e municipal — independente de provedor.
//!
//! Cada provedor (ABRASF 1.00..2.04, São Paulo PMSP, Simpliss) recebe este
//! modelo e produz o XML/JSON específico. A interface padrão fica em
//! [`crate::provider`]. Todos os valores monetários são representados em
//! centavos inteiros (`i64`), sem ponto flutuante.

use serde::{Deserialize, Serialize};

/// Ambiente de transmissão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ambiente {
    Producao,
    Homologacao,
}

impl Ambiente {
    /// Converte código numérico `tpAmb` (`1` produção, demais homologação).
    pub fn from_tp_amb(tp: i16) -> Self {
        if tp == 1 {
            Ambiente::Producao
        } else {
            Ambiente::Homologacao
        }
    }
}

/// Endereço genérico.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endereco {
    pub logradouro: String,
    pub numero: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complemento: Option<String>,
    pub bairro: String,
    /// Código IBGE do município (7 dígitos).
    pub c_mun: String,
    pub uf: String,
    pub cep: String,
}

/// Prestador (emitente) do serviço.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Emitente {
    pub cnpj: String,
    /// Inscrição municipal (obrigatória na maioria dos municípios próprios/ABRASF).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub im: Option<String>,
    pub razao_social: String,
    /// Código IBGE do município emissor.
    pub c_mun: String,
    pub uf: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endereco: Option<Endereco>,
    /// Optante pelo Simples Nacional.
    #[serde(default)]
    pub optante_simples: bool,
}

/// Tomador do serviço (opcional em alguns municípios).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tomador {
    /// CNPJ ou CPF (só dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub razao_social: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endereco: Option<Endereco>,
    /// Inscrição municipal do tomador (raro).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub im: Option<String>,
}

/// Dados de obra de construção civil (ABRASF 2.x e Reforma Tributária).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstrucaoCivil {
    /// Código da obra (`CodigoObra`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codigo_obra: Option<String>,
    /// Anotação de Responsabilidade Técnica (`Art`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
    /// Cadastro Imobiliário Brasileiro (`cCIB`, 8 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cib: Option<String>,
}

/// Grupo opcional de IBS/CBS em emissões municipais adaptadas à Reforma.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IbsCbsMunicipal {
    /// Finalidade da NFS-e (`0` regular).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin_nfse: Option<String>,
    /// Indicador de uso ou consumo pessoal (`0` não, `1` sim).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_final: Option<String>,
    /// Código indicador da operação (6 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_ind_op: Option<String>,
    /// Indicador de destinatário (`0` próprio tomador, `1` terceiro).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_dest: Option<String>,
    /// Código de situação tributária IBS/CBS (3 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cst: Option<String>,
    /// Código de classificação tributária IBS/CBS (6 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_class_trib: Option<String>,
}

/// Dados do serviço prestado.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Servico {
    /// Valor do serviço em centavos.
    pub valor_centavos: i64,
    /// Valor das deduções em centavos. Default 0.
    #[serde(default)]
    pub valor_deducoes_centavos: i64,
    /// Alíquota do ISS (%), ex.: `"2.00"`. Opcional (alguns provedores calculam).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aliquota_iss: Option<String>,
    /// ISS retido pelo tomador?
    #[serde(default)]
    pub iss_retido: bool,
    /// Item da lista de serviços (LC 116) — ex.: `"1.01"` ou `"0101"`.
    pub item_lista_servico: String,
    /// Código de tributação do município (`cTribMun` / `CodigoTributacaoMunicipio`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cod_tributacao_municipio: Option<String>,
    /// CNAE (exigido pela maioria dos municípios ABRASF).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnae: Option<String>,
    /// Discriminação/descrição do serviço.
    pub discriminacao: String,
    /// Município da prestação (IBGE 7 dígitos). Default = município do emitente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_mun_prestacao: Option<String>,
    // --- Retenções federais e descontos (ABRASF 2.x / SP v2) ---
    /// Valor de PIS em centavos.
    #[serde(default)]
    pub valor_pis_centavos: i64,
    /// Valor de COFINS em centavos.
    #[serde(default)]
    pub valor_cofins_centavos: i64,
    /// Valor de INSS em centavos.
    #[serde(default)]
    pub valor_inss_centavos: i64,
    /// Valor de IR em centavos.
    #[serde(default)]
    pub valor_ir_centavos: i64,
    /// Valor de CSLL em centavos.
    #[serde(default)]
    pub valor_csll_centavos: i64,
    /// Outras retenções em centavos.
    #[serde(default)]
    pub outras_retencoes_centavos: i64,
    /// Desconto incondicionado em centavos.
    #[serde(default)]
    pub desconto_incondicionado_centavos: i64,
    /// Desconto condicionado em centavos.
    #[serde(default)]
    pub desconto_condicionado_centavos: i64,
    /// Exigibilidade do ISS (`1` exigível, `2` não incidência, `3` isenção,
    /// `4` exportação, `5` imunidade, `6` suspensa decisão judicial, `7` suspensa proc. adm.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exigibilidade_iss: Option<u8>,
    /// Responsável pela retenção (`1` tomador, `2` intermediário).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub responsavel_retencao: Option<u8>,
    /// Município de incidência do ISS (IBGE 7 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub municipio_incidencia: Option<String>,
    /// Número do processo administrativo/judicial quando exigibilidade suspensa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numero_processo: Option<String>,
    /// Dados de construção civil, quando aplicável.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construcao_civil: Option<ConstrucaoCivil>,
    // --- Campos da reforma (SP v2 / IBS-CBS) ---
    /// `NBS` — código da Nomenclatura Brasileira de Serviços (9 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nbs: Option<String>,
    /// `cClassTrib` — classificação tributária IBS/CBS (6 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_class_trib: Option<String>,
    /// `cIndOp` — código indicador da operação (6 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_ind_op: Option<String>,
    /// Grupo estruturado IBS/CBS (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ibscbs: Option<IbsCbsMunicipal>,
}

/// RPS (Recibo Provisório de Serviços) — base dos provedores municipais.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rps {
    pub numero: i64,
    pub serie: String,
    /// Tipo do RPS (`1` RPS, `2` Nota Conjugada, `3` Cupom).
    #[serde(default = "tipo_rps_default")]
    pub tipo: u8,
    /// Data/hora de emissão (ISO 8601).
    pub data_emissao: String,
    /// Data de competência (`AAAA-MM-DD`). Quando ausente, usa a data de emissão.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub competencia: Option<String>,
    pub tomador: Tomador,
    pub servico: Servico,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natureza_operacao: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regime_especial_tributacao: Option<String>,
    #[serde(default)]
    pub incentivador_cultural: bool,
    /// Intermediário do serviço (SP e ABRASF 2.x).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intermediario: Option<Intermediario>,
    /// Outras informações complementares da prestação.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outras_informacoes: Option<String>,
}

/// Intermediário do serviço.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intermediario {
    /// CNPJ/CPF (só dígitos).
    pub doc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub razao_social: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub im: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_mun: Option<String>,
    #[serde(default)]
    pub iss_retido: bool,
}

fn tipo_rps_default() -> u8 {
    1
}

/// Entrada de emissão unitária: emitente + RPS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmitInput {
    pub emitente: Emitente,
    pub rps: Rps,
}

/// Entrada de emissão em lote (múltiplos RPS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoteInput {
    /// Número sequencial do lote.
    pub numero_lote: u64,
    /// Prestador emitente do lote.
    pub emitente: Emitente,
    /// Lista de RPS do lote (normalmente 1 a 50).
    pub rps: Vec<Rps>,
    /// `true` para envio síncrono (`EnviarLoteRpsSincrono`), `false` para assíncrono (`EnviarLoteRps`).
    #[serde(default)]
    pub modo_sincrono: bool,
}

/// Mensagem estruturada de erro ou alerta devolvida por um provedor municipal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MensagemRetorno {
    /// Código da mensagem (ex.: `E160`, `A001`).
    pub codigo: String,
    /// Descrição do erro ou alerta.
    pub mensagem: String,
    /// Sugestão de correção informada pelo provedor, quando presente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correcao: Option<String>,
}

/// Resultado de emissão em lote (síncrono ou assíncrono).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoteOutput {
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numero_lote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocolo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_recebimento: Option<String>,
    /// Notas autorizadas (preenchido no modo síncrono).
    #[serde(default)]
    pub notas: Vec<EmitOutput>,
    /// Mensagens de erro estruturadas.
    #[serde(default)]
    pub mensagens: Vec<MensagemRetorno>,
    /// Mensagens de alerta estruturadas.
    #[serde(default)]
    pub alertas: Vec<MensagemRetorno>,
    /// Corpo bruto da resposta.
    pub raw: String,
}

/// Entrada de cancelamento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelInput {
    pub numero_nfse: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codigo_verificacao: Option<String>,
    pub motivo: String,
    /// Código do motivo (ABRASF: `1` erro na emissão, `2` serviço não prestado,
    /// `3` erro de assinatura, `4` duplicidade).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codigo_motivo: Option<String>,
}

/// Entrada de substituição de NFS-e (`SubstituirNfse`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubstituirInput {
    /// Dados do cancelamento da NFS-e anterior.
    pub cancelamento: CancelInput,
    /// Dados do novo RPS que gera a NFS-e substituta.
    pub rps_substituto: EmitInput,
}

/// Entrada de consulta de NFS-e por RPS (`ConsultarNfsePorRps`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsultaRpsInput {
    pub numero: i64,
    pub serie: String,
    #[serde(default = "tipo_rps_default")]
    pub tipo: u8,
}

/// Entrada de consulta por faixa numérica de NFS-e (`ConsultarNfsePorFaixa`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsultaFaixaInput {
    pub numero_inicial: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numero_final: Option<u64>,
    #[serde(default = "pagina_default")]
    pub pagina: u32,
}

fn pagina_default() -> u32 {
    1
}

/// Tipo de consulta por período na ABRASF 2.x.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoConsultaPeriodo {
    /// Serviços prestados (`ConsultarNfseServicoPrestado`).
    #[default]
    Prestado,
    /// Serviços tomados (`ConsultarNfseServicoTomado`).
    Tomado,
}

/// Entrada de consulta por período (`AAAA-MM-DD`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsultaPeriodoInput {
    pub data_inicial: String,
    pub data_final: String,
    #[serde(default = "pagina_default")]
    pub pagina: u32,
    #[serde(default)]
    pub tipo_servico: TipoConsultaPeriodo,
}

/// Situação do processamento de um lote RPS (padrão ABRASF).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SituacaoLote {
    /// `1` — Lote não recebido.
    NaoRecebido,
    /// `2` — Lote não processado / em fila.
    NaoProcessado,
    /// `3` — Lote processado com erro.
    ProcessadoComErro,
    /// `4` — Lote processado com sucesso.
    ProcessadoComSucesso,
    /// Outro código informado pelo provedor.
    Desconhecida(u8),
}

impl SituacaoLote {
    /// Converte o código numérico ABRASF (`1`..`4`).
    pub fn from_codigo(codigo: u8) -> Self {
        match codigo {
            1 => Self::NaoRecebido,
            2 => Self::NaoProcessado,
            3 => Self::ProcessadoComErro,
            4 => Self::ProcessadoComSucesso,
            outro => Self::Desconhecida(outro),
        }
    }
}

/// Resultado da consulta de lote por protocolo (`ConsultarLoteRps`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsultaLoteOutput {
    pub situacao: SituacaoLote,
    #[serde(default)]
    pub notas: Vec<EmitOutput>,
    #[serde(default)]
    pub mensagens: Vec<MensagemRetorno>,
    #[serde(default)]
    pub alertas: Vec<MensagemRetorno>,
    pub raw: String,
}

/// Resultado da consulta de situação de lote (`ConsultarSituacaoLoteRps`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SituacaoLoteOutput {
    pub situacao: SituacaoLote,
    #[serde(default)]
    pub mensagens: Vec<MensagemRetorno>,
    pub raw: String,
}

/// Resultado paginado de consultas que retornam lista de notas (faixa/período).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsultaListaOutput {
    #[serde(default)]
    pub notas: Vec<EmitOutput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxima_pagina: Option<u32>,
    #[serde(default)]
    pub mensagens: Vec<MensagemRetorno>,
    pub raw: String,
}

/// Parâmetros para montagem determinística do link de visualização da NFS-e.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkParams {
    pub numero_nfse: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codigo_verificacao: Option<String>,
    pub cnpj_prestador: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inscricao_municipal: Option<String>,
    pub codigo_municipio: String,
}

/// Entrada para consulta remota de link de visualização via webservice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsultaLinkInput {
    pub numero_nfse: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codigo_verificacao: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serie_rps: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numero_rps: Option<i64>,
}

/// Situação resultante de uma emissão/consulta/cancelamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Autorizado,
    Rejeitado,
    Processando,
    Cancelado,
}

/// Resultado de emissão, consulta ou cancelamento unitário.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmitOutput {
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numero_nfse: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codigo_verificacao: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocolo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_emissao: Option<String>,
    /// XML da NFS-e (quando autorizada) ou do retorno.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xml: Option<String>,
    /// Motivo da rejeição (lista de erros concatenada).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motivo: Option<String>,
    /// Link de consulta/visualização da nota no portal da prefeitura, quando disponível.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Corpo bruto do retorno (auditoria).
    pub raw: String,
}
