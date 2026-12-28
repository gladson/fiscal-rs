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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnderecoExterior {
    pub c_pais: String,
    pub c_end: Option<String>,
    pub x_cidade: String,
    pub x_est: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Servico {
    pub c_loc_prestacao: Option<String>,
    pub c_pais_prestacao: Option<String>,
    pub c_trib_nac: String,
    pub c_trib_mun: Option<String>,
    pub c_nbs: Option<String>,
    pub c_int_contrib: Option<String>,
    pub x_desc_serv: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Valores {
    pub v_serv: String,
    pub trib: Option<Tributacao>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tributacao {
    pub trib_mun: TribMun,
    pub trib_fed: Option<TribFed>,
    pub ind_tot_trib: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TribMun {
    pub trib_issqn: String,
    pub tp_ret_issqn: String,
    pub p_aliq: Option<String>,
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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ibscbs {
    pub ind_final: Option<String>,
    pub c_ind_op: Option<String>,
    pub cst: String,
    pub c_class_trib: String,
    pub g_ibscbs: Option<IbscbsSituacao>,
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
    if let Some(t) = &data.valores.trib {
        if let Some(p) = &t.trib_mun.p_aliq {
            validate_decimal("valores.trib.trib_mun.p_aliq", p, 3)?;
        }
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
    if let Some(v) = &data.serv.c_pais_prestacao {
        if v.len() != 2 || !v.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(BuildError {
                field: "serv.c_pais_prestacao",
                rule: "TSCodPaisISO [A-Z]{2}",
                value: v.clone(),
            });
        }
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
        (None, Some(x)) if x.c_pais.is_empty() || x.x_cidade.is_empty() => Err(BuildError {
            field,
            rule: "endExt exige cPais/xCidade",
            value: "endereço exterior incompleto".into(),
        }),
        _ => Ok(()),
    }
}

fn validate_decimal(field: &'static str, value: &str, integer: usize) -> Result<(), BuildError> {
    let valid = if value == "0" || value == "0.00" {
        true
    } else if let Some((whole, fraction)) = value.split_once('.') {
        !whole.is_empty()
            && whole.len() <= integer
            && !whole.starts_with('0')
            && whole.chars().all(|c| c.is_ascii_digit())
            && fraction.len() == 2
            && fraction.chars().all(|c| c.is_ascii_digit())
    } else {
        value.len() <= integer
            && !value.starts_with('0')
            && value.chars().all(|c| c.is_ascii_digit())
    };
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
    if let Some(v) = &i.ind_final {
        if !["0", "1"].contains(&v.as_str()) {
            return Err(BuildError {
                field: "ibscbs.ind_final",
                rule: "enum XSD",
                value: v.clone(),
            });
        }
    }
    if let Some(v) = &i.c_ind_op {
        if v.len() != 6 || !v.chars().all(|c| c.is_ascii_digit()) {
            return Err(BuildError {
                field: "ibscbs.c_ind_op",
                rule: "6 dígitos",
                value: v.clone(),
            });
        }
    }
    if let Some(g) = &i.g_ibscbs {
        if let Some(v) = &g.c_cred_pres {
            if v.len() != 2 || !v.chars().all(|c| c.is_ascii_digit()) {
                return Err(BuildError {
                    field: "ibscbs.g_ibscbs.c_cred_pres",
                    rule: "padrão [0-9]{2}",
                    value: v.clone(),
                });
            }
        }
        if g.cst_reg.is_some() != g.c_class_trib_reg.is_some() {
            return Err(BuildError {
                field: "ibscbs.g_ibscbs",
                rule: "CSTReg e cClassTribReg juntos",
                value: "grupo incompleto".into(),
            });
        }
        if let Some(v) = &g.cst_reg {
            if v.len() != 3 || !v.chars().all(|c| c.is_ascii_digit()) {
                return Err(BuildError {
                    field: "ibscbs.g_ibscbs.cst_reg",
                    rule: "padrão [0-9]{3}",
                    value: v.clone(),
                });
            }
        }
        if let Some(v) = &g.c_class_trib_reg {
            if v.len() != 6 || !v.chars().all(|c| c.is_ascii_digit()) {
                return Err(BuildError {
                    field: "ibscbs.g_ibscbs.c_class_trib_reg",
                    rule: "padrão [0-9]{6}",
                    value: v.clone(),
                });
            }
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
            c.push(text("cEnd", v));
        }
        c.push(text("xCidade", &x.x_cidade));
        if let Some(v) = &x.x_est {
            c.push(text("xEst", v));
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
    tag(
        "serv",
        &[],
        TagContent::Children(vec![
            tag("locPrest", &[], TagContent::Children(vec![loc])),
            tag("cServ", &[], TagContent::Children(cs)),
        ]),
    )
}
fn build_valores(v: &Valores) -> String {
    let vp = tag(
        "vServPrest",
        &[],
        TagContent::Children(vec![text("vServ", &v.v_serv)]),
    );
    let mut c = vec![vp];
    if let Some(t) = &v.trib {
        let mut tm = vec![
            text("tribISSQN", &t.trib_mun.trib_issqn),
            text("tpRetISSQN", &t.trib_mun.tp_ret_issqn),
        ];
        if let Some(a) = &t.trib_mun.p_aliq {
            tm.push(text("pAliq", a));
        }
        let mut tr = vec![tag("tribMun", &[], TagContent::Children(tm))];
        if let Some(f) = &t.trib_fed {
            tr.push(build_trib_fed(f));
        }
        tr.push(tag(
            "totTrib",
            &[],
            TagContent::Children(vec![text("indTotTrib", &t.ind_tot_trib)]),
        ));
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
