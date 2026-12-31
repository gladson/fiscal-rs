//! Grupos do leiaute PL_010: IBS, CBS, Imposto Seletivo e campos que os acompanham.

use super::node::XmlNode;
use crate::FiscalError;
use crate::newtypes::Cents;
use crate::tax_ibs_cbs::{
    GAjusteCompetData, GAlcZfmCbsData, GCbsData, GCredPresIbsZfmData, GCredPresOperData,
    GDevTribData, GDifData, GEstornoCredData, GIbsCbsData, GIbsCbsMonoData, GIbsCredPresData,
    GIbsMunData, GIbsUfData, GMonoDifData, GMonoPadraoData, GMonoRetData, GMonoRetenData,
    GRedBcData, GRedData, GTransfCredData, GTribCompraGovData, GTribRegularData, GTribSnData,
    GTributoSnData, IbsCbsData, IbsCbsTotData, IsTotData,
};
use crate::tax_is::IsData;
use crate::types::{
    CompraGovData, IdentProdData, InvoiceItemData, PagAntecipadoData, PgtoVincData,
    ValorLiquidoData,
};

pub(super) fn compra_gov(node: &XmlNode) -> Result<CompraGovData, FiscalError> {
    Ok(CompraGovData {
        tp_ente_gov: node.required("tpEnteGov")?,
        p_redutor: node.required("pRedutor")?,
        tp_oper_gov: node.required("tpOperGov")?,
        ref_dfe_ant: node
            .children_named("refDFeAnt")
            .map(|n| n.text().to_owned())
            .collect(),
    })
}

/// No cabeçalho, as chaves vão direto em `gPagAntecipado/refNFe`.
pub(super) fn pag_antecipado_nota(node: &XmlNode) -> PagAntecipadoData {
    let keys = node.children_named("refNFe");
    PagAntecipadoData {
        ref_nfe: keys.map(|n| n.text().to_owned()).collect(),
    }
}

/// No item, cada chave tem o seu grupo: `gPagAntecipado/gRefNFe/refNFe`.
pub(super) fn pag_antecipado_item(node: &XmlNode) -> PagAntecipadoData {
    let keys = node.children_named("gRefNFe");
    PagAntecipadoData {
        ref_nfe: keys.filter_map(|g| g.string("refNFe")).collect(),
    }
}

pub(super) fn pgto_vinc(inf: &XmlNode) -> Result<Vec<PgtoVincData>, FiscalError> {
    let Some(group) = inf.child("gPgtoVinc") else {
        return Ok(Vec::new());
    };
    let payments = group.children_named("gPgto").map(|p| {
        Ok(PgtoVincData {
            id_transacao: p
                .attr("idTransacao")
                .ok_or_else(|| p.missing("@idTransacao"))?
                .to_owned(),
            tp_meio_pgto: p.required("tpMeioPgto")?,
            cnpj_receb: p.required("CNPJReceb")?,
            cnpj_base_psp: p.required("CNPJBasePSP")?,
        })
    });
    payments.collect()
}

pub(super) fn is_tot(node: &XmlNode) -> Result<IsTotData, FiscalError> {
    Ok(IsTotData {
        v_is: node.required("vIS")?,
    })
}

pub(super) fn ibs_cbs_tot(node: &XmlNode) -> IbsCbsTotData {
    let at = |path: &[&str]| node.path(path).map(|n| n.text().to_owned());
    IbsCbsTotData {
        v_bc_ibs_cbs: node.string("vBCIBSCBS").unwrap_or_default(),
        g_ibs_uf_v_dif: at(&["gIBS", "gIBSUF", "vDif"]),
        g_ibs_uf_v_dev_trib: at(&["gIBS", "gIBSUF", "vDevTrib"]),
        g_ibs_uf_v_ibs_uf: at(&["gIBS", "gIBSUF", "vIBSUF"]),
        g_ibs_mun_v_dif: at(&["gIBS", "gIBSMun", "vDif"]),
        g_ibs_mun_v_dev_trib: at(&["gIBS", "gIBSMun", "vDevTrib"]),
        g_ibs_mun_v_ibs_mun: at(&["gIBS", "gIBSMun", "vIBSMun"]),
        g_ibs_v_ibs: at(&["gIBS", "vIBS"]),
        g_ibs_v_cred_pres: at(&["gIBS", "vCredPres"]),
        g_ibs_v_cred_pres_cond_sus: at(&["gIBS", "vCredPresCondSus"]),
        g_cbs_v_dif: at(&["gCBS", "vDif"]),
        g_cbs_v_dev_trib: at(&["gCBS", "vDevTrib"]),
        g_cbs_v_cbs: at(&["gCBS", "vCBS"]),
        g_cbs_v_cred_pres: at(&["gCBS", "vCredPres"]),
        g_cbs_v_cred_pres_cond_sus: at(&["gCBS", "vCredPresCondSus"]),
        g_mono_v_ibs_mono: at(&["gMono", "vIBSMono"]),
        g_mono_v_cbs_mono: at(&["gMono", "vCBSMono"]),
        g_mono_v_ibs_mono_reten: at(&["gMono", "vIBSMonoReten"]),
        g_mono_v_cbs_mono_reten: at(&["gMono", "vCBSMonoReten"]),
        g_mono_v_ibs_mono_ret: at(&["gMono", "vIBSMonoRet"]),
        g_mono_v_cbs_mono_ret: at(&["gMono", "vCBSMonoRet"]),
        g_estorno_cred_v_ibs_est_cred: at(&["gEstornoCred", "vIBSEstCred"]),
        g_estorno_cred_v_cbs_est_cred: at(&["gEstornoCred", "vCBSEstCred"]),
        g_trib_sn_v_ibs_sn: at(&["gTribSN", "vIBSSN"]),
        g_trib_sn_v_cbs_sn: at(&["gTribSN", "vCBSSN"]),
    }
}

/// `vNFTot` do XML. Se há `IBSCBSTot` sem `vNFTot`, devolve zero: é como a emissão omite o campo.
pub(super) fn v_nf_tot(total: &XmlNode) -> Result<Option<Cents>, FiscalError> {
    let absent = total.child("IBSCBSTot").map(|_| Cents(0));
    Ok(total.cents("vNFTot")?.or(absent))
}

/// Campos novos de `prod`.
pub(super) fn read_prod(item: &mut InvoiceItemData, prod: &XmlNode) -> Result<(), FiscalError> {
    item.n_dpi = prod.string("nDPI");
    item.valor_liquido = prod
        .cents("vProdLiq")?
        .map(|v_prod_liq| {
            Ok::<_, FiscalError>(ValorLiquidoData {
                v_un_com_liq: prod.required("vUnComLiq")?,
                v_prod_liq,
            })
        })
        .transpose()?;
    item.c_ativ_sn = prod.string("cAtivSN");
    item.ident_prod = prod.child("identProd").map(|i| IdentProdData {
        tp_ident_prod: i.string("tpIdentProd"),
        c_ident_prod: i
            .children_named("cIdentProd")
            .map(|c| c.text().to_owned())
            .collect(),
        ind_automotor: i.value("indAutomotor").map(|v| v == "1"),
    });
    Ok(())
}

/// Grupos `IS` e `IBSCBS` de `imposto`.
pub(super) fn read_taxes(item: &mut InvoiceItemData, imposto: &XmlNode) -> Result<(), FiscalError> {
    item.is_data = imposto.child("IS").map(selective_tax).transpose()?;
    item.ibs_cbs = imposto.child("IBSCBS").map(ibs_cbs).transpose()?;
    Ok(())
}

fn selective_tax(node: &XmlNode) -> Result<IsData, FiscalError> {
    Ok(IsData {
        cst_is: node.required("CSTIS")?,
        c_class_trib_is: node.required("cClassTribIS")?,
        v_bc_is: node.string("vBCIS"),
        p_is: node.string("pIS"),
        p_is_espec: node.string("pISEspec"),
        u_trib: node.string("uTrib"),
        q_trib: node.string("qTrib"),
        v_is: node.string("vIS").unwrap_or_default(),
    })
}

fn ibs_cbs(node: &XmlNode) -> Result<IbsCbsData, FiscalError> {
    let ad_valorem = node.child("gIBSCBS");
    // Dentro de `gIBSCBS` no leiaute; a emissão também os aceita soltos em `IBSCBS`.
    let nested = |name: &str| {
        ad_valorem
            .and_then(|g| g.child(name))
            .or_else(|| node.child(name))
    };
    Ok(IbsCbsData {
        cst: node.required("CST")?,
        c_class_trib: node.required("cClassTrib")?,
        ind_doacao: node.value("indDoacao") == Some("1"),
        g_ibs_cbs: ad_valorem.map(g_ibs_cbs).transpose()?,
        g_trib_regular: nested("gTribRegular").map(regular).transpose()?,
        g_trib_compra_gov: nested("gTribCompraGov")
            .map(government_purchase)
            .transpose()?,
        g_ibs_cbs_mono: node.child("gIBSCBSMono").map(mono).transpose()?,
        g_transf_cred: node
            .child("gTransfCred")
            .map(|g| {
                Ok::<_, FiscalError>(GTransfCredData {
                    compet_apur: g.string("competApur"),
                    v_ibs: g.required("vIBS")?,
                    v_cbs: g.required("vCBS")?,
                })
            })
            .transpose()?,
        g_cred_pres_ibs_zfm: node
            .child("gCredPresIBSZFM")
            .map(|g| {
                Ok::<_, FiscalError>(GCredPresIbsZfmData {
                    compet_apur: g.string("competApur"),
                    tp_cred_pres_ibs_zfm: g.required("tpCredPresIBSZFM")?,
                    v_cred_pres_ibs_zfm: g.string("vCredPresIBSZFM").unwrap_or_default(),
                })
            })
            .transpose()?,
        g_ajuste_compet: node
            .child("gAjusteCompet")
            .map(|g| {
                Ok::<_, FiscalError>(GAjusteCompetData {
                    compet_apur: g.required("competApur")?,
                    v_ibs: g.required("vIBS")?,
                    v_cbs: g.required("vCBS")?,
                })
            })
            .transpose()?,
        g_estorno_cred: node
            .child("gEstornoCred")
            .map(|g| {
                Ok::<_, FiscalError>(GEstornoCredData {
                    v_ibs_est_cred: g.required("vIBSEstCred")?,
                    v_cbs_est_cred: g.required("vCBSEstCred")?,
                    d_perda: g.string("dPerda"),
                })
            })
            .transpose()?,
        g_cred_pres_oper: node
            .child("gCredPresOper")
            .map(presumed_credit)
            .transpose()?,
        g_trib_sn: node.child("gTribSN").map(simples).transpose()?,
    })
}

fn g_ibs_cbs(node: &XmlNode) -> Result<GIbsCbsData, FiscalError> {
    let uf = node.required_child("gIBSUF")?;
    let mun = node.required_child("gIBSMun")?;
    let cbs = node.required_child("gCBS")?;
    Ok(GIbsCbsData {
        v_bc: node.required("vBC")?,
        g_red_bc: node.child("gRedBC").map(|g| GRedBcData {
            v_red_bc_ibs: g.string("vRedBCIBS"),
            v_red_bc_cbs: g.string("vRedBCCBS"),
        }),
        g_ibs_uf: GIbsUfData {
            p_ibs_uf: uf.required("pIBSUF")?,
            g_dif: deferral(uf)?,
            g_dev_trib: refund(uf)?,
            g_red: reduction(uf)?,
            v_ibs_uf: uf.required("vIBSUF")?,
        },
        g_ibs_mun: GIbsMunData {
            p_ibs_mun: mun.required("pIBSMun")?,
            g_dif: deferral(mun)?,
            g_dev_trib: refund(mun)?,
            g_red: reduction(mun)?,
            v_ibs_mun: mun.required("vIBSMun")?,
        },
        v_ibs: node.string("vIBS"),
        g_cbs: GCbsData {
            p_cbs: cbs.required("pCBS")?,
            ind_transicao_408: cbs.value("indTransicao408") == Some("1"),
            g_dif: deferral(cbs)?,
            g_dev_trib: refund(cbs)?,
            g_red: reduction(cbs)?,
            g_alc_zfm_cbs: cbs
                .child("gALCZFMCBS")
                .map(|g| {
                    Ok::<_, FiscalError>(GAlcZfmCbsData {
                        tp_alc_zfm_cbs: g.required("tpALCZFMCBS")?,
                        n_proc_suframa: g.string("nProcSuframa"),
                        p_aliq_efet_reg_cbs: g.required("pAliqEfetRegCBS")?,
                        v_trib_reg_cbs: g.required("vTribRegCBS")?,
                    })
                })
                .transpose()?,
            v_cbs: cbs.required("vCBS")?,
        },
    })
}

fn deferral(node: &XmlNode) -> Result<Option<GDifData>, FiscalError> {
    node.child("gDif")
        .map(|g| {
            Ok(GDifData {
                p_dif: g.required("pDif")?,
                v_dif: g.required("vDif")?,
            })
        })
        .transpose()
}

fn refund(node: &XmlNode) -> Result<Option<GDevTribData>, FiscalError> {
    node.child("gDevTrib")
        .map(|g| {
            Ok(GDevTribData {
                p_dev_trib: g.string("pDevTrib"),
                v_dev_trib: g.required("vDevTrib")?,
            })
        })
        .transpose()
}

fn reduction(node: &XmlNode) -> Result<Option<GRedData>, FiscalError> {
    node.child("gRed")
        .map(|g| {
            Ok(GRedData {
                p_red_aliq: g.required("pRedAliq")?,
                p_aliq_efet: g.required("pAliqEfet")?,
            })
        })
        .transpose()
}

fn regular(g: &XmlNode) -> Result<GTribRegularData, FiscalError> {
    Ok(GTribRegularData {
        cst_reg: g.required("CSTReg")?,
        c_class_trib_reg: g.required("cClassTribReg")?,
        p_aliq_efet_reg_ibs_uf: g.required("pAliqEfetRegIBSUF")?,
        v_trib_reg_ibs_uf: g.required("vTribRegIBSUF")?,
        p_aliq_efet_reg_ibs_mun: g.required("pAliqEfetRegIBSMun")?,
        v_trib_reg_ibs_mun: g.required("vTribRegIBSMun")?,
        p_aliq_efet_reg_cbs: g.required("pAliqEfetRegCBS")?,
        v_trib_reg_cbs: g.required("vTribRegCBS")?,
    })
}

fn government_purchase(g: &XmlNode) -> Result<GTribCompraGovData, FiscalError> {
    Ok(GTribCompraGovData {
        p_aliq_ibs_uf: g.required("pAliqIBSUF")?,
        v_trib_ibs_uf: g.required("vTribIBSUF")?,
        p_aliq_ibs_mun: g.required("pAliqIBSMun")?,
        v_trib_ibs_mun: g.required("vTribIBSMun")?,
        p_aliq_cbs: g.required("pAliqCBS")?,
        v_trib_cbs: g.required("vTribCBS")?,
    })
}

fn mono(node: &XmlNode) -> Result<GIbsCbsMonoData, FiscalError> {
    let padrao = node.child("gMonoPadrao").map(|g| {
        Ok::<_, FiscalError>(GMonoPadraoData {
            q_bc_mono: g.required("qBCMono")?,
            ad_rem_ibs: g.required("adRemIBS")?,
            ad_rem_cbs: g.required("adRemCBS")?,
            v_ibs_mono: g.required("vIBSMono")?,
            v_cbs_mono: g.required("vCBSMono")?,
        })
    });
    let reten = node.child("gMonoReten").map(|g| {
        Ok::<_, FiscalError>(GMonoRetenData {
            q_bc_mono_reten: g.required("qBCMonoReten")?,
            ad_rem_ibs_reten: g.required("adRemIBSReten")?,
            v_ibs_mono_reten: g.required("vIBSMonoReten")?,
            ad_rem_cbs_reten: g.required("adRemCBSReten")?,
            v_cbs_mono_reten: g.required("vCBSMonoReten")?,
        })
    });
    let ret = node.child("gMonoRet").map(|g| {
        Ok::<_, FiscalError>(GMonoRetData {
            q_bc_mono_ret: g.required("qBCMonoRet")?,
            ad_rem_ibs_ret: g.required("adRemIBSRet")?,
            v_ibs_mono_ret: g.required("vIBSMonoRet")?,
            ad_rem_cbs_ret: g.required("adRemCBSRet")?,
            v_cbs_mono_ret: g.required("vCBSMonoRet")?,
        })
    });
    let dif = node.child("gMonoDif").map(|g| {
        Ok::<_, FiscalError>(GMonoDifData {
            p_dif_ibs: g.required("pDifIBS")?,
            v_ibs_mono_dif: g.required("vIBSMonoDif")?,
            p_dif_cbs: g.required("pDifCBS")?,
            v_cbs_mono_dif: g.required("vCBSMonoDif")?,
        })
    });
    Ok(GIbsCbsMonoData {
        g_mono_padrao: padrao.transpose()?,
        g_mono_reten: reten.transpose()?,
        g_mono_ret: ret.transpose()?,
        g_mono_dif: dif.transpose()?,
        v_tot_ibs_mono_item: node.required("vTotIBSMonoItem")?,
        v_tot_cbs_mono_item: node.required("vTotCBSMonoItem")?,
    })
}

fn presumed_credit(node: &XmlNode) -> Result<GCredPresOperData, FiscalError> {
    let credit = |name: &str| {
        node.child(name)
            .map(|g| {
                Ok::<_, FiscalError>(GIbsCredPresData {
                    p_cred_pres: g.required("pCredPres")?,
                    v_cred_pres: g.string("vCredPres"),
                    v_cred_pres_cond_sus: g.string("vCredPresCondSus"),
                })
            })
            .transpose()
    };
    Ok(GCredPresOperData {
        v_bc_cred_pres: node.required("vBCCredPres")?,
        c_cred_pres: node.required("cCredPres")?,
        x_dec_pag: node.string("xDecPag"),
        g_ibs_cred_pres: credit("gIBSCredPres")?,
        g_cbs_cred_pres: credit("gCBSCredPres")?,
    })
}

fn simples(node: &XmlNode) -> Result<GTribSnData, FiscalError> {
    let tax = |g: &XmlNode, rate: &str, amount: &str| {
        Ok::<_, FiscalError>(GTributoSnData {
            aliquota: g.required(rate)?,
            valor: g.required(amount)?,
        })
    };
    Ok(GTribSnData {
        g_ibs_sn: node
            .child("gIBSSN")
            .map(|g| tax(g, "pIBSSN", "vIBSSN"))
            .transpose()?,
        g_cbs_sn: tax(node.required_child("gCBSSN")?, "pCBSSN", "vCBSSN")?,
    })
}
