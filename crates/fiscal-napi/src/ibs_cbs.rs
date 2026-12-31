//! Cálculo, conferência, tabelas oficiais e cliente SVRS CFF do IBS e da CBS
//! para o Node.js. **Experimental**, como o crate `fiscalbr-ibscbs`.

use std::time::Duration;

use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::types::{InvoiceBuildData, TaxRegime};
use fiscal_core::{FiscalDate, FiscalError};
use fiscal_ibscbs::adaptadores::nfe::{
    ComponentesBaseNfe, ItemDaNota, calcular, calcular_base, calcular_com_contexto,
};
use fiscal_ibscbs::classificacao::{
    Anexo, CClassTrib, CCredPres, CatalogoTributario, CompraGovernamental, ContextoOperacao,
    Documento, EnteGovernamental, Grupo, IndicadorOperacao, PercentualCredPres, TipoAliquota,
    TipoCodigoAnexo, classificar, credito_presumido,
};
use fiscal_ibscbs::nfse::{conferir_dps, conferir_nfse as conferir_grupo, ler_nfse};
use fiscal_ibscbs::vigencia::{Vigencia, vigencia_em};
use fiscal_ibscbs::{
    DiferimentoMonofasico, Erro as ErroIbsCbs, ItemImpostoSeletivo, ItemMonofasico,
    ParametrosCredPres, ParametrosTribRegular, ParcelaMonofasica, Quantidade4, conferir_campos_nfe,
    conferir_nfe as conferir_valores, conferir_valor_total_nfe, totalizar_is,
};
use fiscal_sefaz::cff::{
    CffClient as SefazCffClient, CffClientConfig, CffConsultaResultado, CffEndpoint, OrigemDadosCff,
};
use napi::Env;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use serde_json::Value;

use crate::retorno::{Falha, Retorno};

/// Regra de validação que o documento não cumpre.
///
/// @experimental
#[napi(object)]
pub struct Divergencia {
    /// Número do item. Falta nas regras da nota toda.
    pub item: Option<u32>,
    /// Código da regra, como `'UB67-10'` na NF-e ou `'E1582'` na NFS-e. Começa com
    /// `'fiscalbr:'` quando não há código oficial.
    pub regra: String,
    /// Código oficial da rejeição, como 1069. Falta quando nenhum foi publicado.
    pub rejeicao: Option<u16>,
    /// O que está errado, com o valor esperado quando há um.
    pub motivo: String,
}

impl From<fiscal_ibscbs::Divergencia> for Divergencia {
    fn from(d: fiscal_ibscbs::Divergencia) -> Self {
        Self {
            item: d.item,
            regra: d.regra.into(),
            rejeicao: d.rejeicao,
            motivo: d.motivo,
        }
    }
}

/// Item para `calcularIbsCbs` e `calcularIbsCbsComContexto`.
///
/// @experimental
#[napi(object)]
pub struct ItemIbsCbs {
    /// CST do IBS e da CBS, 3 dígitos.
    pub cst: String,
    /// Classificação tributária, 6 dígitos. A redução de alíquota sai dela.
    pub c_class_trib: String,
    /// Base de cálculo, em centavos.
    #[napi(ts_type = "Cents")]
    pub base: i64,
    /// Percentual diferido dos três tributos, em décimos de milésimo de ponto
    /// percentual: `250000` é 25%. Só nos códigos que exigem `gDif`.
    #[napi(ts_type = "Rate4")]
    pub diferimento: Option<i64>,
    /// Redução de base de cálculo do IBS (`gRedBC/vRedBCIBS`), em centavos.
    #[napi(ts_type = "Cents")]
    pub reducao_base_ibs: Option<i64>,
    /// Redução de base de cálculo da CBS (`gRedBC/vRedBCCBS`), em centavos.
    #[napi(ts_type = "Cents")]
    pub reducao_base_cbs: Option<i64>,
    /// Devolução da CBS (`gCBS/gDevTrib/vDevTrib`), em centavos (somente NF-e).
    #[napi(ts_type = "Cents")]
    pub devolucao_cbs: Option<i64>,
    /// Parâmetros de crédito presumido (`gCredPresOper`).
    pub credito_presumido: Option<ParametrosCredPresInput>,
    /// Parâmetros de tributação regular (`gTribRegular`).
    pub tributacao_regular: Option<ParametrosTribRegularInput>,
    /// Parâmetros monofásicos (`gIBSCBSMono`, CST 620).
    pub monofasia: Option<ItemMonofasicoInput>,
}

/// Parâmetros de crédito presumido por operação (`gCredPresOper`).
///
/// @experimental
#[napi(object)]
pub struct ParametrosCredPresInput {
    /// Código `cCredPres` de 2 dígitos.
    pub c_cred_pres: String,
    /// Base do crédito presumido (`vBCCredPres`), em centavos. Omitido, usa `base` do item.
    #[napi(ts_type = "Cents")]
    pub base: Option<i64>,
    /// Percentual de IBS em `Rate4`. Omitido, tenta o percentual fixo da tabela.
    #[napi(ts_type = "Rate4")]
    pub percentual_ibs: Option<i64>,
    /// Percentual de CBS em `Rate4`. Omitido, tenta o percentual fixo da tabela.
    #[napi(ts_type = "Rate4")]
    pub percentual_cbs: Option<i64>,
    /// Condição suspensiva no IBS (`vCredPresCondSus`).
    pub condicao_suspensiva_ibs: Option<bool>,
    /// Condição suspensiva na CBS (`vCredPresCondSus`).
    pub condicao_suspensiva_cbs: Option<bool>,
    /// Declaração de pagamento ao fornecedor (`xDecPag`).
    pub declaracao_pagamento: Option<String>,
}

/// Parâmetros de tributação regular (`gTribRegular`).
///
/// @experimental
#[napi(object)]
pub struct ParametrosTribRegularInput {
    /// CST regular (`CSTReg`, 3 dígitos).
    pub cst_reg: String,
    /// Classificação regular (`cClassTribReg`, 6 dígitos).
    pub c_class_trib_reg: String,
    /// Alíquota efetiva regular IBS UF em `Rate4`. Omitida, calculada pela tabela na data.
    #[napi(ts_type = "Rate4")]
    pub p_aliq_efet_reg_ibs_uf: Option<i64>,
    /// Alíquota efetiva regular IBS Município em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub p_aliq_efet_reg_ibs_mun: Option<i64>,
    /// Alíquota efetiva regular CBS em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub p_aliq_efet_reg_cbs: Option<i64>,
}

/// Parcela ad rem monofásica (`gMonoPadrao`, `gMonoReten` ou `gMonoRet`).
///
/// @experimental
#[napi(object)]
pub struct ParcelaMonofasicaInput {
    /// Quantidade com 4 casas decimais (`10000` = `1.0000`).
    pub quantidade: i64,
    /// Alíquota ad rem do IBS em `Rate4` (`12500` = R$ 1,2500/un).
    #[napi(ts_type = "Rate4")]
    pub ad_rem_ibs: i64,
    /// Alíquota ad rem da CBS em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub ad_rem_cbs: i64,
}

/// Diferimento monofásico (`gMonoDif`).
///
/// @experimental
#[napi(object)]
pub struct DiferimentoMonofasicoInput {
    /// Percentual diferido do IBS em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub p_dif_ibs: i64,
    /// Percentual diferido da CBS em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub p_dif_cbs: i64,
}

/// Entrada completa de um item monofásico (`gIBSCBSMono`).
///
/// @experimental
#[napi(object)]
pub struct ItemMonofasicoInput {
    /// Monofasia padrão (`gMonoPadrao`).
    pub padrao: Option<ParcelaMonofasicaInput>,
    /// Monofasia com retenção (`gMonoReten`).
    pub retencao: Option<ParcelaMonofasicaInput>,
    /// Monofasia retida anteriormente (`gMonoRet`).
    pub retido_anteriormente: Option<ParcelaMonofasicaInput>,
    /// Diferimento monofásico (`gMonoDif`).
    pub diferimento: Option<DiferimentoMonofasicoInput>,
}

/// Contexto operacional para `calcularIbsCbsComContexto`.
///
/// @experimental
#[napi(object)]
pub struct ContextoIbsCbsInput {
    /// Documento fiscal: `'nfe'` (padrão) ou `'nfce'`.
    #[napi(ts_type = "'nfe' | 'nfce'")]
    pub documento: Option<String>,
    /// Finalidade (`finNFe`: 1..6; padrão: 1).
    pub finalidade: Option<u32>,
    /// Tipo de nota de débito (`tpNFDebito`).
    pub tp_nf_debito: Option<String>,
    /// Tipo de nota de crédito (`tpNFCredito`).
    pub tp_nf_credito: Option<String>,
    /// Regime tributário: `'normal'`, `'simplesNacional'`, `'simplesExcess'`, `'mei'`.
    #[napi(ts_type = "'normal' | 'simplesNacional' | 'simplesExcess' | 'mei'")]
    pub regime: Option<String>,
    /// Opção de regime IBS/CBS (`tpRegimeIBSCBS`).
    pub tp_regime_ibs_cbs: Option<String>,
    /// Código do ente em compra governamental (`'1'` União, `'2'` Estado, `'3'` DF, `'4'` Município).
    #[napi(ts_type = "'1' | '2' | '3' | '4'")]
    pub tp_ente_gov: Option<String>,
    /// Redutor da CBS em compra governamental em `Rate4` (ex.: `397000` = 39,7%).
    #[napi(ts_type = "Rate4")]
    pub redutor_cbs: Option<i64>,
    /// Redutor do IBS em compra governamental em `Rate4`, quando publicado.
    #[napi(ts_type = "Rate4")]
    pub redutor_ibs: Option<i64>,
}

/// Componentes para `calcularBaseNfeIbsCbs` (em centavos).
///
/// @experimental
#[napi(object)]
pub struct ComponentesBaseNfeInput {
    /// Valor do produto (`vProd`).
    #[napi(ts_type = "Cents")]
    pub v_prod: i64,
    /// Frete (`vFrete`).
    #[napi(ts_type = "Cents")]
    pub v_frete: Option<i64>,
    /// Seguro (`vSeg`).
    #[napi(ts_type = "Cents")]
    pub v_seg: Option<i64>,
    /// Outras despesas (`vOutro`).
    #[napi(ts_type = "Cents")]
    pub v_outro: Option<i64>,
    /// Desconto (`vDesc`).
    #[napi(ts_type = "Cents")]
    pub v_desc: Option<i64>,
    /// Imposto de Importação (`vII`).
    #[napi(ts_type = "Cents")]
    pub v_ii: Option<i64>,
    /// Imposto Seletivo (`vIS`).
    #[napi(ts_type = "Cents")]
    pub v_is: Option<i64>,
    /// ICMS (`vICMS`).
    #[napi(ts_type = "Cents")]
    pub v_icms: Option<i64>,
    /// ICMS UF Destino (`vICMSUFDest`).
    #[napi(ts_type = "Cents")]
    pub v_icms_uf_dest: Option<i64>,
    /// FCP (`vFCP`).
    #[napi(ts_type = "Cents")]
    pub v_fcp: Option<i64>,
    /// PIS (`vPIS`).
    #[napi(ts_type = "Cents")]
    pub v_pis: Option<i64>,
    /// COFINS (`vCOFINS`).
    #[napi(ts_type = "Cents")]
    pub v_cofins: Option<i64>,
    /// ISSQN (`vISSQN`).
    #[napi(ts_type = "Cents")]
    pub v_issqn: Option<i64>,
}

/// Entrada de item para `calcularImpostoSeletivo`.
///
/// @experimental
#[napi(object)]
pub struct ItemImpostoSeletivoInput {
    /// CST do IS (`CSTIS`, 3 dígitos).
    pub cst_is: String,
    /// Classificação do IS (`cClassTribIS`, 6 dígitos).
    pub c_class_trib_is: String,
    /// Base ad-valorem (`vBCIS`), em centavos.
    #[napi(ts_type = "Cents")]
    pub base: Option<i64>,
    /// Alíquota ad-valorem (`pIS`) em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub aliquota_ad_valorem: Option<i64>,
    /// Unidade tributável (`uTrib`).
    pub unidade_tributavel: Option<String>,
    /// Quantidade tributável (`qTrib`) com 4 casas decimais.
    pub quantidade_tributavel: Option<i64>,
    /// Alíquota específica (`adRemIS`) em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub aliquota_especifica: Option<i64>,
}

/// Resultado de `calcularImpostoSeletivo`.
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct ImpostoSeletivoResultado {
    /// Parcela ad-valorem em centavos.
    #[napi(ts_type = "Cents")]
    pub v_ad_valorem: i64,
    /// Parcela específica em centavos.
    #[napi(ts_type = "Cents")]
    pub v_especifico: i64,
    /// Valor total do IS em centavos.
    #[napi(ts_type = "Cents")]
    pub v_is: i64,
    /// Objeto `IsData` pronto para o item da NF-e.
    #[napi(ts_type = "IsData")]
    pub is_data: Value,
}

/// Resultado de `calcularIbsCbs`.
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct IbsCbsCalculado {
    /// Vai em `ibsCbs` de cada item da nota, na ordem recebida.
    #[napi(ts_type = "IbsCbsData[]")]
    pub itens: Vec<Value>,
    /// Vai em `ibsCbsTot` da nota.
    #[napi(ts_type = "IbsCbsTotData")]
    pub total: Value,
}

/// Registro retornado por `classificarIbsCbs`.
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct ClassificacaoIbsCbs {
    /// Código `cClassTrib` de 6 dígitos.
    pub codigo: String,
    /// Código CST de 3 dígitos.
    pub cst: String,
    /// Nome oficial da classificação.
    pub nome: String,
    /// Nome reduzido, quando informado.
    pub nome_reduzido: Option<String>,
    /// Dispositivo da LC 214/2025, quando informado.
    pub dispositivo: Option<String>,
    /// Número do anexo da LC 214/2025, quando vinculado.
    pub nro_anexo: Option<u32>,
    /// URL oficial da legislação, quando informada.
    pub url_legislacao: Option<String>,
    /// Tipo de alíquota (`'padrao'`, `'uniformeSetorial'`, `'uniformeNacional'`, `'fixa'`, `'semAliquota'`).
    pub tipo_aliquota: String,
    /// Redução de alíquota do IBS em `Rate4` (`600000` = 60%).
    #[napi(ts_type = "Rate4")]
    pub reducao_ibs: i64,
    /// Redução de alíquota da CBS em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub reducao_cbs: i64,
    /// Grupos exigidos/permitidos pela classificação e pelo CST.
    pub grupos: Vec<String>,
    /// Indicador de receita bruta do Simples Nacional (`0`..`5` ou `9`).
    pub tp_rbsn: u32,
    /// Indicador de doação (`0`, `1` ou `2`).
    pub tp_doacao: u32,
    /// Data inicial de vigência (`AAAA-MM-DD`).
    pub inicio: String,
    /// Data final de vigência (`AAAA-MM-DD`), quando houver.
    pub fim: Option<String>,
    /// Documentos fiscais que aceitam este código.
    pub documentos: Vec<String>,
}

/// Registro retornado por `consultarCreditoPresumido`.
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct CreditoPresumidoIbsCbs {
    /// Código `cCredPres` de 2 dígitos.
    pub codigo: String,
    /// Descrição oficial.
    pub descricao: String,
    /// Dispositivo legal.
    pub dispositivo: String,
    /// Se pode ser apropriado diretamente na nota.
    pub via_nota: bool,
    /// Se pode ser apropriado via evento.
    pub via_evento: bool,
    /// Se deduz do tributo do item (regra UB54a-10).
    pub deduz_do_tributo: bool,
    /// Se possui grupo de CBS.
    pub grupo_cbs: bool,
    /// Se possui grupo de IBS.
    pub grupo_ibs: bool,
    /// Se exige declaração de pagamento integral.
    pub exige_declaracao_pagamento: bool,
    /// Percentual da CBS no texto oficial.
    pub percentual_cbs: Option<String>,
    /// Percentual fixo da CBS em `Rate4`, quando numérico.
    #[napi(ts_type = "Rate4 | null")]
    pub percentual_cbs_fixo: Option<i64>,
    /// Percentual do IBS no texto oficial.
    pub percentual_ibs: Option<String>,
    /// Percentual fixo do IBS em `Rate4`, quando numérico.
    #[napi(ts_type = "Rate4 | null")]
    pub percentual_ibs_fixo: Option<i64>,
    /// Redução de transição do IBS no texto oficial.
    pub reducao_transicao_ibs: Option<String>,
    /// Orientação sobre a nota referenciada.
    pub nota_referenciada: String,
    /// Início de vigência da CBS (`AAAA-MM-DD`).
    pub inicio_cbs: Option<String>,
    /// Fim de vigência da CBS (`AAAA-MM-DD`).
    pub fim_cbs: Option<String>,
    /// Início de vigência do IBS (`AAAA-MM-DD`).
    pub inicio_ibs: Option<String>,
    /// Fim de vigência do IBS (`AAAA-MM-DD`).
    pub fim_ibs: Option<String>,
    /// Documentos fiscais que aceitam o código.
    pub documentos: Vec<String>,
}

/// Registro retornado por `consultarVigenciaIbsCbs`.
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct VigenciaIbsCbs {
    /// Primeiro dia de vigência (`AAAA-MM-DD`).
    pub inicio: String,
    /// Último dia de vigência (`AAAA-MM-DD`).
    pub fim: String,
    /// Alíquota nominal do IBS da UF em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub ibs_uf: i64,
    /// Alíquota nominal do IBS municipal em `Rate4`.
    #[napi(ts_type = "Rate4")]
    pub ibs_mun: i64,
    /// Alíquota nominal da CBS em `Rate4`, quando publicada.
    #[napi(ts_type = "Rate4 | null")]
    pub cbs: Option<i64>,
    /// Redutor da CBS em compras governamentais em `Rate4`, quando publicado.
    #[napi(ts_type = "Rate4 | null")]
    pub redutor_cbs: Option<i64>,
    /// Se já há cobrança efetiva (entra no valor a pagar).
    pub cobranca: bool,
    /// Se as alíquotas de 2026 ainda são aceitas na conferência.
    pub aceita_2026: bool,
    /// Fontes normativas oficiais.
    pub fonte: String,
}

/// Item retornado por `consultarAnexosNcmNbs`.
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct AnexoIbsCbs {
    /// Número do anexo na LC 214/2025.
    pub nro_anexo: u32,
    /// Descrição do anexo.
    pub desc_anexo: String,
    /// Número do item na lei complementar.
    pub nro_item_anexo_lei: String,
    /// Descrição do item no anexo.
    pub desc_item_anexo: String,
    /// Código NCM ou NBS (apenas dígitos).
    pub cod_ncm_nbs: String,
    /// `'ncm'` ou `'nbs'`.
    #[napi(ts_type = "'ncm' | 'nbs'")]
    pub tipo_codigo: String,
    /// Condição legal, quando houver.
    pub desc_condicao: Option<String>,
    /// Exceção legal, quando houver.
    pub desc_excecao: Option<String>,
    /// Primeiro dia de vigência (`AAAA-MM-DD`).
    pub inicio: String,
    /// Último dia de vigência (`AAAA-MM-DD`), quando houver.
    pub fim: Option<String>,
}

/// Registro retornado por `consultarIndicadorOperacao`.
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct IndicadorOperacaoIbsCbs {
    /// Código `cIndOp` de 6 dígitos.
    pub codigo: String,
    /// Descrição oficial.
    pub nome: String,
    /// Dispositivo da LC 214/2025.
    pub dispositivo_legal: String,
    /// Critério legal do local da operação.
    pub local: String,
    /// Local do fornecedor, quando aplicável.
    pub local_fornecedor: Option<String>,
    /// Característica do fornecedor, quando aplicável.
    pub caracteristica_fornecedor: Option<String>,
    /// Primeiro dia de vigência (`AAAA-MM-DD`).
    pub inicio: String,
    /// Último dia de vigência (`AAAA-MM-DD`), quando houver.
    pub fim: Option<String>,
    /// Documentos fiscais que aceitam o indicador.
    pub documentos: Vec<String>,
}

/// Opções de configuração do [`CffClient`].
///
/// @experimental
#[napi(object)]
pub struct CffConfiguracao {
    /// Diretório para cache em disco (`FileCache`). Omitido, usa cache em memória.
    pub cache_dir: Option<String>,
    /// Tempo de validade do cache em segundos. Padrão: `86400` (24 horas).
    pub ttl_segundos: Option<u32>,
    /// Sobrescrita da URL base (útil para testes com servidor mock local).
    pub base_url_override: Option<String>,
    /// Certificado CA adicional em PEM para validação TLS (útil em testes mTLS).
    pub ca_adicional_pem: Option<String>,
    /// Timeout da requisição HTTP em segundos.
    pub timeout_segundos: Option<u32>,
}

/// Resposta devolvida pelos métodos de consulta do [`CffClient`].
///
/// @experimental
#[napi(object, object_from_js = false)]
pub struct CffResposta {
    /// Dados JSON já deserializados.
    pub dados: Value,
    /// JSON bruto retornado pela API ou cache.
    pub json: String,
    /// Hash SHA-256 do `json`.
    pub sha256: String,
    /// Instante da obtenção em segundos Unix (UTC).
    pub obtido_em_unix: i64,
    /// Origem dos dados: `'rede'`, `'cache'` ou `'cacheExpiradoFallback'`.
    #[napi(ts_type = "'rede' | 'cache' | 'cacheExpiradoFallback'")]
    pub origem: String,
}

fn erro(e: impl std::fmt::Display) -> napi::Error {
    napi::Error::from_reason(e.to_string())
}

fn falha_ibscbs(e: ErroIbsCbs) -> Falha {
    let codigo = match &e {
        ErroIbsCbs::CstInexistente(_) => "CST_INEXISTENTE",
        ErroIbsCbs::ClassificacaoInexistente(_) => "CLASSIFICACAO_INEXISTENTE",
        ErroIbsCbs::ClassificacaoIncompativel { .. }
        | ErroIbsCbs::CatalogoClassificacaoIncompativel { .. } => "CLASSIFICACAO_INCOMPATIVEL",
        ErroIbsCbs::CreditoPresumidoInexistente(_) => "CREDITO_PRESUMIDO_INEXISTENTE",
        ErroIbsCbs::IndicadorOperacaoInexistente(_) => "INDICADOR_OPERACAO_INEXISTENTE",
        ErroIbsCbs::ForaDeVigencia { .. } | ErroIbsCbs::CatalogoForaDeVigencia { .. } => {
            "FORA_DE_VIGENCIA"
        }
        ErroIbsCbs::DataSemVigencia(_) => "DATA_SEM_VIGENCIA",
        _ => "ERRO_IBSCBS",
    };
    Falha::nova(codigo, e.to_string())
}

fn falha_sefaz(e: FiscalError) -> Falha {
    let codigo = match &e {
        FiscalError::Certificate(_) => "CERTIFICADO",
        FiscalError::Network(_) => "REDE",
        FiscalError::XmlParsing(_) => "RESPOSTA_INVALIDA",
        FiscalError::ConfigValidation(_) => "CONFIGURACAO",
        _ => "ERRO_CFF",
    };
    Falha::nova(codigo, e.to_string())
}

fn formatar_data((ano, mes, dia): (i16, i8, i8)) -> String {
    format!("{ano:04}-{mes:02}-{dia:02}")
}

fn parse_data(campo: &str, texto: &str) -> Result<FiscalDate, Falha> {
    texto
        .parse()
        .map_err(|e| Falha::entrada(campo, format!("data AAAA-MM-DD inválida: {e}")))
}

fn nome_tipo_aliquota(t: TipoAliquota) -> &'static str {
    match t {
        TipoAliquota::Padrao => "padrao",
        TipoAliquota::UniformeSetorial => "uniformeSetorial",
        TipoAliquota::UniformeNacional => "uniformeNacional",
        TipoAliquota::Fixa => "fixa",
        TipoAliquota::SemAliquota => "semAliquota",
        _ => "outro",
    }
}

fn nome_documento(d: Documento) -> &'static str {
    match d {
        Documento::NfeAbi => "nfeAbi",
        Documento::Nfe => "nfe",
        Documento::Nfce => "nfce",
        Documento::Cte => "cte",
        Documento::CteOs => "cteOs",
        Documento::Bpe => "bpe",
        Documento::BpeTa => "bpeTa",
        Documento::BpeTm => "bpeTm",
        Documento::Nf3e => "nf3e",
        Documento::Nfse => "nfse",
        Documento::NfseVia => "nfseVia",
        Documento::NfCom => "nfCom",
        Documento::NfAg => "nfAg",
        Documento::NfGas => "nfGas",
        Documento::Dere => "dere",
        Documento::Dir => "dir",
        Documento::Duimp => "duimp",
        _ => "outro",
    }
}

fn nome_grupo(g: Grupo) -> &'static str {
    match g {
        Grupo::IbsCbs => "ibsCbs",
        Grupo::IbsCbsMono => "ibsCbsMono",
        Grupo::Reducao => "reducao",
        Grupo::Diferimento => "diferimento",
        Grupo::TransferenciaCredito => "transferenciaCredito",
        Grupo::CreditoPresumidoIbsZfm => "creditoPresumidoIbsZfm",
        Grupo::AjusteCompetencia => "ajusteCompetencia",
        Grupo::ReducaoBase => "reducaoBase",
        Grupo::TributacaoRegular => "tributacaoRegular",
        Grupo::CreditoPresumidoOperacao => "creditoPresumidoOperacao",
        Grupo::MonofasiaPadrao => "monofasiaPadrao",
        Grupo::MonofasiaRetencao => "monofasiaRetencao",
        Grupo::MonofasiaRetidaAnteriormente => "monofasiaRetidaAnteriormente",
        Grupo::MonofasiaDiferimento => "monofasiaDiferimento",
        Grupo::DiferencaBiocombustivel => "diferencaBiocombustivel",
        Grupo::EstornoCredito => "estornoCredito",
        _ => "outro",
    }
}

impl From<&CClassTrib> for ClassificacaoIbsCbs {
    fn from(c: &CClassTrib) -> Self {
        let cst = c.cst();
        let grupos: Vec<String> = cst
            .grupos
            .iter()
            .chain(c.grupos.iter())
            .map(|g| nome_grupo(*g).to_owned())
            .collect();
        Self {
            codigo: c.codigo.to_owned(),
            cst: cst.codigo.to_owned(),
            nome: c.nome.to_owned(),
            nome_reduzido: c.nome_reduzido.map(str::to_owned),
            dispositivo: c.dispositivo.map(str::to_owned),
            nro_anexo: c.nro_anexo,
            url_legislacao: c.url_legislacao.map(str::to_owned),
            tipo_aliquota: nome_tipo_aliquota(c.tipo_aliquota).to_owned(),
            reducao_ibs: c.reducao_ibs.0,
            reducao_cbs: c.reducao_cbs.0,
            grupos,
            tp_rbsn: u32::from(c.tp_rbsn),
            tp_doacao: u32::from(c.tp_doacao),
            inicio: formatar_data(c.inicio),
            fim: c.fim.map(formatar_data),
            documentos: c
                .documentos
                .iter()
                .map(|d| nome_documento(*d).to_owned())
                .collect(),
        }
    }
}

impl From<&CCredPres> for CreditoPresumidoIbsCbs {
    fn from(c: &CCredPres) -> Self {
        let percentual_cbs_fixo = match c.percentual_cbs_tipado() {
            Some(PercentualCredPres::Fixo(r)) => Some(r.0),
            _ => None,
        };
        let percentual_ibs_fixo = match c.percentual_ibs_tipado() {
            Some(PercentualCredPres::Fixo(r)) => Some(r.0),
            _ => None,
        };
        Self {
            codigo: c.codigo.to_owned(),
            descricao: c.descricao.to_owned(),
            dispositivo: c.dispositivo.to_owned(),
            via_nota: c.via_nota,
            via_evento: c.via_evento,
            deduz_do_tributo: c.deduz_do_tributo,
            grupo_cbs: c.grupo_cbs,
            grupo_ibs: c.grupo_ibs,
            exige_declaracao_pagamento: c.exige_declaracao_pagamento,
            percentual_cbs: c.percentual_cbs.map(str::to_owned),
            percentual_cbs_fixo,
            percentual_ibs: c.percentual_ibs.map(str::to_owned),
            percentual_ibs_fixo,
            reducao_transicao_ibs: c.reducao_transicao_ibs.map(str::to_owned),
            nota_referenciada: c.nota_referenciada.to_owned(),
            inicio_cbs: c.inicio_cbs.map(formatar_data),
            fim_cbs: c.fim_cbs.map(formatar_data),
            inicio_ibs: c.inicio_ibs.map(formatar_data),
            fim_ibs: c.fim_ibs.map(formatar_data),
            documentos: c
                .documentos
                .iter()
                .map(|d| nome_documento(*d).to_owned())
                .collect(),
        }
    }
}

impl From<&Vigencia> for VigenciaIbsCbs {
    fn from(v: &Vigencia) -> Self {
        Self {
            inicio: formatar_data(v.inicio),
            fim: formatar_data(v.fim),
            ibs_uf: v.ibs_uf.0,
            ibs_mun: v.ibs_mun.0,
            cbs: v.cbs.map(|r| r.0),
            redutor_cbs: v.redutor_cbs.map(|r| r.0),
            cobranca: v.cobranca,
            aceita_2026: v.aceita_2026,
            fonte: v.fonte.to_owned(),
        }
    }
}

impl From<&Anexo> for AnexoIbsCbs {
    fn from(a: &Anexo) -> Self {
        Self {
            nro_anexo: a.nro_anexo,
            desc_anexo: a.desc_anexo.clone(),
            nro_item_anexo_lei: a.nro_item_anexo_lei.clone(),
            desc_item_anexo: a.desc_item_anexo.clone(),
            cod_ncm_nbs: a.cod_ncm_nbs.clone(),
            tipo_codigo: match a.tipo_codigo {
                TipoCodigoAnexo::Ncm => "ncm".to_owned(),
                TipoCodigoAnexo::Nbs => "nbs".to_owned(),
            },
            desc_condicao: a.desc_condicao.clone(),
            desc_excecao: a.desc_excecao.clone(),
            inicio: formatar_data(a.inicio),
            fim: a.fim.map(formatar_data),
        }
    }
}

impl From<&IndicadorOperacao> for IndicadorOperacaoIbsCbs {
    fn from(i: &IndicadorOperacao) -> Self {
        Self {
            codigo: i.codigo.clone(),
            nome: i.nome.clone(),
            dispositivo_legal: i.dispositivo_legal.clone(),
            local: i.local.clone(),
            local_fornecedor: i.local_fornecedor.clone(),
            caracteristica_fornecedor: i.caracteristica_fornecedor.clone(),
            inicio: formatar_data(i.inicio),
            fim: i.fim.map(formatar_data),
            documentos: i
                .documentos
                .iter()
                .map(|d| nome_documento(*d).to_owned())
                .collect(),
        }
    }
}

fn converter_resposta_cff(res: CffConsultaResultado) -> Result<CffResposta, Falha> {
    let dados: Value = serde_json::from_str(&res.payload)
        .map_err(|e| Falha::nova("RESPOSTA_INVALIDA", format!("JSON CFF inválido: {e}")))?;
    let origem = match res.origem {
        OrigemDadosCff::Rede => "rede",
        OrigemDadosCff::Cache => "cache",
        OrigemDadosCff::CacheExpiradoFallback => "cacheExpiradoFallback",
    };
    let obtido_em_unix = i64::try_from(res.fetched_at).unwrap_or(i64::MAX);
    Ok(CffResposta {
        dados,
        json: res.payload,
        sha256: res.sha256,
        obtido_em_unix,
        origem: origem.to_owned(),
    })
}

fn converter_item_da_nota(data: FiscalDate, i: ItemIbsCbs) -> Result<ItemDaNota, Falha> {
    let mut item = ItemDaNota::new(i.cst, i.c_class_trib, Cents(i.base));
    item.diferimento = i.diferimento.map(Rate4);
    item.reducao_base_ibs = i.reducao_base_ibs.map(Cents);
    item.reducao_base_cbs = i.reducao_base_cbs.map(Cents);
    item.devolucao_cbs = i.devolucao_cbs.map(Cents);
    if let Some(cp) = i.credito_presumido {
        let mut p = ParametrosCredPres::new(cp.c_cred_pres);
        p.base = cp.base.map(Cents);
        p.percentual_ibs = cp.percentual_ibs.map(Rate4);
        p.percentual_cbs = cp.percentual_cbs.map(Rate4);
        p.condicao_suspensiva_ibs = cp.condicao_suspensiva_ibs.unwrap_or(false);
        p.condicao_suspensiva_cbs = cp.condicao_suspensiva_cbs.unwrap_or(false);
        p.declaracao_pagamento = cp.declaracao_pagamento;
        item.credito_presumido = Some(p);
    }
    if let Some(reg) = i.tributacao_regular {
        let p = match (
            reg.p_aliq_efet_reg_ibs_uf,
            reg.p_aliq_efet_reg_ibs_mun,
            reg.p_aliq_efet_reg_cbs,
        ) {
            (Some(uf), Some(mun), Some(cbs)) => ParametrosTribRegular::new(
                reg.cst_reg,
                reg.c_class_trib_reg,
                Rate4(uf),
                Rate4(mun),
                Rate4(cbs),
            ),
            (None, None, None) => {
                ParametrosTribRegular::de_classificacao(&reg.cst_reg, &reg.c_class_trib_reg, data)
                    .map_err(falha_ibscbs)?
            }
            _ => {
                return Err(Falha::entrada(
                    "tributacaoRegular",
                    "informe todas as 3 alíquotas efetivas regulares ou omita todas para cálculo automático",
                ));
            }
        };
        item.tributacao_regular = Some(p);
    }
    if let Some(m) = i.monofasia {
        item.monofasia = Some(converter_monofasia_input(m));
    }
    Ok(item)
}

fn converter_monofasia_input(m: ItemMonofasicoInput) -> ItemMonofasico {
    let mut item = ItemMonofasico::default();
    item.padrao = m.padrao.map(|p| {
        ParcelaMonofasica::new(
            Quantidade4(p.quantidade),
            Rate4(p.ad_rem_ibs),
            Rate4(p.ad_rem_cbs),
        )
    });
    item.retencao = m.retencao.map(|p| {
        ParcelaMonofasica::new(
            Quantidade4(p.quantidade),
            Rate4(p.ad_rem_ibs),
            Rate4(p.ad_rem_cbs),
        )
    });
    item.retido_anteriormente = m.retido_anteriormente.map(|p| {
        ParcelaMonofasica::new(
            Quantidade4(p.quantidade),
            Rate4(p.ad_rem_ibs),
            Rate4(p.ad_rem_cbs),
        )
    });
    item.diferimento = m
        .diferimento
        .map(|d| DiferimentoMonofasico::new(Rate4(d.p_dif_ibs), Rate4(d.p_dif_cbs)));
    item
}

fn converter_contexto(
    data: FiscalDate,
    ctx: ContextoIbsCbsInput,
) -> Result<ContextoOperacao, Falha> {
    let documento = match ctx.documento.as_deref().unwrap_or("nfe") {
        "nfe" => Documento::Nfe,
        "nfce" => Documento::Nfce,
        outro => {
            return Err(Falha::entrada(
                "documento",
                format!("esperado 'nfe' ou 'nfce', recebido {outro:?}"),
            ));
        }
    };
    let mut out = ContextoOperacao::para_documento(documento);
    if let Some(fin) = ctx.finalidade {
        out.finalidade = u8::try_from(fin)
            .map_err(|_| Falha::entrada("finalidade", "finalidade fora de 0..255"))?;
    }
    out.tp_nf_debito = ctx.tp_nf_debito;
    out.tp_nf_credito = ctx.tp_nf_credito;
    if let Some(ref reg) = ctx.regime {
        out.regime = match reg.as_str() {
            "normal" => TaxRegime::Normal,
            "simplesNacional" => TaxRegime::SimplesNacional,
            "simplesExcess" => TaxRegime::SimplesExcess,
            "mei" => TaxRegime::Mei,
            outro => {
                return Err(Falha::entrada(
                    "regime",
                    format!("regime desconhecido: {outro:?}"),
                ));
            }
        };
    }
    out.tp_regime_ibs_cbs = ctx.tp_regime_ibs_cbs;
    if let Some(ref ente_str) = ctx.tp_ente_gov {
        let ente = EnteGovernamental::de_codigo(ente_str)
            .ok_or_else(|| Falha::entrada("tpEnteGov", "esperado '1', '2', '3' ou '4'"))?;
        let redutor_cbs = match ctx.redutor_cbs {
            Some(r) => Rate4(r),
            None => fiscal_ibscbs::vigencia::redutor_cbs(data).map_err(falha_ibscbs)?,
        };
        let mut compra = CompraGovernamental::new(ente, redutor_cbs);
        if let Some(r_ibs) = ctx.redutor_ibs {
            compra = compra.com_redutor_ibs(Rate4(r_ibs));
        }
        out.compra_gov = Some(compra);
    }
    Ok(out)
}

/// Calcula o IBS e a CBS dos itens de uma NF-e ou NFC-e e os totais.
///
/// `data` é a data de emissão, em AAAA-MM-DD, e escolhe a alíquota: há tabela para 2026
/// e 2027. Suporta redução, diferimento, redução de base (`gRedBC`), devolução (`gDevTrib`),
/// crédito presumido (`gCredPresOper`), tributação regular (`gTribRegular`) e monofasia
/// (`gIBSCBSMono`). Para compra governamental ou NFC-e, use `calcularIbsCbsComContexto`.
///
/// @experimental A base de cálculo é responsabilidade de quem chama (ou use `calcularBaseNfeIbsCbs`).
#[napi]
pub fn calcular_ibs_cbs(data: String, itens: Vec<ItemIbsCbs>) -> napi::Result<IbsCbsCalculado> {
    let data: FiscalDate = data.parse().map_err(erro)?;
    let itens: Vec<_> = itens
        .into_iter()
        .map(|i| converter_item_da_nota(data, i).map_err(|f| erro(f.mensagem())))
        .collect::<Result<_, _>>()?;
    let nota = calcular(data, &itens).map_err(erro)?;
    let json = nota.itens.iter().map(serde_json::to_value);
    Ok(IbsCbsCalculado {
        itens: json.collect::<Result<_, _>>().map_err(erro)?,
        total: serde_json::to_value(&nota.total).map_err(erro)?,
    })
}

/// Calcula o IBS e a CBS considerando o contexto operacional (NFC-e, finalidade,
/// regime tributário e compra governamental).
///
/// @experimental
#[napi(ts_return_type = "IbsCbsCalculado")]
pub fn calcular_ibs_cbs_com_contexto(
    data: String,
    contexto: ContextoIbsCbsInput,
    itens: Vec<ItemIbsCbs>,
) -> Retorno<IbsCbsCalculado> {
    let executar = || {
        let data = parse_data("data", &data)?;
        let ctx = converter_contexto(data, contexto)?;
        let itens: Vec<_> = itens
            .into_iter()
            .map(|i| converter_item_da_nota(data, i))
            .collect::<Result<_, _>>()?;
        let nota = calcular_com_contexto(data, &ctx, &itens).map_err(falha_ibscbs)?;
        let json = nota.itens.iter().map(serde_json::to_value);
        Ok(IbsCbsCalculado {
            itens: json
                .collect::<Result<_, _>>()
                .map_err(|e| Falha::entrada("", e))?,
            total: serde_json::to_value(&nota.total).map_err(|e| Falha::entrada("", e))?,
        })
    };
    Retorno(executar())
}

/// Calcula a base de cálculo (`vBC`) do IBS/CBS para NF-e/NFC-e segundo a LC 214/2025,
/// art. 12 e o cronograma da NT 2025.002.
///
/// @experimental
#[napi(ts_return_type = "Cents")]
pub fn calcular_base_nfe_ibs_cbs(
    data: String,
    componentes: ComponentesBaseNfeInput,
) -> Retorno<i64> {
    let executar = || {
        let data = parse_data("data", &data)?;
        let mut c = ComponentesBaseNfe::new(Cents(componentes.v_prod));
        c.v_frete = Cents(componentes.v_frete.unwrap_or(0));
        c.v_seg = Cents(componentes.v_seg.unwrap_or(0));
        c.v_outro = Cents(componentes.v_outro.unwrap_or(0));
        c.v_desc = Cents(componentes.v_desc.unwrap_or(0));
        c.v_ii = Cents(componentes.v_ii.unwrap_or(0));
        c.v_is = Cents(componentes.v_is.unwrap_or(0));
        c.v_icms = Cents(componentes.v_icms.unwrap_or(0));
        c.v_icms_uf_dest = Cents(componentes.v_icms_uf_dest.unwrap_or(0));
        c.v_fcp = Cents(componentes.v_fcp.unwrap_or(0));
        c.v_pis = Cents(componentes.v_pis.unwrap_or(0));
        c.v_cofins = Cents(componentes.v_cofins.unwrap_or(0));
        c.v_issqn = Cents(componentes.v_issqn.unwrap_or(0));
        calcular_base(&c, data).map(|v| v.0).map_err(falha_ibscbs)
    };
    Retorno(executar())
}

/// Calcula um item monofásico (`gIBSCBSMono`) e devolve o objeto pronto para a NF-e.
///
/// @experimental
#[napi(ts_return_type = "GIbsCbsMonoData")]
pub fn calcular_monofasia(item: ItemMonofasicoInput) -> Retorno<Value> {
    let executar = || {
        let calc = converter_monofasia_input(item)
            .calcular()
            .map_err(falha_ibscbs)?;
        serde_json::to_value(calc.to_nfe_data()).map_err(|e| Falha::entrada("", e))
    };
    Retorno(executar())
}

/// Calcula o Imposto Seletivo (ad-valorem, específico ou híbrido) de um item.
///
/// @experimental
#[napi(ts_return_type = "ImpostoSeletivoResultado")]
pub fn calcular_imposto_seletivo(
    item: ItemImpostoSeletivoInput,
) -> Retorno<ImpostoSeletivoResultado> {
    let executar = || {
        let calc = construir_item_is(item)?.calcular().map_err(falha_ibscbs)?;
        let is_data = serde_json::to_value(calc.to_is_data()).map_err(|e| Falha::entrada("", e))?;
        Ok(ImpostoSeletivoResultado {
            v_ad_valorem: calc.v_ad_valorem.0,
            v_especifico: calc.v_especifico.0,
            v_is: calc.v_is.0,
            is_data,
        })
    };
    Retorno(executar())
}

/// Calcula e totaliza o Imposto Seletivo (`ISTot`) para uma lista de itens.
///
/// @experimental
#[napi(ts_return_type = "IsTotData")]
pub fn totalizar_imposto_seletivo(itens: Vec<ItemImpostoSeletivoInput>) -> Retorno<Value> {
    let executar = || {
        let calculados = itens
            .into_iter()
            .map(|i| construir_item_is(i)?.calcular().map_err(falha_ibscbs))
            .collect::<Result<Vec<_>, _>>()?;
        let tot = totalizar_is(&calculados).map_err(falha_ibscbs)?;
        serde_json::to_value(tot.to_is_tot_data()).map_err(|e| Falha::entrada("", e))
    };
    Retorno(executar())
}

fn construir_item_is(i: ItemImpostoSeletivoInput) -> Result<ItemImpostoSeletivo, Falha> {
    match (
        i.base,
        i.aliquota_ad_valorem,
        i.unidade_tributavel,
        i.quantidade_tributavel,
        i.aliquota_especifica,
    ) {
        (Some(base), Some(p_is), Some(u), Some(q), Some(ad_rem)) => {
            Ok(ItemImpostoSeletivo::hibrido(
                i.cst_is,
                i.c_class_trib_is,
                Cents(base),
                Rate4(p_is),
                u,
                Quantidade4(q),
                Rate4(ad_rem),
            ))
        }
        (Some(base), Some(p_is), None, None, None) => Ok(ItemImpostoSeletivo::ad_valorem(
            i.cst_is,
            i.c_class_trib_is,
            Cents(base),
            Rate4(p_is),
        )),
        (None, None, Some(u), Some(q), Some(ad_rem)) => Ok(ItemImpostoSeletivo::especifico(
            i.cst_is,
            i.c_class_trib_is,
            u,
            Quantidade4(q),
            Rate4(ad_rem),
        )),
        _ => Err(Falha::entrada(
            "item",
            "informe (base + aliquotaAdValorem), (unidadeTributavel + quantidadeTributavel + aliquotaEspecifica) ou ambos",
        )),
    }
}

/// Consulta a tabela embarcada de `CST` e `cClassTrib` conferindo vigência na `data` (`AAAA-MM-DD`).
///
/// @experimental
#[napi(ts_return_type = "ClassificacaoIbsCbs")]
pub fn classificar_ibs_cbs(
    cst: String,
    c_class_trib: String,
    data: String,
) -> Retorno<ClassificacaoIbsCbs> {
    let consultar = || {
        let data = parse_data("data", &data)?;
        let classe = classificar(&cst, &c_class_trib, data).map_err(falha_ibscbs)?;
        Ok(ClassificacaoIbsCbs::from(classe))
    };
    Retorno(consultar())
}

/// Consulta a tabela embarcada de crédito presumido (`cCredPres`) pelo código de 2 dígitos.
///
/// @experimental
#[napi(ts_return_type = "CreditoPresumidoIbsCbs")]
pub fn consultar_credito_presumido(codigo: String) -> Retorno<CreditoPresumidoIbsCbs> {
    Retorno(
        credito_presumido(&codigo)
            .map(CreditoPresumidoIbsCbs::from)
            .map_err(falha_ibscbs),
    )
}

/// Consulta a vigência e as alíquotas nominais do IBS/CBS para uma data (`AAAA-MM-DD`).
///
/// @experimental
#[napi(ts_return_type = "VigenciaIbsCbs")]
pub fn consultar_vigencia_ibs_cbs(data: String) -> Retorno<VigenciaIbsCbs> {
    let consultar = || {
        let data = parse_data("data", &data)?;
        let v = vigencia_em(data).map_err(falha_ibscbs)?;
        Ok(VigenciaIbsCbs::from(v))
    };
    Retorno(consultar())
}

/// Consulta itens vigentes dos Anexos da LC 214/2025 por prefixo NCM ou código NBS.
///
/// `tipo` deve ser `'ncm'` ou `'nbs'`. `data` no formato `AAAA-MM-DD`.
///
/// @experimental
#[napi(ts_return_type = "AnexoIbsCbs[]")]
pub fn consultar_anexos_ncm_nbs(
    codigo: String,
    #[napi(ts_arg_type = "'ncm' | 'nbs'")] tipo: String,
    data: String,
) -> Retorno<Vec<AnexoIbsCbs>> {
    let consultar = || {
        let data = parse_data("data", &data)?;
        let catalogo = CatalogoTributario::embarcado();
        let achados = match tipo.trim().to_ascii_lowercase().as_str() {
            "ncm" => catalogo.anexos_por_ncm(&codigo, data),
            "nbs" => catalogo.anexos_por_nbs(&codigo, data),
            outro => {
                return Err(Falha::entrada(
                    "tipo",
                    format!("esperado 'ncm' ou 'nbs', recebido {outro:?}"),
                ));
            }
        };
        Ok(achados.into_iter().map(AnexoIbsCbs::from).collect())
    };
    Retorno(consultar())
}

/// Consulta um indicador de local de operação (`cIndOp`) na tabela embarcada.
///
/// Quando `data` (`AAAA-MM-DD`) é informada, confere também se o código está vigente.
///
/// @experimental
#[napi(ts_return_type = "IndicadorOperacaoIbsCbs")]
pub fn consultar_indicador_operacao(
    codigo: String,
    data: Option<String>,
) -> Retorno<IndicadorOperacaoIbsCbs> {
    let consultar = || {
        let catalogo = CatalogoTributario::embarcado();
        let ind = match data {
            Some(ref d) => {
                let data = parse_data("data", d)?;
                catalogo
                    .indicador_operacao_vigente(&codigo, data)
                    .map_err(falha_ibscbs)?
            }
            None => catalogo.indicador_operacao(&codigo).map_err(falha_ibscbs)?,
        };
        Ok(IndicadorOperacaoIbsCbs::from(ind))
    };
    Retorno(consultar())
}

/// Cliente mTLS para a API SVRS Conformidade Fácil (CFF) com cache diário (24h padrão).
///
/// @experimental
#[napi]
pub struct CffClient {
    inner: SefazCffClient,
}

#[napi]
impl CffClient {
    /// Cria um cliente CFF autenticado com certificado A1 (`.pfx`/`.p12`).
    ///
    /// @experimental
    #[napi(constructor)]
    pub fn new(
        env: Env,
        pfx_buffer: Buffer,
        passphrase: String,
        configuracao: Option<CffConfiguracao>,
    ) -> napi::Result<Self> {
        let mut cfg = CffClientConfig::default();
        if let Some(c) = configuracao {
            if let Some(dir) = c.cache_dir {
                cfg = cfg.cache_dir(dir);
            }
            if let Some(ttl) = c.ttl_segundos {
                cfg = cfg.ttl(Duration::from_secs(u64::from(ttl)));
            }
            if let Some(url) = c.base_url_override {
                cfg = cfg.base_url_override(url);
            }
            if let Some(ca) = c.ca_adicional_pem {
                cfg = cfg.ca_adicional_pem(ca);
            }
            if let Some(timeout) = c.timeout_segundos {
                cfg = cfg.timeout(Duration::from_secs(u64::from(timeout)));
            }
        }
        SefazCffClient::com_configuracao(&pfx_buffer, &passphrase, cfg)
            .map(|inner| Self { inner })
            .map_err(|e| falha_sefaz(e).para_js(env.raw()))
    }

    /// Consulta `GET /api/v1/consultas/classTrib`.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<CffResposta>")]
    pub async fn consultar_class_trib(
        &self,
        forcar_atualizacao: Option<bool>,
    ) -> Retorno<CffResposta> {
        Retorno(
            self.executar(CffEndpoint::ClassTrib, forcar_atualizacao)
                .await,
        )
    }

    /// Consulta `GET /api/v1/consultas/credPresumido`.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<CffResposta>")]
    pub async fn consultar_cred_presumido(
        &self,
        forcar_atualizacao: Option<bool>,
    ) -> Retorno<CffResposta> {
        Retorno(
            self.executar(CffEndpoint::CredPresumido, forcar_atualizacao)
                .await,
        )
    }

    /// Consulta `GET /api/v1/consultas/anexos`.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<CffResposta>")]
    pub async fn consultar_anexos(&self, forcar_atualizacao: Option<bool>) -> Retorno<CffResposta> {
        Retorno(self.executar(CffEndpoint::Anexos, forcar_atualizacao).await)
    }

    /// Consulta `GET /api/v1/consultas/indOper`.
    ///
    /// @experimental
    #[napi(ts_return_type = "Promise<CffResposta>")]
    pub async fn consultar_ind_oper(
        &self,
        forcar_atualizacao: Option<bool>,
    ) -> Retorno<CffResposta> {
        Retorno(
            self.executar(CffEndpoint::IndOper, forcar_atualizacao)
                .await,
        )
    }

    async fn executar(
        &self,
        endpoint: CffEndpoint,
        forcar_atualizacao: Option<bool>,
    ) -> Result<CffResposta, Falha> {
        let res = if forcar_atualizacao == Some(true) {
            self.inner.force_refresh(endpoint).await
        } else {
            self.inner.consultar(endpoint).await
        };
        let res = res.map_err(falha_sefaz)?;
        converter_resposta_cff(res)
    }
}

/// Aponta as regras da reforma que a NF-e ou a NFC-e não cumpre, sem alterar a nota.
///
/// Recebe a mesma entrada de `buildInvoice`, com `schemaVersion` `'pL010'`. Confere os
/// valores do IBS e da CBS, os totais e os campos novos. Uma lista vazia não garante a
/// autorização: há regras que a biblioteca não confere.
///
/// Com `valorTotal` igual a `true`, confere também `vItem` e `vNFTot`, cujas regras ainda
/// não estão em vigor e só `calculationMethod: 'rtcByDate'` cumpre.
///
/// @experimental
#[napi]
pub fn conferir_nfe(
    #[napi(ts_arg_type = "InvoiceBuildData")] config: Value,
    valor_total: Option<bool>,
) -> napi::Result<Vec<Divergencia>> {
    let nota: InvoiceBuildData =
        serde_json::from_value(config).map_err(|e| erro(format!("Invalid config: {e}")))?;
    let mut divergencias = conferir_valores(&nota).map_err(erro)?;
    divergencias.extend(conferir_campos_nfe(&nota).map_err(erro)?);
    if valor_total == Some(true) {
        divergencias.extend(conferir_valor_total_nfe(&nota).map_err(erro)?);
    }
    Ok(divergencias.into_iter().map(Into::into).collect())
}

/// Lê o XML de uma NFS-e nacional 1.02 devolvida e aponta as regras do IBS e da CBS que
/// ela não cumpre. Devolve `null` se a nota não tem IBS nem CBS.
///
/// **Não valida a assinatura** nem o esquema e não consulta o Sistema Nacional: uma lista
/// vazia não prova que a nota é verdadeira ou está ativa. Também não é uma conferência
/// fiscal completa.
///
/// @experimental
#[napi]
pub fn conferir_nfse(xml: String) -> napi::Result<Option<Vec<Divergencia>>> {
    let Some(nota) = ler_nfse(xml).map_err(erro)? else {
        return Ok(None);
    };
    let mut divergencias = conferir_dps(&nota.operacao);
    divergencias.extend(conferir_grupo(&nota.operacao, nota.ibs_cbs.as_ref()).map_err(erro)?);
    Ok(Some(divergencias.into_iter().map(Into::into).collect()))
}
