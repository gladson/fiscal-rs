//! Builder XML para MDF-e (modelo 58), leiaute 3.00.
//!
//! [`build_mdfe_xml`] monta o documento `<MDFe>` completo — para qualquer um
//! dos quatro modais (rodoviário, aéreo, aquaviário ou ferroviário) — na ordem
//! exata definida por `mdfeTiposBasico_v3.00.xsd`:
//!
//! ```text
//! MDFe > infMDFe[@versao,@Id] > ide, emit, infModal, infDoc, seg*, prodPred?,
//!                               tot, lacres*, autXML*, infAdic?, infRespTec?,
//!                               infSolicNFF?, infPAA?
//! ```
//!
//! As primitivas XML (`tag`, `TagContent`) vêm de [`fiscal_core::xml_utils`].

use fiscal_core::FiscalError;
use fiscal_core::xml_utils::{TagContent, tag};

use crate::access_key::build_mdfe_access_key_from_ide;
use crate::types::*;
use crate::{MDFE_MODEL, MDFE_NAMESPACE, MDFE_VERSION};

/// Gera um documento XML `<MDFe>` completo a partir de [`MdfeBuildData`].
///
/// Calcula a chave de acesso de 44 dígitos, deriva `cMDF`/`cDV` e emite todos
/// os blocos na ordem do XSD 3.00. O XML retornado ainda não está assinado;
/// utilize [`crate::sign_mdfe_xml`] e [`crate::put_mdfe_qr_code`] para concluir
/// a preparação antes do envio à SVRS.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlGeneration`] se o documento do emitente, a faixa
/// de série de emitente CPF, a chave de acesso ou algum bloco condicional
/// obrigatório (ex.: par `idCSRT`/`hashCSRT`) for inválido.
pub fn build_mdfe_xml(data: &MdfeBuildData) -> Result<String, FiscalError> {
    let emit_digits = normalize_emit_tax_id(&data.emit.tax_id)?;
    // Segundo o XSD/manual MDF-e 3.00, emitente pessoa física (CPF) deve usar
    // série na faixa 920..=969, exceto no Regime Especial NFF (tpEmis = "3").
    if emit_digits.len() == 11 && data.ide.tp_emis != "3" && !(920..=969).contains(&data.ide.serie)
    {
        return Err(FiscalError::XmlGeneration(format!(
            "Emitente CPF no MDF-e 3.00 exige série na faixa 920..=969 (exceto tpEmis=3 NFF), recebido {}",
            data.ide.serie
        )));
    }

    let access_key =
        build_mdfe_access_key_from_ide(&data.ide, &emit_digits, data.numeric_code.as_deref())?;

    let c_mdf = &access_key.numeric_code;
    let c_dv = &access_key.key[43..44];

    let mut inf_mdfe_children = vec![
        build_ide(&data.ide, c_mdf, c_dv),
        build_emit(&data.emit, &emit_digits),
        build_inf_modal(&data.modal)?,
        build_inf_doc(&data.inf_doc),
    ];

    inf_mdfe_children.extend(data.seg.iter().map(build_seg));

    if let Some(prod_pred) = &data.prod_pred {
        inf_mdfe_children.push(build_prod_pred(prod_pred));
    }

    inf_mdfe_children.push(build_tot(&data.tot));

    inf_mdfe_children.extend(data.lacres.iter().map(|n_lacre| {
        tag(
            "lacres",
            &[],
            TagContent::Children(vec![tag("nLacre", &[], TagContent::Text(n_lacre))]),
        )
    }));

    for doc in &data.aut_xml {
        let digits = normalize_emit_tax_id(doc)?;
        let doc_tag = if digits.len() == 14 { "CNPJ" } else { "CPF" };
        inf_mdfe_children.push(tag(
            "autXML",
            &[],
            TagContent::Children(vec![tag(doc_tag, &[], TagContent::Text(&digits))]),
        ));
    }

    if let Some(adic) = &data.inf_adic {
        inf_mdfe_children.push(build_inf_adic(adic));
    }

    if let Some(resp_tec) = &data.inf_resp_tec {
        inf_mdfe_children.push(build_inf_resp_tec(resp_tec)?);
    }

    if let Some(nff) = &data.inf_solic_nff {
        inf_mdfe_children.push(tag(
            "infSolicNFF",
            &[],
            TagContent::Children(vec![tag("xSolic", &[], TagContent::Text(&nff.x_solic))]),
        ));
    }

    if let Some(paa) = &data.inf_paa {
        inf_mdfe_children.push(build_inf_paa(paa));
    }

    let id_attr = format!("MDFe{}", access_key.key);
    let inf_mdfe = tag(
        "infMDFe",
        &[("versao", MDFE_VERSION), ("Id", &id_attr)],
        TagContent::Children(inf_mdfe_children),
    );

    let mdfe = tag(
        "MDFe",
        &[("xmlns", MDFE_NAMESPACE)],
        TagContent::Children(vec![inf_mdfe]),
    );

    Ok(mdfe)
}

/// Formata um instante ISO 8601 no fuso oficial da UF brasileira (sem `Z`).
fn format_datetime_mdfe(dt: &fiscal_core::FiscalDateTime, uf: &str) -> String {
    let secs = match uf {
        "AC" => 5 * 3600,
        "AM" | "RO" | "RR" | "MT" | "MS" => 4 * 3600,
        _ => 3 * 3600,
    };
    let offset = fiscal_core::FiscalOffset::from_seconds(-secs).expect("static offset is valid");
    dt.with_offset(offset).format_seconds()
}

/// Normaliza e valida documento fiscal (11 dígitos CPF ou 14 dígitos CNPJ).
fn normalize_emit_tax_id(tax_id: &str) -> Result<String, FiscalError> {
    let digits: String = tax_id.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 11 && digits.len() != 14 {
        return Err(FiscalError::XmlGeneration(format!(
            "Documento fiscal do MDF-e deve conter 11 (CPF) ou 14 (CNPJ) dígitos, recebido \"{tax_id}\""
        )));
    }
    Ok(digits)
}

/// Escolhe a tag `CNPJ` ou `CPF` pela quantidade de dígitos.
fn tax_id_tag(tax_id: &str) -> &'static str {
    if tax_id.chars().filter(|c| c.is_ascii_digit()).count() == 14 {
        "CNPJ"
    } else {
        "CPF"
    }
}

fn build_doc_participante(doc: &DocParticipante) -> String {
    match doc {
        DocParticipante::Cpf(v) => tag("CPF", &[], TagContent::Text(v)),
        DocParticipante::Cnpj(v) => tag("CNPJ", &[], TagContent::Text(v)),
        DocParticipante::IdEstrangeiro(v) => tag("idEstrangeiro", &[], TagContent::Text(v)),
    }
}

// ── ide ──────────────────────────────────────────────────────────────────────

fn build_ide(ide: &Ide, c_mdf: &str, c_dv: &str) -> String {
    let serie = ide.serie.to_string();
    let n_mdf = ide.n_mdf.to_string();
    let dh_emi = format_datetime_mdfe(&ide.dh_emi, &ide.uf_ini);

    let mut children = vec![
        tag("cUF", &[], TagContent::Text(&ide.c_uf)),
        tag("tpAmb", &[], TagContent::Text(&ide.tp_amb)),
        tag("tpEmit", &[], TagContent::Text(&ide.tp_emit)),
    ];

    if let Some(tp_transp) = &ide.tp_transp {
        children.push(tag("tpTransp", &[], TagContent::Text(tp_transp)));
    }

    children.extend([
        tag("mod", &[], TagContent::Text(MDFE_MODEL)),
        tag("serie", &[], TagContent::Text(&serie)),
        tag("nMDF", &[], TagContent::Text(&n_mdf)),
        tag("cMDF", &[], TagContent::Text(c_mdf)),
        tag("cDV", &[], TagContent::Text(c_dv)),
        tag("modal", &[], TagContent::Text(&ide.modal)),
        tag("dhEmi", &[], TagContent::Text(&dh_emi)),
        tag("tpEmis", &[], TagContent::Text(&ide.tp_emis)),
        tag(
            "procEmi",
            &[],
            TagContent::Text(ide.proc_emi.as_deref().unwrap_or("0")),
        ),
        tag(
            "verProc",
            &[],
            TagContent::Text(ide.ver_proc.as_deref().unwrap_or("fiscal-mdfe 0.1.0")),
        ),
        tag("UFIni", &[], TagContent::Text(&ide.uf_ini)),
        tag("UFFim", &[], TagContent::Text(&ide.uf_fim)),
    ]);

    children.extend(ide.inf_mun_carrega.iter().map(|m| {
        tag(
            "infMunCarrega",
            &[],
            TagContent::Children(vec![
                tag("cMunCarrega", &[], TagContent::Text(&m.c_mun)),
                tag("xMunCarrega", &[], TagContent::Text(&m.x_mun)),
            ]),
        )
    }));

    children.extend(ide.inf_percurso.iter().map(|uf| {
        tag(
            "infPercurso",
            &[],
            TagContent::Children(vec![tag("UFPer", &[], TagContent::Text(uf))]),
        )
    }));

    if let Some(dt) = ide.dh_ini_viagem {
        let v = format_datetime_mdfe(&dt, &ide.uf_ini);
        children.push(tag("dhIniViagem", &[], TagContent::Text(&v)));
    }

    if let Some(ind) = &ide.ind_canal_verde {
        children.push(tag("indCanalVerde", &[], TagContent::Text(ind)));
    }

    if let Some(ind) = &ide.ind_carrega_posterior {
        children.push(tag("indCarregaPosterior", &[], TagContent::Text(ind)));
    }

    tag("ide", &[], TagContent::Children(children))
}

// ── emit ─────────────────────────────────────────────────────────────────────

fn build_emit(emit: &Emit, emit_digits: &str) -> String {
    let doc_tag = if emit_digits.len() == 14 {
        "CNPJ"
    } else {
        "CPF"
    };
    let mut children = vec![tag(doc_tag, &[], TagContent::Text(emit_digits))];
    if let Some(ie) = &emit.ie {
        children.push(tag("IE", &[], TagContent::Text(ie)));
    }
    children.push(tag("xNome", &[], TagContent::Text(&emit.x_nome)));
    if let Some(xf) = &emit.x_fant {
        children.push(tag("xFant", &[], TagContent::Text(xf)));
    }
    children.push(build_ender_emit(&emit.ender_emit));

    tag("emit", &[], TagContent::Children(children))
}

fn build_ender_emit(e: &EnderEmit) -> String {
    let mut children = vec![
        tag("xLgr", &[], TagContent::Text(&e.x_lgr)),
        tag("nro", &[], TagContent::Text(&e.nro)),
    ];
    if let Some(c) = &e.x_cpl {
        children.push(tag("xCpl", &[], TagContent::Text(c)));
    }
    children.extend([
        tag("xBairro", &[], TagContent::Text(&e.x_bairro)),
        tag("cMun", &[], TagContent::Text(&e.c_mun)),
        tag("xMun", &[], TagContent::Text(&e.x_mun)),
        tag("CEP", &[], TagContent::Text(&e.cep)),
        tag("UF", &[], TagContent::Text(&e.uf)),
    ]);
    if let Some(f) = &e.fone {
        children.push(tag("fone", &[], TagContent::Text(f)));
    }
    if let Some(em) = &e.email {
        children.push(tag("email", &[], TagContent::Text(em)));
    }
    tag("enderEmit", &[], TagContent::Children(children))
}

// ── infModal ─────────────────────────────────────────────────────────────────

fn build_inf_modal(modal: &Modal) -> Result<String, FiscalError> {
    let modal_xml = match modal {
        Modal::Rodo(r) => build_rodo(r),
        Modal::Aereo(a) => build_aereo(a),
        Modal::Aquav(a) => build_aquav(a),
        Modal::Ferrov(f) => build_ferrov(f),
    };

    Ok(tag(
        "infModal",
        &[("versaoModal", MDFE_VERSION)],
        TagContent::Children(vec![modal_xml]),
    ))
}

fn build_aereo(a: &Aereo) -> String {
    tag(
        "aereo",
        &[],
        TagContent::Children(vec![
            tag("nac", &[], TagContent::Text(&a.nac)),
            tag("matr", &[], TagContent::Text(&a.matr)),
            tag("nVoo", &[], TagContent::Text(&a.n_voo)),
            tag("cAerEmb", &[], TagContent::Text(&a.c_aer_emb)),
            tag("cAerDes", &[], TagContent::Text(&a.c_aer_des)),
            tag("dVoo", &[], TagContent::Text(&a.d_voo)),
        ]),
    )
}

fn build_aquav(a: &Aquav) -> String {
    let mut children = vec![
        tag("irin", &[], TagContent::Text(&a.irin)),
        tag("tpEmb", &[], TagContent::Text(&a.tp_emb)),
        tag("cEmbar", &[], TagContent::Text(&a.c_embar)),
        tag("xEmbar", &[], TagContent::Text(&a.x_embar)),
        tag("nViag", &[], TagContent::Text(&a.n_viag)),
        tag("cPrtEmb", &[], TagContent::Text(&a.c_prt_emb)),
        tag("cPrtDest", &[], TagContent::Text(&a.c_prt_dest)),
    ];
    if let Some(p) = &a.prt_trans {
        children.push(tag("prtTrans", &[], TagContent::Text(p)));
    }
    if let Some(t) = &a.tp_nav {
        children.push(tag("tpNav", &[], TagContent::Text(t)));
    }
    children.extend(a.inf_term_carreg.iter().map(|t| {
        tag(
            "infTermCarreg",
            &[],
            TagContent::Children(vec![
                tag("cTermCarreg", &[], TagContent::Text(&t.c_term_carreg)),
                tag("xTermCarreg", &[], TagContent::Text(&t.x_term_carreg)),
            ]),
        )
    }));
    children.extend(a.inf_term_descarreg.iter().map(|t| {
        tag(
            "infTermDescarreg",
            &[],
            TagContent::Children(vec![
                tag("cTermDescarreg", &[], TagContent::Text(&t.c_term_descarreg)),
                tag("xTermDescarreg", &[], TagContent::Text(&t.x_term_descarreg)),
            ]),
        )
    }));
    children.extend(a.inf_emb_comb.iter().map(|e| {
        tag(
            "infEmbComb",
            &[],
            TagContent::Children(vec![
                tag("cEmbComb", &[], TagContent::Text(&e.c_emb_comb)),
                tag("xBalsa", &[], TagContent::Text(&e.x_balsa)),
            ]),
        )
    }));
    children.extend(a.inf_unid_carga_vazia.iter().map(|u| {
        tag(
            "infUnidCargaVazia",
            &[],
            TagContent::Children(vec![
                tag(
                    "idUnidCargaVazia",
                    &[],
                    TagContent::Text(&u.id_unid_carga_vazia),
                ),
                tag(
                    "tpUnidCargaVazia",
                    &[],
                    TagContent::Text(&u.tp_unid_carga_vazia),
                ),
            ]),
        )
    }));
    children.extend(a.inf_unid_transp_vazia.iter().map(|u| {
        tag(
            "infUnidTranspVazia",
            &[],
            TagContent::Children(vec![
                tag(
                    "idUnidTranspVazia",
                    &[],
                    TagContent::Text(&u.id_unid_transp_vazia),
                ),
                tag(
                    "tpUnidTranspVazia",
                    &[],
                    TagContent::Text(&u.tp_unid_transp_vazia),
                ),
            ]),
        )
    }));
    if let Some(m) = &a.mmsi {
        children.push(tag("MMSI", &[], TagContent::Text(m)));
    }

    tag("aquav", &[], TagContent::Children(children))
}

fn build_ferrov(f: &Ferrov) -> String {
    let mut trem_children = vec![tag("xPref", &[], TagContent::Text(&f.trem.x_pref))];
    if let Some(dh) = &f.trem.dh_trem {
        trem_children.push(tag("dhTrem", &[], TagContent::Text(dh)));
    }
    trem_children.extend([
        tag("xOri", &[], TagContent::Text(&f.trem.x_ori)),
        tag("xDest", &[], TagContent::Text(&f.trem.x_dest)),
        tag("qVag", &[], TagContent::Text(&f.trem.q_vag)),
    ]);

    let mut children = vec![tag("trem", &[], TagContent::Children(trem_children))];
    children.extend(f.vag.iter().map(|v| {
        let mut vag_children = vec![
            tag("pesoBC", &[], TagContent::Text(&v.peso_bc)),
            tag("pesoR", &[], TagContent::Text(&v.peso_r)),
        ];
        if let Some(t) = &v.tp_vag {
            vag_children.push(tag("tpVag", &[], TagContent::Text(t)));
        }
        vag_children.extend([
            tag("serie", &[], TagContent::Text(&v.serie)),
            tag("nVag", &[], TagContent::Text(&v.n_vag)),
        ]);
        if let Some(s) = &v.n_seq {
            vag_children.push(tag("nSeq", &[], TagContent::Text(s)));
        }
        vag_children.push(tag("TU", &[], TagContent::Text(&v.tu)));
        tag("vag", &[], TagContent::Children(vag_children))
    }));

    tag("ferrov", &[], TagContent::Children(children))
}

fn build_rodo(rodo: &Rodo) -> String {
    let mut children = Vec::new();
    if let Some(antt) = &rodo.inf_antt {
        children.push(build_inf_antt(antt));
    }
    children.push(build_veic_tracao(&rodo.veic_tracao));
    children.extend(rodo.veic_reboque.iter().map(build_veic_reboque));
    if let Some(cod) = &rodo.cod_ag_porto {
        children.push(tag("codAgPorto", &[], TagContent::Text(cod)));
    }
    children.extend(rodo.lac_rodo.iter().map(|n_lacre| {
        tag(
            "lacRodo",
            &[],
            TagContent::Children(vec![tag("nLacre", &[], TagContent::Text(n_lacre))]),
        )
    }));

    tag("rodo", &[], TagContent::Children(children))
}

fn build_inf_antt(antt: &InfAntt) -> String {
    let mut children = Vec::new();
    if let Some(rntrc) = &antt.rntrc {
        children.push(tag("RNTRC", &[], TagContent::Text(rntrc)));
    }
    children.extend(antt.inf_ciot.iter().map(|c| {
        let mut ciot_kids = Vec::new();
        if !c.ciot.is_empty() {
            ciot_kids.push(tag("CIOT", &[], TagContent::Text(&c.ciot)));
        }
        ciot_kids.push(tag(tax_id_tag(&c.tax_id), &[], TagContent::Text(&c.tax_id)));
        tag("infCIOT", &[], TagContent::Children(ciot_kids))
    }));
    if let Some(vp) = &antt.vale_ped
        && !vp.disp.is_empty()
    {
        let mut vc: Vec<String> = vp
            .disp
            .iter()
            .map(|d| {
                let mut dc = vec![tag("CNPJForn", &[], TagContent::Text(&d.cnpj_forn))];
                if let Some(pg) = &d.tax_id_pg {
                    let pg_tag = if pg.chars().filter(|c| c.is_ascii_digit()).count() == 14 {
                        "CNPJPg"
                    } else {
                        "CPFPg"
                    };
                    dc.push(tag(pg_tag, &[], TagContent::Text(pg)));
                }
                if let Some(n_compra) = &d.n_compra {
                    dc.push(tag("nCompra", &[], TagContent::Text(n_compra)));
                }
                dc.push(tag("vValePed", &[], TagContent::Text(&d.v_vale_ped)));
                if let Some(tp) = &d.tp_vale_ped {
                    dc.push(tag("tpValePed", &[], TagContent::Text(tp)));
                }
                tag("disp", &[], TagContent::Children(dc))
            })
            .collect();
        if let Some(categ) = &vp.categ_comb_veic {
            vc.push(tag("categCombVeic", &[], TagContent::Text(categ)));
        }
        children.push(tag("valePed", &[], TagContent::Children(vc)));
    }
    children.extend(antt.inf_contratante.iter().map(build_inf_contratante));
    children.extend(antt.inf_pag.iter().map(|p| build_inf_pag(p, true)));
    tag("infANTT", &[], TagContent::Children(children))
}

fn build_inf_contratante(c: &InfContratante) -> String {
    let mut children = Vec::new();
    if let Some(nome) = &c.x_nome {
        children.push(tag("xNome", &[], TagContent::Text(nome)));
    }
    children.push(build_doc_participante(&c.doc));
    if let Some(contrato) = &c.inf_contrato {
        children.push(tag(
            "infContrato",
            &[],
            TagContent::Children(vec![
                tag("NroContrato", &[], TagContent::Text(&contrato.nro_contrato)),
                tag(
                    "vContratoGlobal",
                    &[],
                    TagContent::Text(&contrato.v_contrato_global),
                ),
            ]),
        ));
    }
    tag("infContratante", &[], TagContent::Children(children))
}

/// Serializa um bloco `<infPag>` conforme `mdfeModalRodoviario_v3.00.xsd`
/// (com `allow_ind_alto_desemp = true`) ou conforme `evPagtoOperMDFe_v3.00.xsd` /
/// `evAlteracaoPagtoServMDFe_v3.00.xsd` (com `allow_ind_alto_desemp = false`,
/// pois esses schemas de eventos não possuem a tag `<indAltoDesemp>`).
pub(crate) fn build_inf_pag(p: &InfPag, allow_ind_alto_desemp: bool) -> String {
    let mut children = Vec::new();
    if let Some(nome) = &p.x_nome {
        children.push(tag("xNome", &[], TagContent::Text(nome)));
    }
    children.push(build_doc_participante(&p.doc));

    for comp in &p.comp {
        let mut comp_kids = vec![
            tag("tpComp", &[], TagContent::Text(&comp.tp_comp)),
            tag("vComp", &[], TagContent::Text(&comp.v_comp)),
        ];
        if let Some(x_comp) = &comp.x_comp {
            comp_kids.push(tag("xComp", &[], TagContent::Text(x_comp)));
        }
        children.push(tag("Comp", &[], TagContent::Children(comp_kids)));
    }

    children.push(tag("vContrato", &[], TagContent::Text(&p.v_contrato)));
    if allow_ind_alto_desemp && let Some(ind) = &p.ind_alto_desemp {
        children.push(tag("indAltoDesemp", &[], TagContent::Text(ind)));
    }
    children.push(tag("indPag", &[], TagContent::Text(&p.ind_pag)));
    if let Some(v_adiant) = &p.v_adiant {
        children.push(tag("vAdiant", &[], TagContent::Text(v_adiant)));
    }
    if let Some(ind) = &p.ind_antecipa_adiant {
        children.push(tag("indAntecipaAdiant", &[], TagContent::Text(ind)));
    }

    for prazo in &p.inf_prazo {
        children.push(tag(
            "infPrazo",
            &[],
            TagContent::Children(vec![
                tag("nParcela", &[], TagContent::Text(&prazo.n_parcela)),
                tag("dVenc", &[], TagContent::Text(&prazo.d_venc)),
                tag("vParcela", &[], TagContent::Text(&prazo.v_parcela)),
            ]),
        ));
    }

    if let Some(tp) = &p.tp_antecip {
        children.push(tag("tpAntecip", &[], TagContent::Text(tp)));
    }

    let banc_kids = match &p.inf_banc {
        InfBanc::Banco {
            cod_banco,
            cod_agencia,
        } => vec![
            tag("codBanco", &[], TagContent::Text(cod_banco)),
            tag("codAgencia", &[], TagContent::Text(cod_agencia)),
        ],
        InfBanc::Ipef { cnpj_ipef } => vec![tag("CNPJIPEF", &[], TagContent::Text(cnpj_ipef))],
        InfBanc::Pix { pix } => vec![tag("PIX", &[], TagContent::Text(pix))],
    };
    children.push(tag("infBanc", &[], TagContent::Children(banc_kids)));

    tag("infPag", &[], TagContent::Children(children))
}

fn build_prop(p: &Prop) -> String {
    let mut children = vec![
        tag(tax_id_tag(&p.tax_id), &[], TagContent::Text(&p.tax_id)),
        tag("RNTRC", &[], TagContent::Text(&p.rntrc)),
        tag("xNome", &[], TagContent::Text(&p.x_nome)),
    ];
    if let Some((ie, uf)) = &p.ie_uf {
        children.push(tag("IE", &[], TagContent::Text(ie)));
        children.push(tag("UF", &[], TagContent::Text(uf)));
    }
    children.push(tag("tpProp", &[], TagContent::Text(&p.tp_prop)));
    tag("prop", &[], TagContent::Children(children))
}

fn build_veic_tracao(v: &VeicTracao) -> String {
    let tara = v.tara.to_string();
    let mut children = Vec::new();
    if let Some(ci) = &v.c_int {
        children.push(tag("cInt", &[], TagContent::Text(ci)));
    }
    children.push(tag("placa", &[], TagContent::Text(&v.placa)));
    if let Some(r) = &v.renavam {
        children.push(tag("RENAVAM", &[], TagContent::Text(r)));
    }
    children.push(tag("tara", &[], TagContent::Text(&tara)));
    if let Some(c) = v.cap_kg {
        children.push(tag("capKG", &[], TagContent::Text(&c.to_string())));
    }
    if let Some(c) = v.cap_m3 {
        children.push(tag("capM3", &[], TagContent::Text(&c.to_string())));
    }
    if let Some(prop) = &v.prop {
        children.push(build_prop(prop));
    }
    children.extend(v.condutor.iter().map(|c| {
        tag(
            "condutor",
            &[],
            TagContent::Children(vec![
                tag("xNome", &[], TagContent::Text(&c.x_nome)),
                tag("CPF", &[], TagContent::Text(&c.cpf)),
            ]),
        )
    }));
    children.push(tag("tpRod", &[], TagContent::Text(&v.tp_rod)));
    children.push(tag("tpCar", &[], TagContent::Text(&v.tp_car)));
    if let Some(uf) = &v.uf {
        children.push(tag("UF", &[], TagContent::Text(uf)));
    }
    tag("veicTracao", &[], TagContent::Children(children))
}

fn build_veic_reboque(v: &VeicReboque) -> String {
    let tara = v.tara.to_string();
    let cap_kg = v.cap_kg.to_string();
    let mut children = Vec::new();
    if let Some(ci) = &v.c_int {
        children.push(tag("cInt", &[], TagContent::Text(ci)));
    }
    children.push(tag("placa", &[], TagContent::Text(&v.placa)));
    if let Some(r) = &v.renavam {
        children.push(tag("RENAVAM", &[], TagContent::Text(r)));
    }
    children.push(tag("tara", &[], TagContent::Text(&tara)));
    children.push(tag("capKG", &[], TagContent::Text(&cap_kg)));
    if let Some(c) = v.cap_m3 {
        children.push(tag("capM3", &[], TagContent::Text(&c.to_string())));
    }
    // No XSD mdfeModalRodoviario_v3.00.xsd, <prop> precede <tpCar>.
    if let Some(prop) = &v.prop {
        children.push(build_prop(prop));
    }
    children.push(tag("tpCar", &[], TagContent::Text(&v.tp_car)));
    if let Some(uf) = &v.uf {
        children.push(tag("UF", &[], TagContent::Text(uf)));
    }
    tag("veicReboque", &[], TagContent::Children(children))
}

// ── infDoc ───────────────────────────────────────────────────────────────────

fn build_inf_doc(doc: &InfDoc) -> String {
    let children: Vec<String> = doc
        .inf_mun_descarga
        .iter()
        .map(|m| {
            let mut kids = vec![
                tag("cMunDescarga", &[], TagContent::Text(&m.c_mun)),
                tag("xMunDescarga", &[], TagContent::Text(&m.x_mun)),
            ];
            // Ordem exigida pelo XSD: infCTe, depois infNFe, depois infMDFeTransp.
            kids.extend(m.inf_cte.iter().map(build_inf_cte));
            kids.extend(m.inf_nfe.iter().map(build_inf_nfe));
            kids.extend(m.inf_mdfe.iter().map(build_inf_mdfe_transp));
            tag("infMunDescarga", &[], TagContent::Children(kids))
        })
        .collect();

    tag("infDoc", &[], TagContent::Children(children))
}

fn build_inf_cte(cte: &InfCte) -> String {
    let mut kids = vec![tag("chCTe", &[], TagContent::Text(&cte.ch_cte))];
    if let Some(seg) = &cte.seg_cod_barra {
        kids.push(tag("SegCodBarra", &[], TagContent::Text(seg)));
    }
    if let Some(ind) = &cte.ind_reentrega {
        kids.push(tag("indReentrega", &[], TagContent::Text(ind)));
    }
    kids.extend(cte.inf_unid_transp.iter().map(build_unid_transp));
    kids.extend(cte.peri.iter().map(build_peri));
    if let Some(ep) = &cte.inf_entrega_parcial {
        kids.push(tag(
            "infEntregaParcial",
            &[],
            TagContent::Children(vec![
                tag("qtdTotal", &[], TagContent::Text(&ep.qtd_total)),
                tag("qtdParcial", &[], TagContent::Text(&ep.qtd_parcial)),
            ]),
        ));
    }
    if let Some(pp) = &cte.prestacao_parcial
        && !pp.ch_nfe.is_empty()
    {
        kids.push(tag(
            "indPrestacaoParcial",
            &[],
            TagContent::Text(&pp.ind_prestacao_parcial),
        ));
        kids.extend(pp.ch_nfe.iter().map(|ch| {
            tag(
                "infNFePrestParcial",
                &[],
                TagContent::Children(vec![tag("chNFe", &[], TagContent::Text(ch))]),
            )
        }));
    }
    tag("infCTe", &[], TagContent::Children(kids))
}

fn build_inf_nfe(nfe: &InfNfe) -> String {
    let mut kids = vec![tag("chNFe", &[], TagContent::Text(&nfe.ch_nfe))];
    if let Some(seg) = &nfe.seg_cod_barra {
        kids.push(tag("SegCodBarra", &[], TagContent::Text(seg)));
    }
    if let Some(ind) = &nfe.ind_reentrega {
        kids.push(tag("indReentrega", &[], TagContent::Text(ind)));
    }
    kids.extend(nfe.inf_unid_transp.iter().map(build_unid_transp));
    kids.extend(nfe.peri.iter().map(build_peri));
    tag("infNFe", &[], TagContent::Children(kids))
}

fn build_inf_mdfe_transp(mdfe: &InfMdfeTransp) -> String {
    let mut kids = vec![tag("chMDFe", &[], TagContent::Text(&mdfe.ch_mdfe))];
    if let Some(ind) = &mdfe.ind_reentrega {
        kids.push(tag("indReentrega", &[], TagContent::Text(ind)));
    }
    kids.extend(mdfe.inf_unid_transp.iter().map(build_unid_transp));
    kids.extend(mdfe.peri.iter().map(build_peri));
    tag("infMDFeTransp", &[], TagContent::Children(kids))
}

fn build_unid_transp(ut: &UnidTransp) -> String {
    let mut kids = vec![
        tag("tpUnidTransp", &[], TagContent::Text(&ut.tp_unid_transp)),
        tag("idUnidTransp", &[], TagContent::Text(&ut.id_unid_transp)),
    ];
    kids.extend(ut.lac_unid_transp.iter().map(|l| {
        tag(
            "lacUnidTransp",
            &[],
            TagContent::Children(vec![tag("nLacre", &[], TagContent::Text(l))]),
        )
    }));
    kids.extend(ut.inf_unid_carga.iter().map(build_unid_carga));
    if let Some(q) = &ut.qtd_rat {
        kids.push(tag("qtdRat", &[], TagContent::Text(q)));
    }
    tag("infUnidTransp", &[], TagContent::Children(kids))
}

fn build_unid_carga(uc: &UnidCarga) -> String {
    let mut kids = vec![
        tag("tpUnidCarga", &[], TagContent::Text(&uc.tp_unid_carga)),
        tag("idUnidCarga", &[], TagContent::Text(&uc.id_unid_carga)),
    ];
    kids.extend(uc.lac_unid_carga.iter().map(|l| {
        tag(
            "lacUnidCarga",
            &[],
            TagContent::Children(vec![tag("nLacre", &[], TagContent::Text(l))]),
        )
    }));
    if let Some(q) = &uc.qtd_rat {
        kids.push(tag("qtdRat", &[], TagContent::Text(q)));
    }
    tag("infUnidCarga", &[], TagContent::Children(kids))
}

fn build_peri(p: &Peri) -> String {
    let mut kids = vec![tag("nONU", &[], TagContent::Text(&p.n_onu))];
    if let Some(v) = &p.x_nome_ae {
        kids.push(tag("xNomeAE", &[], TagContent::Text(v)));
    }
    if let Some(v) = &p.x_cla_risco {
        kids.push(tag("xClaRisco", &[], TagContent::Text(v)));
    }
    if let Some(v) = &p.gr_emb {
        kids.push(tag("grEmb", &[], TagContent::Text(v)));
    }
    kids.push(tag("qTotProd", &[], TagContent::Text(&p.q_tot_prod)));
    if let Some(v) = &p.q_vol_tipo {
        kids.push(tag("qVolTipo", &[], TagContent::Text(v)));
    }
    tag("peri", &[], TagContent::Children(kids))
}

// ── seg ──────────────────────────────────────────────────────────────────────

fn build_seg(s: &Seg) -> String {
    let mut resp_kids = vec![tag("respSeg", &[], TagContent::Text(&s.inf_resp.resp_seg))];
    if let Some(doc) = &s.inf_resp.tax_id {
        resp_kids.push(tag(tax_id_tag(doc), &[], TagContent::Text(doc)));
    }
    let mut kids = vec![tag("infResp", &[], TagContent::Children(resp_kids))];
    if let Some(seg) = &s.inf_seg {
        kids.push(tag(
            "infSeg",
            &[],
            TagContent::Children(vec![
                tag("xSeg", &[], TagContent::Text(&seg.x_seg)),
                tag("CNPJ", &[], TagContent::Text(&seg.cnpj)),
            ]),
        ));
    }
    if let Some(apol) = &s.n_apol {
        kids.push(tag("nApol", &[], TagContent::Text(apol)));
    }
    kids.extend(
        s.n_aver
            .iter()
            .map(|aver| tag("nAver", &[], TagContent::Text(aver))),
    );
    tag("seg", &[], TagContent::Children(kids))
}

// ── prodPred ─────────────────────────────────────────────────────────────────

fn build_prod_pred(pp: &ProdPred) -> String {
    let mut kids = vec![
        tag("tpCarga", &[], TagContent::Text(&pp.tp_carga)),
        tag("xProd", &[], TagContent::Text(&pp.x_prod)),
    ];
    if let Some(ean) = &pp.c_ean {
        kids.push(tag("cEAN", &[], TagContent::Text(ean)));
    }
    if let Some(ncm) = &pp.ncm {
        kids.push(tag("NCM", &[], TagContent::Text(ncm)));
    }
    if let Some(lot) = &pp.inf_lotacao {
        kids.push(tag(
            "infLotacao",
            &[],
            TagContent::Children(vec![
                build_local_lotacao("infLocalCarrega", &lot.inf_local_carrega),
                build_local_lotacao("infLocalDescarrega", &lot.inf_local_descarrega),
            ]),
        ));
    }
    tag("prodPred", &[], TagContent::Children(kids))
}

fn build_local_lotacao(wrapper: &str, local: &LocalLotacao) -> String {
    let kids = match local {
        LocalLotacao::Cep { cep } => vec![tag("CEP", &[], TagContent::Text(cep))],
        LocalLotacao::Coordenadas {
            latitude,
            longitude,
        } => vec![
            tag("latitude", &[], TagContent::Text(latitude)),
            tag("longitude", &[], TagContent::Text(longitude)),
        ],
    };
    tag(wrapper, &[], TagContent::Children(kids))
}

// ── tot ──────────────────────────────────────────────────────────────────────

fn build_tot(tot: &Tot) -> String {
    let mut children = Vec::new();
    if let Some(q) = tot.q_cte {
        children.push(tag("qCTe", &[], TagContent::Text(&q.to_string())));
    }
    if let Some(q) = tot.q_nfe {
        children.push(tag("qNFe", &[], TagContent::Text(&q.to_string())));
    }
    if let Some(q) = tot.q_mdfe {
        children.push(tag("qMDFe", &[], TagContent::Text(&q.to_string())));
    }
    children.push(tag(
        "vCarga",
        &[],
        TagContent::Text(&format!("{:.2}", tot.v_carga)),
    ));
    children.push(tag("cUnid", &[], TagContent::Text(&tot.c_unid)));
    children.push(tag(
        "qCarga",
        &[],
        TagContent::Text(&format!("{:.4}", tot.q_carga)),
    ));
    tag("tot", &[], TagContent::Children(children))
}

// ── infAdic ──────────────────────────────────────────────────────────────────

fn build_inf_adic(adic: &InfAdic) -> String {
    let mut children = Vec::new();
    if let Some(f) = &adic.inf_ad_fisco {
        children.push(tag("infAdFisco", &[], TagContent::Text(f)));
    }
    if let Some(c) = &adic.inf_cpl {
        children.push(tag("infCpl", &[], TagContent::Text(c)));
    }
    tag("infAdic", &[], TagContent::Children(children))
}

// ── infRespTec / infPAA ──────────────────────────────────────────────────────

fn build_inf_resp_tec(r: &InfRespTec) -> Result<String, FiscalError> {
    let mut kids = vec![
        tag("CNPJ", &[], TagContent::Text(&r.cnpj)),
        tag("xContato", &[], TagContent::Text(&r.x_contato)),
        tag("email", &[], TagContent::Text(&r.email)),
        tag("fone", &[], TagContent::Text(&r.fone)),
    ];
    match (&r.id_csrt, &r.hash_csrt) {
        (Some(id), Some(hash)) => {
            kids.push(tag("idCSRT", &[], TagContent::Text(id)));
            kids.push(tag("hashCSRT", &[], TagContent::Text(hash)));
        }
        (None, None) => {}
        _ => {
            return Err(FiscalError::XmlGeneration(
                "Em <infRespTec>, idCSRT e hashCSRT devem ser informados juntos".to_string(),
            ));
        }
    }
    Ok(tag("infRespTec", &[], TagContent::Children(kids)))
}

fn build_inf_paa(paa: &InfPaa) -> String {
    let rsa_key = tag(
        "RSAKeyValue",
        &[],
        TagContent::Children(vec![
            tag(
                "Modulus",
                &[],
                TagContent::Text(&paa.paa_signature.rsa_key_value.modulus),
            ),
            tag(
                "Exponent",
                &[],
                TagContent::Text(&paa.paa_signature.rsa_key_value.exponent),
            ),
        ]),
    );
    let sig = tag(
        "PAASignature",
        &[],
        TagContent::Children(vec![
            tag(
                "SignatureValue",
                &[],
                TagContent::Text(&paa.paa_signature.signature_value),
            ),
            rsa_key,
        ]),
    );
    tag(
        "infPAA",
        &[],
        TagContent::Children(vec![
            tag("CNPJPAA", &[], TagContent::Text(&paa.cnpj_paa)),
            sig,
        ]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiscal_core::{FiscalDate, FiscalDateTime, FiscalOffset};

    fn brt(h: i8, min: i8) -> FiscalDateTime {
        FiscalDateTime::from_local(
            FiscalDate::new(2026, 6, 4).unwrap(),
            h,
            min,
            0,
            0,
            FiscalOffset::west(3).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn format_datetime_preserves_instant_across_uf_offsets() {
        let dt = brt(9, 30);
        let out = format_datetime_mdfe(&dt, "AM");
        assert_eq!(out, "2026-06-04T08:30:00-04:00");
    }

    #[test]
    fn format_datetime_same_zone_unchanged() {
        let dt = brt(12, 0);
        let out = format_datetime_mdfe(&dt, "SP");
        assert_eq!(out, "2026-06-04T12:00:00-03:00");
    }

    #[test]
    fn format_datetime_ac_offset() {
        let dt = brt(10, 0);
        let out = format_datetime_mdfe(&dt, "AC");
        assert_eq!(out, "2026-06-04T08:00:00-05:00");
    }
}
