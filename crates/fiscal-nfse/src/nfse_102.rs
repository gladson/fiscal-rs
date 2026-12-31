//! NFS-e Nacional leiaute 1.02 (NT009).
//!
//! This module is additive: the 1.01 API remains in [`crate::types`] and its
//! builder keeps emitting `versao="1.01"`.  The types here follow the order
//! of `TCInfDPS` in the official `DPS_v1.02.xsd`, including `indDest` and
//! `dest` between `toma` and `interm`.

use fiscal_core::xml_utils::{TagContent, tag};
use serde::{Deserialize, Serialize};

use crate::evento_102::{chave_valida, motivo};

pub const VERSION: &str = "1.02";
pub const NAMESPACE: &str = "http://www.sped.fazenda.gov.br/nfse";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Documento {
    Cnpj(String),
    Cpf(String),
    Nif(String),
    NaoInformado(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpsBuildData {
    pub ide: IdeDps,
    pub prest: Prestador,
    pub toma: Option<Pessoa>,
    /// `indDest` is always present in 1.02, even when `dest` is omitted.
    pub ind_dest: String,
    pub dest: Option<Destinatario>,
    pub interm: Option<Pessoa>,
    pub serv: Servico,
    pub valores: Valores,
    pub ibscbs: Option<Ibscbs>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdeDps {
    pub tp_amb: String,
    pub dh_emi: fiscal_core::FiscalDateTime,
    #[serde(default = "default_ver_aplic")]
    pub ver_aplic: String,
    pub serie: String,
    pub n_dps: u64,
    pub d_compet: String,
    pub tp_emit: String,
    pub fin_nfse: String,
    pub c_loc_emi: String,
    pub c_motivo_emis_ti: Option<String>,
}
fn default_ver_aplic() -> String {
    "fiscalbr-1.02".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prestador {
    pub doc: Documento,
    pub im: Option<String>,
    pub x_nome: Option<String>,
    pub end: Option<Endereco>,
    pub fone: Option<String>,
    pub email: Option<String>,
    pub reg_trib: RegTrib,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegTrib {
    pub op_simp_nac: String,
    pub reg_ap_trib_sn: Option<String>,
    pub reg_esp_trib: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pessoa {
    pub doc: Documento,
    pub x_nome: Option<String>,
    pub end: Option<Endereco>,
    pub fone: Option<String>,
    pub email: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Destinatario {
    pub doc: Documento,
    pub x_nome: String,
    pub end: Option<Endereco>,
    pub fone: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Endereco {
    pub nacional: Option<EnderecoNacional>,
    pub exterior: Option<EnderecoExterior>,
    pub x_lgr: String,
    pub nro: String,
    pub x_cpl: Option<String>,
    pub x_bairro: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnderecoNacional {
    pub c_mun: String,
    pub cep: String,
}
/// Endereço no exterior (`TCEnderExt`). O leiaute exige os quatro campos.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnderecoExterior {
    /// Código ISO do país (`cPais`), com 2 letras.
    pub c_pais: String,
    /// Código postal no exterior (`cEndPost`). Obrigatório no leiaute.
    pub c_end: Option<String>,
    /// Cidade (`xCidade`).
    pub x_cidade: String,
    /// Estado, província ou região (`xEstProvReg`). Obrigatório no leiaute.
    pub x_est: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Servico {
    pub c_loc_prestacao: Option<String>,
    pub c_pais_prestacao: Option<String>,
    pub c_trib_nac: String,
    pub c_trib_mun: Option<String>,
    pub c_nbs: Option<String>,
    pub c_int_contrib: Option<String>,
    pub x_desc_serv: String,
    /// Grupo de informações relativas ao comércio exterior (`comExt`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub com_ext: Option<ComercioExterior>,
    /// Grupo de informações relativas à obra de construção civil (`obra`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obra: Option<Obra>,
    /// Grupo de informações relativas a atividade ou evento (`atvEvento`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub atv_evento: Option<AtividadeEvento>,
    /// Grupo de informações complementares do serviço (`infoCompl`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info_compl: Option<InfoComplementar>,
}

/// Comércio exterior (`serv/comExt`, `TCComExterior`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComercioExterior {
    /// Modo de prestação: `0` a `5`.
    pub md_prestacao: String,
    /// Vínculo entre as partes: `0` a `6` ou `9`.
    pub vinc_prest: String,
    /// Código da moeda (3 dígitos).
    pub tp_moeda: String,
    /// Número da fatura comercial.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n_fatura: Option<String>,
    /// Valor da fatura em moeda estrangeira (`TSDec15V2`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_fatura: Option<String>,
    /// Mecanismo de apoio/fomento ao comércio exterior pelo prestador (`00`..`08`).
    pub mec_af_comex_p: String,
    /// Mecanismo de apoio/fomento ao comércio exterior pelo tomador (`00`..`26`).
    pub mec_af_comex_t: String,
    /// Movimentação temporária de bens (`0`..`3`).
    pub mov_temp_bens: String,
    /// Número da DUIMP (15 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n_duimp: Option<String>,
    /// Número da DU-E (14 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n_due: Option<String>,
    /// Compartilhamento com o MDIC (`0` não, `1` sim).
    pub mdic: String,
    /// Número do contrato de câmbio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n_cont_cambio: Option<String>,
}

/// Endereço simples no exterior (`TCEnderExtSimples`), usado em obra e evento.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnderecoExteriorSimples {
    /// Código postal no exterior (`cEndPost`).
    pub c_end_post: String,
    /// Cidade (`xCidade`).
    pub x_cidade: String,
    /// Estado, província ou região (`xEstProvReg`).
    pub x_est_prov_reg: String,
}

/// Endereço de obra ou evento (`TCEnderObraEvento` / `TCEnderecoSimples`).
/// Informe `cep` ou `end_ext`, nunca os dois.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnderecoObraEvento {
    /// CEP no Brasil (8 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cep: Option<String>,
    /// Endereço simples no exterior (`endExt`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ext: Option<EnderecoExteriorSimples>,
    /// Logradouro (`xLgr`).
    pub x_lgr: String,
    /// Número (`nro`).
    pub nro: String,
    /// Complemento (`xCpl`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_cpl: Option<String>,
    /// Bairro (`xBairro`).
    pub x_bairro: String,
}

/// Obra de construção civil (`serv/obra`, `TCInfoObra`).
/// Informe exatamente uma identificação: `c_obra`, `c_cib` ou `end`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Obra {
    /// Inscrição imobiliária fiscal (`inscImobFisc`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insc_imob_fisc: Option<String>,
    /// Código da obra (`cObra`, 1 a 30 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_obra: Option<String>,
    /// Cadastro Imobiliário Brasileiro (`cCIB`, 8 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_cib: Option<String>,
    /// Endereço da obra (`end`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<EnderecoObraEvento>,
}

/// Atividade ou evento (`serv/atvEvento`, `TCAtvEvento`).
/// Informe exatamente um entre `id_atv_evt` ou `end`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtividadeEvento {
    /// Nome do evento (`xNome`).
    pub x_nome: String,
    /// Data de início (`dtIni`, `AAAA-MM-DD`).
    pub dt_ini: String,
    /// Data de término (`dtFim`, `AAAA-MM-DD`).
    pub dt_fim: String,
    /// Código IBGE do município do evento (`cMun`, 7 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_mun: Option<String>,
    /// Identificação do evento (`idAtvEvt`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_atv_evt: Option<String>,
    /// Endereço do evento (`end`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<EnderecoObraEvento>,
}

/// Informações complementares do serviço (`serv/infoCompl`, `TCInfoCompl`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InfoComplementar {
    /// Identificação de documento técnico / ART / RRT (`idDocTec`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_doc_tec: Option<String>,
    /// Documento de referência (`docRef`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_ref: Option<String>,
    /// Número do pedido (`xPed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_ped: Option<String>,
    /// Itens do pedido (`gItemPed/xItemPed`, até 99 ocorrências).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub g_item_ped: Vec<String>,
    /// Informações complementares livres (`xInfComp`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_inf_comp: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Valores {
    /// Valor recebido pelo intermediário (`vServPrest/vReceb`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_receb: Option<String>,
    pub v_serv: String,
    /// Descontos incondicionado e condicionado (`vDescCondIncond`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_desc_cond_incond: Option<Descontos>,
    /// Ajustes de base de cálculo (`vAjusteBC` — unifica deduções/reduções e
    /// reembolsos/repasses na NT 009 / leiaute 1.02).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_ajuste_bc: Option<AjusteBc>,
    pub trib: Option<Tributacao>,
}

/// Descontos (`valores/vDescCondIncond`, `TCVDescCondIncond`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Descontos {
    /// Valor do desconto incondicionado (`vDescIncond`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_desc_incond: Option<String>,
    /// Valor do desconto condicionado (`vDescCond`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_desc_cond: Option<String>,
}

/// Ajustes de base de cálculo (`valores/vAjusteBC`, `TCInfoAjusteBC`).
///
/// Na versão 1.02 (NT 009), este grupo substitui e unifica `vDedRed` e
/// `gReeRepRes` da versão 1.01.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AjusteBc {
    /// Percentual de ajuste na BC do ISSQN (`pAjusteBCISSQN`). Exclusivo com `v_ajuste_bc_issqn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p_ajuste_bc_issqn: Option<String>,
    /// Valor de ajuste na BC do ISSQN (`vAjusteBCISSQN`). Exclusivo com `p_ajuste_bc_issqn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_ajuste_bc_issqn: Option<String>,
    /// Documentos comprobatórios de deduções, reduções, reembolsos ou repasses (`documentos/docAjusteBC`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documentos: Vec<DocAjusteBc>,
    /// Ajuste na BC de IBS/CBS em comércio exterior (`vAjusteBCIBSCBSComExt`, permite valor negativo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_ajuste_bc_ibscbs_com_ext: Option<String>,
}

/// Documento comprobatório de ajuste de BC (`TCDocAjusteBC`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocAjusteBc {
    /// Tipo de ajuste (`tpAjusteBC`, ex.: `2`, `5`..`9`, `99`, `101`..`105`, `199`).
    pub tp_ajuste_bc: String,
    /// Descrição complementar quando `tp_ajuste_bc` for outros (`xTpAjusteBC`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_tp_ajuste_bc: Option<String>,
    /// Valor total do documento (`vTotDoc`).
    pub v_tot_doc: String,
    /// Valor do ajuste aplicado (`vAjusteAplic`).
    pub v_ajuste_aplic: String,
    /// Data de emissão do documento (`dtEmiDoc`, `AAAA-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dt_emi_doc: Option<String>,
    /// Data de competência do documento (`dtCompDoc`, `AAAA-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dt_comp_doc: Option<String>,
    /// Documento fiscal eletrônico nacional (`dFeNacional`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dfe_nacional: Option<DocDfeNacional>,
    /// Outro documento fiscal municipal/estadual (`docFiscalOutro`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_fiscal_outro: Option<DocFiscalOutro>,
    /// Documento não fiscal (`docOutro`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc_outro: Option<DocOutro>,
    /// Fornecedor do documento (`fornec`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fornec: Option<Pessoa>,
}

/// Documento fiscal eletrônico nacional referenciado (`TCRTCListaDocDFe`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocDfeNacional {
    /// Tipo de chave (`1` NFS-e, `2` NF-e, `3` CT-e, `9` Outro).
    pub tipo_chave_dfe: String,
    /// Descrição do tipo quando `tipo_chave_dfe` = `9`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_tipo_chave_dfe: Option<String>,
    /// Chave de acesso do DF-e (`chaveDFe`).
    pub chave_dfe: String,
}

/// Documento fiscal outro (`TCRTCListaDocFiscalOutro`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocFiscalOutro {
    /// Código IBGE do município emissor (7 dígitos).
    pub c_mun_doc_fiscal: String,
    /// Número do documento fiscal.
    pub n_doc_fiscal: String,
    /// Descrição do documento fiscal.
    pub x_doc_fiscal: String,
}

/// Documento não fiscal (`TCRTCListaDocOutro`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocOutro {
    /// Número do documento.
    pub n_doc: String,
    /// Descrição do documento.
    pub x_doc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tributacao {
    pub trib_mun: TribMun,
    pub trib_fed: Option<TribFed>,
    /// Mantido por retrocompatibilidade (usado quando `tot_trib` é `None`).
    #[serde(default = "default_ind_tot_trib")]
    pub ind_tot_trib: String,
    /// Grupo `totTrib` completo (`vTotTrib`, `pTotTrib`, `indTotTrib` ou `pTotTribSN`).
    /// Quando presente, tem precedência sobre `ind_tot_trib`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tot_trib: Option<TotTrib>,
}
fn default_ind_tot_trib() -> String {
    "0".into()
}

/// Escolha de totalização aproximada dos tributos (`TCTribTotal`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TotTrib {
    /// Valores monetários aproximados (`vTotTrib`).
    Valores {
        v_tot_trib_fed: String,
        v_tot_trib_est: String,
        v_tot_trib_mun: String,
    },
    /// Percentuais aproximados (`pTotTrib`).
    Percentuais {
        p_tot_trib_fed: String,
        p_tot_trib_est: String,
        p_tot_trib_mun: String,
    },
    /// Indicador de não informação (`indTotTrib`, apenas `"0"`).
    Indicador(String),
    /// Percentual aproximado para optante pelo Simples Nacional (`pTotTribSN`).
    SimplesNacional(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TribMun {
    pub trib_issqn: String,
    /// Código ISO do país de resultado do serviço (`cPaisResult`, 2 letras).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_pais_result: Option<String>,
    /// Tipo de imunidade do ISSQN (`tpImunidade`, `0`..`5`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tp_imunidade: Option<String>,
    /// Exigibilidade suspensa (`exigSusp`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exig_susp: Option<ExigibilidadeSuspensa>,
    /// Benefício municipal (`BM`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bm: Option<BeneficioMunicipal>,
    pub tp_ret_issqn: String,
    pub p_aliq: Option<String>,
}

/// Exigibilidade suspensa do ISSQN (`TCExigSuspensa`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExigibilidadeSuspensa {
    /// Opção de suspensão: `1` decisão judicial, `2` processo administrativo.
    pub tp_susp: String,
    /// Número do processo (30 dígitos).
    pub n_processo: String,
}

/// Benefício municipal sobre o ISSQN (`TCBeneficioMunicipal`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeneficioMunicipal {
    /// Identificador do benefício municipal (14 dígitos).
    pub n_bm: String,
    /// Valor de redução da BC pelo benefício (`vRedBCBM`). Exclusivo com `p_red_bc_bm`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_red_bc_bm: Option<String>,
    /// Percentual de redução da BC pelo benefício (`pRedBCBM`). Exclusivo com `v_red_bc_bm`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p_red_bc_bm: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TribFed {
    pub piscofins: Option<PisCofins>,
    pub v_ret_cp: Option<String>,
    pub v_ret_irrf: Option<String>,
    pub v_ret_csll: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PisCofins {
    pub cst: String,
    pub v_bc: Option<String>,
    pub p_aliq_pis: Option<String>,
    pub p_aliq_cofins: Option<String>,
    pub v_pis: Option<String>,
    pub v_cofins: Option<String>,
    pub tp_ret: Option<String>,
}

/// Declared IBS/CBS group.  Calculated values are intentionally not modeled:
/// this crate only serializes values supplied by the caller.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ibscbs {
    pub ind_final: Option<String>,
    pub c_ind_op: Option<String>,
    /// Tipo de operação com entes governamentais ou outros serviços (`tpOper`, `1`..`5`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tp_oper: Option<String>,
    /// Chaves de NFS-e referenciadas (`gRefNFSe/refNFSe`, até 99 chaves).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub g_ref_nfse: Vec<String>,
    /// Tipo de ente governamental (`tpEnteGov`, `1`..`4`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tp_ente_gov: Option<String>,
    /// Informações de operações com bens imóveis (`imovel`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imovel: Option<ImovelIbscbs>,
    pub cst: String,
    pub c_class_trib: String,
    pub g_ibscbs: Option<IbscbsSituacao>,
}

/// Informações de imóveis no grupo IBS/CBS (`TCRTCInfoImovel`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImovelIbscbs {
    /// Código IBGE do município do imóvel (7 dígitos).
    pub c_mun: String,
    /// Dados de locação de imóvel (`gLocacao`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub g_locacao: Option<LocacaoImovelIbscbs>,
    /// Unidades imobiliárias vinculadas (`gUnidImob`, até 99 ocorrências).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub g_unid_imob: Vec<UnidadeImobiliariaIbscbs>,
}

/// Locação de imóvel (`TCRTCLocacaoImovel`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocacaoImovelIbscbs {
    /// Percentual de copropriedade (`pCopropriedade`).
    pub p_copropriedade: String,
    /// Valor total da operação (`vTotOper`).
    pub v_tot_oper: String,
    /// Total de descontos incondicionados (`vDescIncondTot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_desc_incond_tot: Option<String>,
    /// Total de descontos condicionados (`vDescCondTot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_desc_cond_tot: Option<String>,
    /// Data de vencimento original (`dVencOrig`, `AAAA-MM-DD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d_venc_orig: Option<String>,
}

/// Unidade imobiliária (`TCRTCUnidadesImobiliarias`).
/// Informe exatamente um entre `c_cib` ou `end`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnidadeImobiliariaIbscbs {
    /// Inscrição imobiliária fiscal (`inscImobFisc`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insc_imob_fisc: Option<String>,
    /// Cadastro Imobiliário Brasileiro (`cCIB`, 8 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_cib: Option<String>,
    /// Endereço do imóvel (`end`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<EnderecoImovelIbscbs>,
}

/// Endereço do imóvel (`TCEnderImovel`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnderecoImovelIbscbs {
    /// CEP (8 dígitos).
    pub cep: String,
    /// Logradouro (`xLgr`).
    pub x_lgr: String,
    /// Número (`nro`).
    pub nro: String,
    /// Complemento (`xCpl`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_cpl: Option<String>,
    /// Bairro (`xBairro`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_bairro: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IbscbsSituacao {
    /// Crédito presumido (`gIBSCBS/cCredPres`).
    pub c_cred_pres: Option<String>,
    pub cst_reg: Option<String>,
    pub c_class_trib_reg: Option<String>,
    /// Percentuais de diferimento, in the XSD order UF/Mun/CBS.
    pub p_dif_uf: Option<String>,
    pub p_dif_mun: Option<String>,
    pub p_dif_cbs: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildError {
    pub field: &'static str,
    pub rule: &'static str,
    pub value: String,
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} ({})", self.field, self.rule, self.value)
    }
}
impl std::error::Error for BuildError {}

/// Nota que a DPS substitui (`subst`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Substituicao {
    /// Chave da NFS-e substituída.
    pub ch_substda: String,
    /// 01 e 02 saída e entrada no Simples Nacional, 03 e 04 inclusão e exclusão
    /// retroativa de imunidade ou isenção, 05 rejeição pelo tomador ou pelo
    /// intermediário, 99 outros.
    pub c_motivo: String,
    /// Descrição do motivo, de 15 a 255 caracteres. Obrigatória no motivo 99
    /// (erro E0078).
    pub x_motivo: Option<String>,
}

pub fn build_dps_xml(data: &DpsBuildData) -> Result<String, BuildError> {
    build(data, None)
}

/// Identificador da DPS (`infDPS@Id`), com 45 posições.
///
/// Guarde-o antes de enviar: é com ele que se consulta se a nota foi gerada.
pub fn id_dps(data: &DpsBuildData) -> Result<String, BuildError> {
    validate(data)?;
    Ok(build_id(&data.ide, &data.prest.doc))
}

/// Gera a DPS da nota que substitui outra.
///
/// Ao receber esta DPS, o Sistema Nacional gera a nova NFS-e e cancela a
/// substituída com o evento 105102. Não é preciso pedir o cancelamento.
pub fn build_dps_substituta_xml(
    data: &DpsBuildData,
    subst: &Substituicao,
) -> Result<String, BuildError> {
    if !chave_valida(&subst.ch_substda) {
        return Err(BuildError {
            field: "subst.ch_substda",
            rule: "padrão TSChaveNFSe",
            value: subst.ch_substda.clone(),
        });
    }
    let mut campos = vec![text("chSubstda", &subst.ch_substda)];
    campos.extend(motivo(
        &subst.c_motivo,
        &["01", "02", "03", "04", "05", "99"],
        "99",
        subst.x_motivo.as_deref(),
    )?);
    build(data, Some(tag("subst", &[], TagContent::Children(campos))))
}

fn build(data: &DpsBuildData, subst: Option<String>) -> Result<String, BuildError> {
    validate(data)?;
    let mut c = vec![
        text("tpAmb", &data.ide.tp_amb),
        text("dhEmi", &format_xsd_datetime(data.ide.dh_emi)),
        text("verAplic", &data.ide.ver_aplic),
        text("serie", &data.ide.serie),
        text("nDPS", &data.ide.n_dps.to_string()),
        text("dCompet", &data.ide.d_compet),
        text("tpEmit", &data.ide.tp_emit),
    ];
    if let Some(v) = &data.ide.c_motivo_emis_ti {
        c.push(text("cMotivoEmisTI", v));
    }
    c.push(text("finNFSe", &data.ide.fin_nfse));
    c.push(text("cLocEmi", &data.ide.c_loc_emi));
    c.extend(subst);
    c.push(build_prest(&data.prest));
    if let Some(v) = &data.toma {
        c.push(build_pessoa("toma", v));
    }
    c.push(text("indDest", &data.ind_dest));
    if let Some(v) = &data.dest {
        c.push(build_dest(v));
    }
    if let Some(v) = &data.interm {
        c.push(build_pessoa("interm", v));
    }
    c.push(build_serv(&data.serv));
    c.push(build_valores(&data.valores));
    if let Some(v) = &data.ibscbs {
        c.push(build_ibscbs(v));
    }
    let id = build_id(&data.ide, &data.prest.doc);
    let inf = tag("infDPS", &[("Id", &id)], TagContent::Children(c));
    Ok(tag(
        "DPS",
        &[("xmlns", NAMESPACE), ("versao", VERSION)],
        TagContent::Children(vec![inf]),
    ))
}

/// Validate the structural constraints that can be checked before XML
/// generation. XSD validation remains the authority for the complete layout.
pub fn validate(data: &DpsBuildData) -> Result<(), BuildError> {
    let enum_check = |field: &'static str, value: &str, allowed: &[&str]| {
        if allowed.contains(&value) {
            Ok(())
        } else {
            Err(BuildError {
                field,
                rule: "enum XSD",
                value: value.into(),
            })
        }
    };
    enum_check("tp_amb", &data.ide.tp_amb, &["1", "2"])?;
    enum_check("tp_emit", &data.ide.tp_emit, &["1", "2", "3"])?;
    enum_check("fin_nfse", &data.ide.fin_nfse, &["0"])?;
    enum_check("ind_dest", &data.ind_dest, &["0", "1"])?;
    let dh_emi = format_xsd_datetime(data.ide.dh_emi);
    if !valid_xsd_datetime(&dh_emi) {
        return Err(BuildError {
            field: "dh_emi",
            rule: "TSDateTimeUTC",
            value: dh_emi,
        });
    }
    if data.ide.d_compet.len() != 10
        || !data.ide.d_compet.starts_with("20")
        || data.ide.d_compet.as_bytes().get(4) != Some(&b'-')
        || data.ide.d_compet.as_bytes().get(7) != Some(&b'-')
    {
        return Err(BuildError {
            field: "d_compet",
            rule: "data AAAA-MM-DD",
            value: data.ide.d_compet.clone(),
        });
    }
    if data
        .ide
        .d_compet
        .parse::<fiscal_core::FiscalDate>()
        .is_err()
    {
        return Err(BuildError {
            field: "d_compet",
            rule: "data civil válida no calendário gregoriano",
            value: data.ide.d_compet.clone(),
        });
    }
    if data.ide.ver_aplic.is_empty() || data.ide.ver_aplic.len() > 20 {
        return Err(BuildError {
            field: "ver_aplic",
            rule: "1 a 20 caracteres",
            value: data.ide.ver_aplic.clone(),
        });
    }
    let n_dps = data.ide.n_dps.to_string();
    if n_dps.is_empty() || n_dps.len() > 15 || n_dps.starts_with('0') {
        return Err(BuildError {
            field: "n_dps",
            rule: "padrão TSNumDPS [1-9][0-9]{0,14}",
            value: n_dps,
        });
    }
    let serie_ok = (1..=4).contains(&data.ide.serie.len())
        || (data.ide.serie.len() == 5 && data.ide.serie.as_bytes()[0] <= b'8');
    if !data.ide.serie.chars().all(|c| c.is_ascii_digit()) || !serie_ok {
        return Err(BuildError {
            field: "serie",
            rule: "padrão TSSerieDPS",
            value: data.ide.serie.clone(),
        });
    }
    if data.ide.c_loc_emi.len() != 7 || !data.ide.c_loc_emi.chars().all(|c| c.is_ascii_digit()) {
        return Err(BuildError {
            field: "c_loc_emi",
            rule: "código IBGE de 7 dígitos",
            value: data.ide.c_loc_emi.clone(),
        });
    }
    let id = build_id(&data.ide, &data.prest.doc);
    if !valid_id_dps(&id) {
        return Err(BuildError {
            field: "infDPS@Id",
            rule: "DPS + 42 dígitos",
            value: id,
        });
    }
    validate_doc("prest.doc", &data.prest.doc)?;
    if data.prest.x_nome.as_deref().is_some_and(str::is_empty) || data.serv.x_desc_serv.is_empty() {
        return Err(BuildError {
            field: "descricao",
            rule: "não vazio",
            value: "".into(),
        });
    }
    validate_decimal("valores.v_serv", &data.valores.v_serv, 15)?;
    if let Some(v) = &data.valores.v_receb {
        validate_decimal("valores.v_receb", v, 15)?;
    }
    if let Some(d) = &data.valores.v_desc_cond_incond {
        if let Some(v) = &d.v_desc_incond {
            validate_decimal("valores.v_desc_cond_incond.v_desc_incond", v, 15)?;
        }
        if let Some(v) = &d.v_desc_cond {
            validate_decimal("valores.v_desc_cond_incond.v_desc_cond", v, 15)?;
        }
    }
    if let Some(a) = &data.valores.v_ajuste_bc {
        validate_ajuste_bc(a)?;
    }
    if let Some(t) = &data.valores.trib {
        validate_tributacao(t)?;
    }
    if let Some(ce) = &data.serv.com_ext {
        validate_com_ext(ce)?;
    }
    if let Some(obra) = &data.serv.obra {
        validate_obra(obra)?;
    }
    if let Some(ev) = &data.serv.atv_evento {
        validate_atv_evento(ev)?;
    }
    if let Some(ic) = &data.serv.info_compl
        && ic.g_item_ped.len() > 99
    {
        return Err(BuildError {
            field: "serv.info_compl.g_item_ped",
            rule: "máximo de 99 itens",
            value: ic.g_item_ped.len().to_string(),
        });
    }
    if data.serv.c_loc_prestacao.is_some() == data.serv.c_pais_prestacao.is_some() {
        return Err(BuildError {
            field: "serv.loc_prest",
            rule: "choice exclusiva cLocPrestacao/cPaisPrestacao",
            value: "escolha ausente ou duplicada".into(),
        });
    }
    if let Some(v) = &data.serv.c_loc_prestacao {
        validate_fixed_digits("serv.c_loc_prestacao", v, 7)?;
    }
    if let Some(v) = &data.serv.c_pais_prestacao
        && (v.len() != 2 || !v.chars().all(|c| c.is_ascii_uppercase()))
    {
        return Err(BuildError {
            field: "serv.c_pais_prestacao",
            rule: "TSCodPaisISO [A-Z]{2}",
            value: v.clone(),
        });
    }
    for (field, end) in [
        ("prest.end", data.prest.end.as_ref()),
        ("toma.end", data.toma.as_ref().and_then(|p| p.end.as_ref())),
        ("dest.end", data.dest.as_ref().and_then(|p| p.end.as_ref())),
        (
            "interm.end",
            data.interm.as_ref().and_then(|p| p.end.as_ref()),
        ),
    ] {
        if let Some(e) = end {
            validate_end(field, e)?;
        }
    }
    if let Some(i) = &data.ibscbs {
        validate_ibscbs(i)?;
    }
    Ok(())
}

fn validate_date(field: &'static str, value: &str) -> Result<(), BuildError> {
    if value.len() != 10
        || !value.starts_with("20")
        || value.as_bytes().get(4) != Some(&b'-')
        || value.as_bytes().get(7) != Some(&b'-')
        || value.parse::<fiscal_core::FiscalDate>().is_err()
    {
        return Err(BuildError {
            field,
            rule: "data AAAA-MM-DD válida",
            value: value.into(),
        });
    }
    Ok(())
}

fn validate_decimal_neg(
    field: &'static str,
    value: &str,
    integer: usize,
) -> Result<(), BuildError> {
    let abs = value.strip_prefix('-').unwrap_or(value);
    validate_decimal(field, abs, integer)
}

fn validate_end_obra_evento(
    field: &'static str,
    end: &EnderecoObraEvento,
) -> Result<(), BuildError> {
    if end.cep.is_some() == end.end_ext.is_some() {
        return Err(BuildError {
            field,
            rule: "choice exclusiva CEP/endExt",
            value: "escolha ausente ou duplicada".into(),
        });
    }
    if let Some(cep) = &end.cep {
        validate_fixed_digits(field, cep, 8)?;
    }
    Ok(())
}

fn validate_com_ext(ce: &ComercioExterior) -> Result<(), BuildError> {
    if !["0", "1", "2", "3", "4", "5"].contains(&ce.md_prestacao.as_str()) {
        return Err(BuildError {
            field: "serv.com_ext.md_prestacao",
            rule: "enum XSD",
            value: ce.md_prestacao.clone(),
        });
    }
    if !["0", "1", "2", "3", "4", "5", "6", "9"].contains(&ce.vinc_prest.as_str()) {
        return Err(BuildError {
            field: "serv.com_ext.vinc_prest",
            rule: "enum XSD",
            value: ce.vinc_prest.clone(),
        });
    }
    validate_fixed_digits("serv.com_ext.tp_moeda", &ce.tp_moeda, 3)?;
    if let Some(v) = &ce.n_fatura
        && (v.is_empty() || v.len() > 20 || !v.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(BuildError {
            field: "serv.com_ext.n_fatura",
            rule: "padrão [0-9]{1,20}",
            value: v.clone(),
        });
    }
    if let Some(v) = &ce.v_fatura {
        validate_decimal("serv.com_ext.v_fatura", v, 15)?;
    }
    if !["0", "1", "2", "3"].contains(&ce.mov_temp_bens.as_str()) {
        return Err(BuildError {
            field: "serv.com_ext.mov_temp_bens",
            rule: "enum XSD",
            value: ce.mov_temp_bens.clone(),
        });
    }
    if !["0", "1"].contains(&ce.mdic.as_str()) {
        return Err(BuildError {
            field: "serv.com_ext.mdic",
            rule: "enum XSD",
            value: ce.mdic.clone(),
        });
    }
    if let Some(v) = &ce.n_duimp
        && v.len() != 15
    {
        return Err(BuildError {
            field: "serv.com_ext.n_duimp",
            rule: "15 caracteres",
            value: v.clone(),
        });
    }
    if let Some(v) = &ce.n_due
        && v.len() != 14
    {
        return Err(BuildError {
            field: "serv.com_ext.n_due",
            rule: "14 caracteres",
            value: v.clone(),
        });
    }
    Ok(())
}

fn validate_obra(obra: &Obra) -> Result<(), BuildError> {
    let count = usize::from(obra.c_obra.is_some())
        + usize::from(obra.c_cib.is_some())
        + usize::from(obra.end.is_some());
    if count != 1 {
        return Err(BuildError {
            field: "serv.obra",
            rule: "choice exclusiva cObra/cCIB/end",
            value: format!("{count} escolhas"),
        });
    }
    if let Some(cib) = &obra.c_cib
        && cib.len() != 8
    {
        return Err(BuildError {
            field: "serv.obra.c_cib",
            rule: "8 caracteres",
            value: cib.clone(),
        });
    }
    if let Some(end) = &obra.end {
        validate_end_obra_evento("serv.obra.end", end)?;
    }
    Ok(())
}

fn validate_atv_evento(ev: &AtividadeEvento) -> Result<(), BuildError> {
    validate_date("serv.atv_evento.dt_ini", &ev.dt_ini)?;
    validate_date("serv.atv_evento.dt_fim", &ev.dt_fim)?;
    if let Some(c_mun) = &ev.c_mun {
        validate_fixed_digits("serv.atv_evento.c_mun", c_mun, 7)?;
    }
    if ev.id_atv_evt.is_some() == ev.end.is_some() {
        return Err(BuildError {
            field: "serv.atv_evento",
            rule: "choice exclusiva idAtvEvt/end",
            value: "escolha ausente ou duplicada".into(),
        });
    }
    if let Some(end) = &ev.end {
        validate_end_obra_evento("serv.atv_evento.end", end)?;
    }
    Ok(())
}

fn validate_ajuste_bc(a: &AjusteBc) -> Result<(), BuildError> {
    if a.p_ajuste_bc_issqn.is_some() && a.v_ajuste_bc_issqn.is_some() {
        return Err(BuildError {
            field: "valores.v_ajuste_bc",
            rule: "choice exclusiva pAjusteBCISSQN/vAjusteBCISSQN",
            value: "duas escolhas".into(),
        });
    }
    if let Some(p) = &a.p_ajuste_bc_issqn {
        validate_decimal("valores.v_ajuste_bc.p_ajuste_bc_issqn", p, 3)?;
    }
    if let Some(v) = &a.v_ajuste_bc_issqn {
        validate_decimal("valores.v_ajuste_bc.v_ajuste_bc_issqn", v, 15)?;
    }
    if let Some(v) = &a.v_ajuste_bc_ibscbs_com_ext {
        validate_decimal_neg("valores.v_ajuste_bc.v_ajuste_bc_ibscbs_com_ext", v, 15)?;
    }
    if a.documentos.len() > 1000 {
        return Err(BuildError {
            field: "valores.v_ajuste_bc.documentos",
            rule: "máximo de 1000 documentos",
            value: a.documentos.len().to_string(),
        });
    }
    for doc in &a.documentos {
        validate_decimal(
            "valores.v_ajuste_bc.documentos.v_tot_doc",
            &doc.v_tot_doc,
            15,
        )?;
        validate_decimal(
            "valores.v_ajuste_bc.documentos.v_ajuste_aplic",
            &doc.v_ajuste_aplic,
            15,
        )?;
        if let Some(d) = &doc.dt_emi_doc {
            validate_date("valores.v_ajuste_bc.documentos.dt_emi_doc", d)?;
        }
        if let Some(d) = &doc.dt_comp_doc {
            validate_date("valores.v_ajuste_bc.documentos.dt_comp_doc", d)?;
        }
        let choices = usize::from(doc.dfe_nacional.is_some())
            + usize::from(doc.doc_fiscal_outro.is_some())
            + usize::from(doc.doc_outro.is_some());
        if choices != 1 {
            return Err(BuildError {
                field: "valores.v_ajuste_bc.documentos",
                rule: "choice exclusiva dFeNacional/docFiscalOutro/docOutro",
                value: format!("{choices} escolhas"),
            });
        }
        if let Some(dfe) = &doc.dfe_nacional
            && !["1", "2", "3", "9"].contains(&dfe.tipo_chave_dfe.as_str())
        {
            return Err(BuildError {
                field: "valores.v_ajuste_bc.documentos.dfe_nacional.tipo_chave_dfe",
                rule: "enum XSD",
                value: dfe.tipo_chave_dfe.clone(),
            });
        }
        if let Some(df) = &doc.doc_fiscal_outro {
            validate_fixed_digits(
                "valores.v_ajuste_bc.documentos.doc_fiscal_outro.c_mun_doc_fiscal",
                &df.c_mun_doc_fiscal,
                7,
            )?;
        }
        if let Some(f) = &doc.fornec {
            validate_doc("valores.v_ajuste_bc.documentos.fornec.doc", &f.doc)?;
        }
    }
    Ok(())
}

fn validate_tributacao(t: &Tributacao) -> Result<(), BuildError> {
    if let Some(p) = &t.trib_mun.p_aliq {
        validate_decimal("valores.trib.trib_mun.p_aliq", p, 3)?;
    }
    if let Some(v) = &t.trib_mun.c_pais_result
        && (v.len() != 2 || !v.chars().all(|c| c.is_ascii_uppercase()))
    {
        return Err(BuildError {
            field: "valores.trib.trib_mun.c_pais_result",
            rule: "TSCodPaisISO [A-Z]{2}",
            value: v.clone(),
        });
    }
    if let Some(v) = &t.trib_mun.tp_imunidade
        && !["0", "1", "2", "3", "4", "5"].contains(&v.as_str())
    {
        return Err(BuildError {
            field: "valores.trib.trib_mun.tp_imunidade",
            rule: "enum XSD",
            value: v.clone(),
        });
    }
    if let Some(ex) = &t.trib_mun.exig_susp {
        if !["1", "2"].contains(&ex.tp_susp.as_str()) {
            return Err(BuildError {
                field: "valores.trib.trib_mun.exig_susp.tp_susp",
                rule: "enum XSD",
                value: ex.tp_susp.clone(),
            });
        }
        validate_fixed_digits(
            "valores.trib.trib_mun.exig_susp.n_processo",
            &ex.n_processo,
            30,
        )?;
    }
    if let Some(bm) = &t.trib_mun.bm {
        validate_fixed_digits("valores.trib.trib_mun.bm.n_bm", &bm.n_bm, 14)?;
        if bm.v_red_bc_bm.is_some() && bm.p_red_bc_bm.is_some() {
            return Err(BuildError {
                field: "valores.trib.trib_mun.bm",
                rule: "choice exclusiva vRedBCBM/pRedBCBM",
                value: "duas escolhas".into(),
            });
        }
        if let Some(v) = &bm.v_red_bc_bm {
            validate_decimal("valores.trib.trib_mun.bm.v_red_bc_bm", v, 15)?;
        }
        if let Some(p) = &bm.p_red_bc_bm {
            validate_decimal("valores.trib.trib_mun.bm.p_red_bc_bm", p, 3)?;
        }
    }
    if let Some(tot) = &t.tot_trib {
        match tot {
            TotTrib::Valores {
                v_tot_trib_fed,
                v_tot_trib_est,
                v_tot_trib_mun,
            } => {
                validate_decimal("valores.trib.tot_trib.v_tot_trib_fed", v_tot_trib_fed, 15)?;
                validate_decimal("valores.trib.tot_trib.v_tot_trib_est", v_tot_trib_est, 15)?;
                validate_decimal("valores.trib.tot_trib.v_tot_trib_mun", v_tot_trib_mun, 15)?;
            }
            TotTrib::Percentuais {
                p_tot_trib_fed,
                p_tot_trib_est,
                p_tot_trib_mun,
            } => {
                validate_decimal("valores.trib.tot_trib.p_tot_trib_fed", p_tot_trib_fed, 3)?;
                validate_decimal("valores.trib.tot_trib.p_tot_trib_est", p_tot_trib_est, 3)?;
                validate_decimal("valores.trib.tot_trib.p_tot_trib_mun", p_tot_trib_mun, 3)?;
            }
            TotTrib::Indicador(v) if v != "0" => {
                return Err(BuildError {
                    field: "valores.trib.tot_trib.ind_tot_trib",
                    rule: "enum XSD (0)",
                    value: v.clone(),
                });
            }
            TotTrib::Indicador(_) => {}
            TotTrib::SimplesNacional(p) => {
                validate_decimal("valores.trib.tot_trib.p_tot_trib_sn", p, 2)?;
            }
        }
    }
    Ok(())
}

fn validate_fixed_digits(field: &'static str, value: &str, width: usize) -> Result<(), BuildError> {
    if value.len() == width && value.chars().all(|c| c.is_ascii_digit()) {
        Ok(())
    } else {
        Err(BuildError {
            field,
            rule: "largura/padrão numérico XSD",
            value: value.into(),
        })
    }
}

pub(crate) fn valid_xsd_datetime(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 25
        || !value.starts_with("20")
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || !matches!(bytes[19], b'+' | b'-')
        || bytes[22] != b':'
        || bytes[23] != b'0'
        || bytes[24] != b'0'
    {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
    digits(0..4)
        && digits(5..7)
        && digits(8..10)
        && digits(11..13)
        && digits(14..16)
        && digits(17..19)
        && digits(20..22)
        && (bytes[11] < b'2' || (bytes[11] == b'2' && bytes[12] <= b'3'))
        && bytes[14] <= b'5'
        && bytes[17] <= b'5'
        && ((bytes[19] == b'+' && bytes[20] == b'0' && bytes[21] <= b'9')
            || (bytes[19] == b'+' && bytes[20] == b'1' && bytes[21] <= b'2')
            || (bytes[19] == b'-' && bytes[20] == b'0' && bytes[21] <= b'9')
            || (bytes[19] == b'-' && bytes[20] == b'1' && bytes[21] <= b'1'))
}

pub(crate) fn format_xsd_datetime(value: fiscal_core::FiscalDateTime) -> String {
    let seconds = value.offset().seconds();
    let (sign, absolute) = if seconds < 0 {
        ('-', seconds.unsigned_abs())
    } else {
        ('+', seconds as u32)
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}",
        value.year(),
        value.month(),
        value.day(),
        value.hour(),
        value.minute(),
        value.second(),
        absolute / 3600,
        (absolute / 60) % 60,
    )
}

pub(crate) fn validate_doc(field: &'static str, doc: &Documento) -> Result<(), BuildError> {
    let valid = match doc {
        Documento::Cnpj(v) => {
            v.len() == 14
                && v.chars()
                    .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
        }
        Documento::Cpf(v) => v.len() == 11 && v.chars().all(|c| c.is_ascii_digit()),
        Documento::Nif(v) => (1..=40).contains(&v.len()),
        Documento::NaoInformado(v) => matches!(v.as_str(), "0" | "1" | "2"),
    };
    let value = doc_value(doc);
    if !valid {
        return Err(BuildError {
            field,
            rule: "documento conforme choice/pattern XSD",
            value: value.into(),
        });
    }
    Ok(())
}
pub(crate) fn valid_id_dps(id: &str) -> bool {
    if id.len() != 45 || !id.starts_with("DPS") {
        return false;
    }
    let bytes = id.as_bytes();
    let mun = &bytes[3..10];
    let kind = bytes[10];
    let inscription = &bytes[11..25];
    let tail = &bytes[25..];
    mun.iter().all(u8::is_ascii_digit)
        && ((kind == b'1' && inscription.iter().all(u8::is_ascii_digit))
            || (kind == b'2'
                && inscription
                    .iter()
                    .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())))
        && tail.iter().all(u8::is_ascii_digit)
}
fn validate_end(field: &'static str, end: &Endereco) -> Result<(), BuildError> {
    match (&end.nacional, &end.exterior) {
        (Some(_), Some(_)) => Err(BuildError {
            field,
            rule: "choice exclusiva endNac/endExt",
            value: "duas escolhas".into(),
        }),
        (None, None) => Err(BuildError {
            field,
            rule: "choice endNac/endExt required",
            value: "nenhum endereço escolhido".into(),
        }),
        (Some(n), None)
            if n.c_mun.len() != 7
                || !n.c_mun.chars().all(|c| c.is_ascii_digit())
                || n.cep.len() != 8
                || !n.cep.chars().all(|c| c.is_ascii_digit()) =>
        {
            Err(BuildError {
                field,
                rule: "endNac exige cMun/CEP",
                value: "endereço nacional incompleto".into(),
            })
        }
        (None, Some(x))
            if [
                Some(&x.c_pais),
                x.c_end.as_ref(),
                Some(&x.x_cidade),
                x.x_est.as_ref(),
            ]
            .iter()
            .any(|campo| campo.is_none_or(|v| v.is_empty())) =>
        {
            Err(BuildError {
                field,
                rule: "endExt exige cPais/cEndPost/xCidade/xEstProvReg",
                value: "endereço exterior incompleto".into(),
            })
        }
        _ => Ok(()),
    }
}

fn validate_decimal(field: &'static str, value: &str, integer: usize) -> Result<(), BuildError> {
    // Mesmo padrão dos tipos `TSDec*V2`: parte inteira sem zero à esquerda (o zero
    // sozinho vale) e, se houver ponto, exatamente duas casas.
    let (whole, fraction) = match value.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (value, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let valid = !whole.is_empty()
        && whole.len() <= integer
        && digits(whole)
        && (whole == "0" || !whole.starts_with('0'))
        && fraction.is_none_or(|f| f.len() == 2 && digits(f));
    if valid {
        Ok(())
    } else {
        Err(BuildError {
            field,
            rule: "decimal do XSD",
            value: value.into(),
        })
    }
}

fn validate_ibscbs(i: &Ibscbs) -> Result<(), BuildError> {
    if i.cst.len() != 3 || !i.cst.chars().all(|c| c.is_ascii_digit()) {
        return Err(BuildError {
            field: "ibscbs.cst",
            rule: "3 dígitos",
            value: i.cst.clone(),
        });
    }
    if i.c_class_trib.len() != 6 || !i.c_class_trib.chars().all(|c| c.is_ascii_digit()) {
        return Err(BuildError {
            field: "ibscbs.c_class_trib",
            rule: "6 dígitos",
            value: i.c_class_trib.clone(),
        });
    }
    if let Some(v) = &i.ind_final
        && !["0", "1"].contains(&v.as_str())
    {
        return Err(BuildError {
            field: "ibscbs.ind_final",
            rule: "enum XSD",
            value: v.clone(),
        });
    }
    if let Some(v) = &i.c_ind_op
        && (v.len() != 6 || !v.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(BuildError {
            field: "ibscbs.c_ind_op",
            rule: "6 dígitos",
            value: v.clone(),
        });
    }
    if let Some(v) = &i.tp_oper
        && !["1", "2", "3", "4", "5"].contains(&v.as_str())
    {
        return Err(BuildError {
            field: "ibscbs.tp_oper",
            rule: "enum XSD",
            value: v.clone(),
        });
    }
    if i.g_ref_nfse.len() > 99 {
        return Err(BuildError {
            field: "ibscbs.g_ref_nfse",
            rule: "máximo de 99 chaves",
            value: i.g_ref_nfse.len().to_string(),
        });
    }
    for chave in &i.g_ref_nfse {
        if !chave_valida(chave) {
            return Err(BuildError {
                field: "ibscbs.g_ref_nfse",
                rule: "padrão TSChaveNFSe",
                value: chave.clone(),
            });
        }
    }
    if let Some(v) = &i.tp_ente_gov
        && !["1", "2", "3", "4"].contains(&v.as_str())
    {
        return Err(BuildError {
            field: "ibscbs.tp_ente_gov",
            rule: "enum XSD",
            value: v.clone(),
        });
    }
    if let Some(imovel) = &i.imovel {
        validate_fixed_digits("ibscbs.imovel.c_mun", &imovel.c_mun, 7)?;
        if let Some(loc) = &imovel.g_locacao {
            validate_decimal(
                "ibscbs.imovel.g_locacao.p_copropriedade",
                &loc.p_copropriedade,
                3,
            )?;
            validate_decimal("ibscbs.imovel.g_locacao.v_tot_oper", &loc.v_tot_oper, 15)?;
            if let Some(v) = &loc.v_desc_incond_tot {
                validate_decimal("ibscbs.imovel.g_locacao.v_desc_incond_tot", v, 15)?;
            }
            if let Some(v) = &loc.v_desc_cond_tot {
                validate_decimal("ibscbs.imovel.g_locacao.v_desc_cond_tot", v, 15)?;
            }
            if let Some(d) = &loc.d_venc_orig {
                validate_date("ibscbs.imovel.g_locacao.d_venc_orig", d)?;
            }
        }
        if imovel.g_unid_imob.len() > 99 {
            return Err(BuildError {
                field: "ibscbs.imovel.g_unid_imob",
                rule: "máximo de 99 unidades",
                value: imovel.g_unid_imob.len().to_string(),
            });
        }
        for u in &imovel.g_unid_imob {
            if u.c_cib.is_some() == u.end.is_some() {
                return Err(BuildError {
                    field: "ibscbs.imovel.g_unid_imob",
                    rule: "choice exclusiva cCIB/end",
                    value: "escolha ausente ou duplicada".into(),
                });
            }
            if let Some(cib) = &u.c_cib
                && cib.len() != 8
            {
                return Err(BuildError {
                    field: "ibscbs.imovel.g_unid_imob.c_cib",
                    rule: "8 caracteres",
                    value: cib.clone(),
                });
            }
            if let Some(end) = &u.end {
                validate_fixed_digits("ibscbs.imovel.g_unid_imob.end.cep", &end.cep, 8)?;
            }
        }
    }
    if let Some(g) = &i.g_ibscbs {
        if let Some(v) = &g.c_cred_pres
            && (v.len() != 2 || !v.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(BuildError {
                field: "ibscbs.g_ibscbs.c_cred_pres",
                rule: "padrão [0-9]{2}",
                value: v.clone(),
            });
        }
        if g.cst_reg.is_some() != g.c_class_trib_reg.is_some() {
            return Err(BuildError {
                field: "ibscbs.g_ibscbs",
                rule: "CSTReg e cClassTribReg juntos",
                value: "grupo incompleto".into(),
            });
        }
        if let Some(v) = &g.cst_reg
            && (v.len() != 3 || !v.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(BuildError {
                field: "ibscbs.g_ibscbs.cst_reg",
                rule: "padrão [0-9]{3}",
                value: v.clone(),
            });
        }
        if let Some(v) = &g.c_class_trib_reg
            && (v.len() != 6 || !v.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(BuildError {
                field: "ibscbs.g_ibscbs.c_class_trib_reg",
                rule: "padrão [0-9]{6}",
                value: v.clone(),
            });
        }
        let dif = [
            g.p_dif_uf.as_ref(),
            g.p_dif_mun.as_ref(),
            g.p_dif_cbs.as_ref(),
        ];
        if dif.iter().any(Option::is_some) && dif.iter().any(Option::is_none) {
            return Err(BuildError {
                field: "ibscbs.g_ibscbs",
                rule: "pDifUF/pDifMun/pDifCBS juntos",
                value: "grupo incompleto".into(),
            });
        }
        for (field, value) in [
            ("p_dif_uf", &g.p_dif_uf),
            ("p_dif_mun", &g.p_dif_mun),
            ("p_dif_cbs", &g.p_dif_cbs),
        ] {
            if let Some(v) = value {
                validate_decimal(field, v, 3)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn text(name: &str, value: &str) -> String {
    tag(name, &[], TagContent::Text(value))
}
fn build_id(ide: &IdeDps, doc: &Documento) -> String {
    let (t, n) = match doc {
        Documento::Cpf(v) => ("1", v.as_str()),
        _ => ("2", doc_value(doc)),
    };
    format!(
        "DPS{:0>7}{t}{:0>14}{:0>5}{:0>15}",
        ide.c_loc_emi, n, ide.serie, ide.n_dps
    )
}
fn doc_value(d: &Documento) -> &str {
    match d {
        Documento::Cnpj(v) | Documento::Cpf(v) | Documento::Nif(v) | Documento::NaoInformado(v) => {
            v
        }
    }
}
fn build_doc(d: &Documento) -> String {
    let n = match d {
        Documento::Cnpj(_) => "CNPJ",
        Documento::Cpf(_) => "CPF",
        Documento::Nif(_) => "NIF",
        Documento::NaoInformado(_) => "cNaoNIF",
    };
    text(n, doc_value(d))
}
fn build_end(e: &Endereco) -> String {
    let country = if let Some(n) = &e.nacional {
        tag(
            "endNac",
            &[],
            TagContent::Children(vec![text("cMun", &n.c_mun), text("CEP", &n.cep)]),
        )
    } else if let Some(x) = &e.exterior {
        let mut c = vec![text("cPais", &x.c_pais)];
        if let Some(v) = &x.c_end {
            c.push(text("cEndPost", v));
        }
        c.push(text("xCidade", &x.x_cidade));
        if let Some(v) = &x.x_est {
            c.push(text("xEstProvReg", v));
        }
        tag("endExt", &[], TagContent::Children(c))
    } else {
        tag("endNac", &[], TagContent::Children(vec![]))
    };
    let mut c = vec![country, text("xLgr", &e.x_lgr), text("nro", &e.nro)];
    if let Some(v) = &e.x_cpl {
        c.push(text("xCpl", v));
    }
    c.push(text("xBairro", &e.x_bairro));
    tag("end", &[], TagContent::Children(c))
}
fn build_prest(p: &Prestador) -> String {
    let mut c = vec![build_doc(&p.doc)];
    if let Some(v) = &p.im {
        c.push(text("IM", v));
    }
    if let Some(v) = &p.x_nome {
        c.push(text("xNome", v));
    }
    if let Some(v) = &p.end {
        c.push(build_end(v));
    }
    if let Some(v) = &p.fone {
        c.push(text("fone", v));
    }
    if let Some(v) = &p.email {
        c.push(text("email", v));
    }
    let mut r = vec![text("opSimpNac", &p.reg_trib.op_simp_nac)];
    if let Some(v) = &p.reg_trib.reg_ap_trib_sn {
        r.push(text("regApTribSN", v));
    }
    r.push(text("regEspTrib", &p.reg_trib.reg_esp_trib));
    c.push(tag("regTrib", &[], TagContent::Children(r)));
    tag("prest", &[], TagContent::Children(c))
}
fn build_pessoa(name: &str, p: &Pessoa) -> String {
    let mut c = vec![build_doc(&p.doc)];
    if let Some(v) = &p.x_nome {
        c.push(text("xNome", v));
    }
    if let Some(v) = &p.end {
        c.push(build_end(v));
    }
    if let Some(v) = &p.fone {
        c.push(text("fone", v));
    }
    if let Some(v) = &p.email {
        c.push(text("email", v));
    }
    tag(name, &[], TagContent::Children(c))
}
fn build_dest(p: &Destinatario) -> String {
    let mut c = vec![build_doc(&p.doc), text("xNome", &p.x_nome)];
    if let Some(v) = &p.end {
        c.push(build_end(v));
    }
    if let Some(v) = &p.fone {
        c.push(text("fone", v));
    }
    if let Some(v) = &p.email {
        c.push(text("email", v));
    }
    tag("dest", &[], TagContent::Children(c))
}
fn build_serv(s: &Servico) -> String {
    let loc = if let Some(v) = &s.c_loc_prestacao {
        text("cLocPrestacao", v)
    } else {
        text(
            "cPaisPrestacao",
            s.c_pais_prestacao.as_deref().unwrap_or("1058"),
        )
    };
    let mut cs = vec![text("cTribNac", &s.c_trib_nac)];
    if let Some(v) = &s.c_trib_mun {
        cs.push(text("cTribMun", v));
    }
    if let Some(v) = &s.c_nbs {
        cs.push(text("cNBS", v));
    }
    if let Some(v) = &s.c_int_contrib {
        cs.push(text("cIntContrib", v));
    }
    cs.push(text("xDescServ", &s.x_desc_serv));
    let mut children = vec![
        tag("locPrest", &[], TagContent::Children(vec![loc])),
        tag("cServ", &[], TagContent::Children(cs)),
    ];
    if let Some(ce) = &s.com_ext {
        children.push(build_com_ext(ce));
    }
    if let Some(obra) = &s.obra {
        children.push(build_obra(obra));
    }
    if let Some(ev) = &s.atv_evento {
        children.push(build_atv_evento(ev));
    }
    if let Some(ic) = &s.info_compl {
        children.push(build_info_compl(ic));
    }
    tag("serv", &[], TagContent::Children(children))
}

fn build_end_obra_evento(e: &EnderecoObraEvento) -> String {
    let mut c = Vec::new();
    if let Some(cep) = &e.cep {
        c.push(text("CEP", cep));
    } else if let Some(ext) = &e.end_ext {
        c.push(tag(
            "endExt",
            &[],
            TagContent::Children(vec![
                text("cEndPost", &ext.c_end_post),
                text("xCidade", &ext.x_cidade),
                text("xEstProvReg", &ext.x_est_prov_reg),
            ]),
        ));
    }
    c.push(text("xLgr", &e.x_lgr));
    c.push(text("nro", &e.nro));
    if let Some(cpl) = &e.x_cpl {
        c.push(text("xCpl", cpl));
    }
    c.push(text("xBairro", &e.x_bairro));
    tag("end", &[], TagContent::Children(c))
}

fn build_com_ext(ce: &ComercioExterior) -> String {
    let mut c = vec![
        text("mdPrestacao", &ce.md_prestacao),
        text("vincPrest", &ce.vinc_prest),
        text("tpMoeda", &ce.tp_moeda),
    ];
    if let Some(v) = &ce.n_fatura {
        c.push(text("nFatura", v));
    }
    if let Some(v) = &ce.v_fatura {
        c.push(text("vFatura", v));
    }
    c.push(text("mecAFComexP", &ce.mec_af_comex_p));
    c.push(text("mecAFComexT", &ce.mec_af_comex_t));
    c.push(text("movTempBens", &ce.mov_temp_bens));
    if let Some(v) = &ce.n_duimp {
        c.push(text("nDUIMP", v));
    }
    if let Some(v) = &ce.n_due {
        c.push(text("nDUE", v));
    }
    c.push(text("mdic", &ce.mdic));
    if let Some(v) = &ce.n_cont_cambio {
        c.push(text("nContCambio", v));
    }
    tag("comExt", &[], TagContent::Children(c))
}

fn build_obra(o: &Obra) -> String {
    let mut c = Vec::new();
    if let Some(v) = &o.insc_imob_fisc {
        c.push(text("inscImobFisc", v));
    }
    if let Some(v) = &o.c_obra {
        c.push(text("cObra", v));
    } else if let Some(v) = &o.c_cib {
        c.push(text("cCIB", v));
    } else if let Some(e) = &o.end {
        c.push(build_end_obra_evento(e));
    }
    tag("obra", &[], TagContent::Children(c))
}

fn build_atv_evento(ev: &AtividadeEvento) -> String {
    let mut c = vec![
        text("xNome", &ev.x_nome),
        text("dtIni", &ev.dt_ini),
        text("dtFim", &ev.dt_fim),
    ];
    if let Some(v) = &ev.c_mun {
        c.push(text("cMun", v));
    }
    if let Some(v) = &ev.id_atv_evt {
        c.push(text("idAtvEvt", v));
    } else if let Some(e) = &ev.end {
        c.push(build_end_obra_evento(e));
    }
    tag("atvEvento", &[], TagContent::Children(c))
}

fn build_info_compl(ic: &InfoComplementar) -> String {
    let mut c = Vec::new();
    if let Some(v) = &ic.id_doc_tec {
        c.push(text("idDocTec", v));
    }
    if let Some(v) = &ic.doc_ref {
        c.push(text("docRef", v));
    }
    if let Some(v) = &ic.x_ped {
        c.push(text("xPed", v));
    }
    if !ic.g_item_ped.is_empty() {
        let itens = ic.g_item_ped.iter().map(|i| text("xItemPed", i)).collect();
        c.push(tag("gItemPed", &[], TagContent::Children(itens)));
    }
    if let Some(v) = &ic.x_inf_comp {
        c.push(text("xInfComp", v));
    }
    tag("infoCompl", &[], TagContent::Children(c))
}

fn build_ajuste_bc(a: &AjusteBc) -> String {
    let mut c = Vec::new();
    if let Some(p) = &a.p_ajuste_bc_issqn {
        c.push(text("pAjusteBCISSQN", p));
    } else if let Some(v) = &a.v_ajuste_bc_issqn {
        c.push(text("vAjusteBCISSQN", v));
    }
    if !a.documentos.is_empty() {
        let docs = a
            .documentos
            .iter()
            .map(|d| {
                let mut dc = vec![text("tpAjusteBC", &d.tp_ajuste_bc)];
                if let Some(x) = &d.x_tp_ajuste_bc {
                    dc.push(text("xTpAjusteBC", x));
                }
                dc.push(text("vTotDoc", &d.v_tot_doc));
                dc.push(text("vAjusteAplic", &d.v_ajuste_aplic));
                if let Some(dt) = &d.dt_emi_doc {
                    dc.push(text("dtEmiDoc", dt));
                }
                if let Some(dt) = &d.dt_comp_doc {
                    dc.push(text("dtCompDoc", dt));
                }
                if let Some(dfe) = &d.dfe_nacional {
                    let mut fc = vec![text("tipoChaveDFe", &dfe.tipo_chave_dfe)];
                    if let Some(xt) = &dfe.x_tipo_chave_dfe {
                        fc.push(text("xTipoChaveDFe", xt));
                    }
                    fc.push(text("chaveDFe", &dfe.chave_dfe));
                    dc.push(tag("dFeNacional", &[], TagContent::Children(fc)));
                } else if let Some(df) = &d.doc_fiscal_outro {
                    dc.push(tag(
                        "docFiscalOutro",
                        &[],
                        TagContent::Children(vec![
                            text("cMunDocFiscal", &df.c_mun_doc_fiscal),
                            text("nDocFiscal", &df.n_doc_fiscal),
                            text("xDocFiscal", &df.x_doc_fiscal),
                        ]),
                    ));
                } else if let Some(do_) = &d.doc_outro {
                    dc.push(tag(
                        "docOutro",
                        &[],
                        TagContent::Children(vec![
                            text("nDoc", &do_.n_doc),
                            text("xDoc", &do_.x_doc),
                        ]),
                    ));
                }
                if let Some(f) = &d.fornec {
                    dc.push(build_pessoa("fornec", f));
                }
                tag("docAjusteBC", &[], TagContent::Children(dc))
            })
            .collect();
        c.push(tag("documentos", &[], TagContent::Children(docs)));
    }
    if let Some(v) = &a.v_ajuste_bc_ibscbs_com_ext {
        c.push(text("vAjusteBCIBSCBSComExt", v));
    }
    tag("vAjusteBC", &[], TagContent::Children(c))
}

fn build_valores(v: &Valores) -> String {
    let mut vp_children = Vec::new();
    if let Some(vr) = &v.v_receb {
        vp_children.push(text("vReceb", vr));
    }
    vp_children.push(text("vServ", &v.v_serv));
    let vp = tag("vServPrest", &[], TagContent::Children(vp_children));
    let mut c = vec![vp];
    if let Some(d) = &v.v_desc_cond_incond {
        let mut dc = Vec::new();
        if let Some(x) = &d.v_desc_incond {
            dc.push(text("vDescIncond", x));
        }
        if let Some(x) = &d.v_desc_cond {
            dc.push(text("vDescCond", x));
        }
        c.push(tag("vDescCondIncond", &[], TagContent::Children(dc)));
    }
    if let Some(a) = &v.v_ajuste_bc {
        c.push(build_ajuste_bc(a));
    }
    if let Some(t) = &v.trib {
        let mut tm = vec![text("tribISSQN", &t.trib_mun.trib_issqn)];
        if let Some(p) = &t.trib_mun.c_pais_result {
            tm.push(text("cPaisResult", p));
        }
        if let Some(im) = &t.trib_mun.tp_imunidade {
            tm.push(text("tpImunidade", im));
        }
        if let Some(ex) = &t.trib_mun.exig_susp {
            tm.push(tag(
                "exigSusp",
                &[],
                TagContent::Children(vec![
                    text("tpSusp", &ex.tp_susp),
                    text("nProcesso", &ex.n_processo),
                ]),
            ));
        }
        if let Some(bm) = &t.trib_mun.bm {
            let mut bmc = vec![text("nBM", &bm.n_bm)];
            if let Some(vr) = &bm.v_red_bc_bm {
                bmc.push(text("vRedBCBM", vr));
            } else if let Some(pr) = &bm.p_red_bc_bm {
                bmc.push(text("pRedBCBM", pr));
            }
            tm.push(tag("BM", &[], TagContent::Children(bmc)));
        }
        tm.push(text("tpRetISSQN", &t.trib_mun.tp_ret_issqn));
        if let Some(a) = &t.trib_mun.p_aliq {
            tm.push(text("pAliq", a));
        }
        let mut tr = vec![tag("tribMun", &[], TagContent::Children(tm))];
        if let Some(f) = &t.trib_fed {
            tr.push(build_trib_fed(f));
        }
        let tot_children = match &t.tot_trib {
            Some(TotTrib::Valores {
                v_tot_trib_fed,
                v_tot_trib_est,
                v_tot_trib_mun,
            }) => vec![tag(
                "vTotTrib",
                &[],
                TagContent::Children(vec![
                    text("vTotTribFed", v_tot_trib_fed),
                    text("vTotTribEst", v_tot_trib_est),
                    text("vTotTribMun", v_tot_trib_mun),
                ]),
            )],
            Some(TotTrib::Percentuais {
                p_tot_trib_fed,
                p_tot_trib_est,
                p_tot_trib_mun,
            }) => vec![tag(
                "pTotTrib",
                &[],
                TagContent::Children(vec![
                    text("pTotTribFed", p_tot_trib_fed),
                    text("pTotTribEst", p_tot_trib_est),
                    text("pTotTribMun", p_tot_trib_mun),
                ]),
            )],
            Some(TotTrib::Indicador(ind)) => vec![text("indTotTrib", ind)],
            Some(TotTrib::SimplesNacional(p)) => vec![text("pTotTribSN", p)],
            None => vec![text("indTotTrib", &t.ind_tot_trib)],
        };
        tr.push(tag("totTrib", &[], TagContent::Children(tot_children)));
        c.push(tag("trib", &[], TagContent::Children(tr)));
    }
    tag("valores", &[], TagContent::Children(c))
}

fn build_trib_fed(f: &TribFed) -> String {
    let mut c = Vec::new();
    if let Some(p) = &f.piscofins {
        let mut pc = vec![text("CST", &p.cst)];
        if let Some(v) = &p.v_bc {
            pc.push(text("vBCPisCofins", v));
        }
        if let Some(v) = &p.p_aliq_pis {
            pc.push(text("pAliqPis", v));
        }
        if let Some(v) = &p.p_aliq_cofins {
            pc.push(text("pAliqCofins", v));
        }
        if let Some(v) = &p.v_pis {
            pc.push(text("vPis", v));
        }
        if let Some(v) = &p.v_cofins {
            pc.push(text("vCofins", v));
        }
        if let Some(v) = &p.tp_ret {
            pc.push(text("tpRetPisCofins", v));
        }
        c.push(tag("piscofins", &[], TagContent::Children(pc)));
    }
    if let Some(v) = &f.v_ret_cp {
        c.push(text("vRetCP", v));
    }
    if let Some(v) = &f.v_ret_irrf {
        c.push(text("vRetIRRF", v));
    }
    if let Some(v) = &f.v_ret_csll {
        c.push(text("vRetCSLL", v));
    }
    tag("tribFed", &[], TagContent::Children(c))
}
fn build_ibscbs(v: &Ibscbs) -> String {
    let mut g = Vec::new();
    if let Some(x) = &v.g_ibscbs.as_ref().and_then(|x| x.c_cred_pres.as_ref()) {
        g.push(text("cCredPres", x));
    }
    if let Some(x) = &v.g_ibscbs {
        if let (Some(cst), Some(class)) = (&x.cst_reg, &x.c_class_trib_reg) {
            g.push(tag(
                "gTribRegular",
                &[],
                TagContent::Children(vec![text("CSTReg", cst), text("cClassTribReg", class)]),
            ));
        }
        if let (Some(uf), Some(mun), Some(cbs)) = (&x.p_dif_uf, &x.p_dif_mun, &x.p_dif_cbs) {
            g.push(tag(
                "gDif",
                &[],
                TagContent::Children(vec![
                    text("pDifUF", uf),
                    text("pDifMun", mun),
                    text("pDifCBS", cbs),
                ]),
            ));
        }
    }
    let mut ib = Vec::new();
    if let Some(x) = &v.ind_final {
        ib.push(text("indFinal", x));
    }
    if let Some(x) = &v.c_ind_op {
        ib.push(text("cIndOp", x));
    }
    if let Some(x) = &v.tp_oper {
        ib.push(text("tpOper", x));
    }
    if !v.g_ref_nfse.is_empty() {
        let refs = v.g_ref_nfse.iter().map(|ch| text("refNFSe", ch)).collect();
        ib.push(tag("gRefNFSe", &[], TagContent::Children(refs)));
    }
    if let Some(x) = &v.tp_ente_gov {
        ib.push(text("tpEnteGov", x));
    }
    if let Some(imovel) = &v.imovel {
        let mut ic = vec![text("cMun", &imovel.c_mun)];
        if let Some(loc) = &imovel.g_locacao {
            let mut lc = vec![
                text("pCopropriedade", &loc.p_copropriedade),
                text("vTotOper", &loc.v_tot_oper),
            ];
            if let Some(x) = &loc.v_desc_incond_tot {
                lc.push(text("vDescIncondTot", x));
            }
            if let Some(x) = &loc.v_desc_cond_tot {
                lc.push(text("vDescCondTot", x));
            }
            if let Some(x) = &loc.d_venc_orig {
                lc.push(text("dVencOrig", x));
            }
            ic.push(tag("gLocacao", &[], TagContent::Children(lc)));
        }
        for u in &imovel.g_unid_imob {
            let mut uc = Vec::new();
            if let Some(x) = &u.insc_imob_fisc {
                uc.push(text("inscImobFisc", x));
            }
            if let Some(x) = &u.c_cib {
                uc.push(text("cCIB", x));
            } else if let Some(e) = &u.end {
                let mut ec = vec![
                    text("CEP", &e.cep),
                    text("xLgr", &e.x_lgr),
                    text("nro", &e.nro),
                ];
                if let Some(x) = &e.x_cpl {
                    ec.push(text("xCpl", x));
                }
                if let Some(x) = &e.x_bairro {
                    ec.push(text("xBairro", x));
                }
                uc.push(tag("end", &[], TagContent::Children(ec)));
            }
            ic.push(tag("gUnidImob", &[], TagContent::Children(uc)));
        }
        ib.push(tag("imovel", &[], TagContent::Children(ic)));
    }
    let mut trib = vec![text("CST", &v.cst), text("cClassTrib", &v.c_class_trib)];
    if v.g_ibscbs.is_some() {
        trib.push(tag("gIBSCBS", &[], TagContent::Children(g)));
    }
    ib.push(tag(
        "valores",
        &[],
        TagContent::Children(vec![tag("trib", &[], TagContent::Children(trib))]),
    ));
    tag("IBSCBS", &[], TagContent::Children(ib))
}
