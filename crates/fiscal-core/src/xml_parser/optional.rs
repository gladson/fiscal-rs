//! Transporte, cobrança, pagamento, informações adicionais e demais grupos opcionais.

use super::header::tax_id;
use super::node::XmlNode;
use crate::FiscalError;
use crate::newtypes::{Cents, IbgeCode, Rate};
use crate::types::{
    AdditionalInfo, AgropecuarioData, AgropecuarioDefensivoData, AgropecuarioGuiaData,
    AuthorizedXml, BillingData, BillingInvoice, CanaData, CarrierData, ContingencyData, DeducData,
    ExportData, FieldText, ForDiaData, Installment, IntermediaryData, IssqnTotData,
    PaymentCardDetail, PaymentData, ProcessRef, PurchaseData, RetTribData, RetainedIcmsTransp,
    TechResponsibleData, TransportData, VehicleData, VolumeData,
};

/// `Some` só quando o grupo ocorre ao menos uma vez.
fn non_empty<T>(list: Vec<T>) -> Option<Vec<T>> {
    (!list.is_empty()).then_some(list)
}

pub(super) fn transport(transp: &XmlNode) -> Result<TransportData, FiscalError> {
    let trailers = transp
        .children_named("reboque")
        .map(vehicle)
        .collect::<Result<_, _>>()?;
    let volumes = transp
        .children_named("vol")
        .map(volume)
        .collect::<Result<_, _>>()?;
    Ok(TransportData {
        freight_mode: transp.required("modFrete")?,
        carrier: transp.child("transporta").map(|c| CarrierData {
            tax_id: tax_id(c),
            name: c.string("xNome"),
            state_tax_id: c.string("IE"),
            state_code: c.string("UF"),
            address: c.string("xEnder"),
            municipality: c.string("xMun"),
        }),
        vehicle: transp.child("veicTransp").map(vehicle).transpose()?,
        trailers: non_empty(trailers),
        volumes: non_empty(volumes),
        retained_icms: transp.child("retTransp").map(retained_icms).transpose()?,
        vagao: transp.string("vagao"),
        balsa: transp.string("balsa"),
    })
}

fn vehicle(node: &XmlNode) -> Result<VehicleData, FiscalError> {
    Ok(VehicleData {
        plate: node.required("placa")?,
        state_code: node.string("UF").unwrap_or_default(),
        rntc: node.string("RNTC"),
    })
}

fn retained_icms(node: &XmlNode) -> Result<RetainedIcmsTransp, FiscalError> {
    Ok(RetainedIcmsTransp {
        v_serv: node.required_cents("vServ")?,
        v_bc_ret: node.required_cents("vBCRet")?,
        p_icms_ret: node.rate("pICMSRet")?.unwrap_or(Rate(0)),
        v_icms_ret: node.required_cents("vICMSRet")?,
        cfop: node.required("CFOP")?,
        city_code: IbgeCode(node.required("cMunFG")?),
    })
}

fn volume(node: &XmlNode) -> Result<VolumeData, FiscalError> {
    let seals = node.children_named("lacres");
    Ok(VolumeData {
        quantity: node.parse_value("qVol")?,
        species: node.string("esp"),
        brand: node.string("marca"),
        number: node.string("nVol"),
        net_weight: node.quantity("pesoL")?,
        gross_weight: node.quantity("pesoB")?,
        seals: non_empty(seals.filter_map(|l| l.string("nLacre")).collect()),
    })
}

pub(super) fn billing(cobr: &XmlNode) -> Result<BillingData, FiscalError> {
    let invoice = cobr.child("fat").map(|fat| {
        let original = fat.cents("vOrig")?;
        let net = fat.cents("vLiq")?;
        Ok::<_, FiscalError>(BillingInvoice {
            number: fat.string("nFat").unwrap_or_default(),
            original_value: original.or(net).unwrap_or(Cents(0)),
            discount_value: fat.cents("vDesc")?,
            net_value: net.or(original).unwrap_or(Cents(0)),
        })
    });
    let installments = cobr
        .children_named("dup")
        .map(|dup| {
            Ok(Installment {
                number: dup.string("nDup").unwrap_or_default(),
                due_date: dup.string("dVenc").unwrap_or_default(),
                value: dup.required_cents("vDup")?,
            })
        })
        .collect::<Result<_, FiscalError>>()?;
    Ok(BillingData {
        invoice: invoice.transpose()?,
        installments: non_empty(installments),
    })
}

type Payments = (Vec<PaymentData>, Option<Vec<PaymentCardDetail>>);

/// Lê `detPag`. Os dados de cartão ficam alinhados, por posição, com os pagamentos.
pub(super) fn payments(pag: Option<&XmlNode>) -> Result<Payments, FiscalError> {
    let Some(pag) = pag else {
        return Ok((Vec::new(), None));
    };
    let mut payments = Vec::new();
    let mut cards = Vec::new();
    let mut any_card = false;
    for det in pag.children_named("detPag") {
        payments.push(PaymentData {
            method: det.required("tPag")?,
            amount: det.required_cents("vPag")?,
            ind_pag: det.string("indPag"),
            x_pag: det.string("xPag"),
            d_pag: det.string("dPag"),
            cnpj_pag: det.string("CNPJPag"),
            uf_pag: det.string("UFPag"),
        });
        let card = det.child("card");
        any_card |= card.is_some();
        let field = |name: &str| card.and_then(|c| c.string(name));
        cards.push(PaymentCardDetail {
            integ_type: field("tpIntegra"),
            card_tax_id: field("CNPJ"),
            card_brand: field("tBand"),
            auth_code: field("cAut"),
            cnpj_receb: field("CNPJReceb"),
            id_term_pag: field("idTermPag"),
        });
    }
    Ok((payments, any_card.then_some(cards)))
}

pub(super) fn authorized(inf: &XmlNode) -> Option<Vec<AuthorizedXml>> {
    let entries = inf.children_named("autXML").filter_map(tax_id);
    non_empty(entries.map(|tax_id| AuthorizedXml { tax_id }).collect())
}

fn observations(node: &XmlNode, name: &str) -> Result<Option<Vec<FieldText>>, FiscalError> {
    let list = node
        .children_named(name)
        .map(|obs| {
            Ok(FieldText {
                field: obs
                    .attr("xCampo")
                    .ok_or_else(|| obs.missing("@xCampo"))?
                    .to_owned(),
                text: obs.required("xTexto")?,
            })
        })
        .collect::<Result<_, FiscalError>>()?;
    Ok(non_empty(list))
}

/// Lê `infAdic`. Devolve `None` se o grupo só tiver o aviso de contingência.
pub(super) fn additional_info(
    node: &XmlNode,
    contingency: Option<&ContingencyData>,
) -> Result<Option<AdditionalInfo>, FiscalError> {
    let processes = node
        .children_named("procRef")
        .map(|p| {
            Ok(ProcessRef {
                number: p.required("nProc")?,
                origin: p.required("indProc")?,
                tp_ato: p.string("tpAto"),
            })
        })
        .collect::<Result<_, FiscalError>>()?;
    let info = AdditionalInfo {
        taxpayer_note: node
            .string("infCpl")
            .and_then(|note| without_contingency_notice(note, contingency)),
        tax_authority_note: node.string("infAdFisco"),
        contributor_obs: observations(node, "obsCont")?,
        fiscal_obs: observations(node, "obsFisco")?,
        process_refs: non_empty(processes),
    };
    let empty = info.taxpayer_note.is_none()
        && info.tax_authority_note.is_none()
        && info.contributor_obs.is_none()
        && info.fiscal_obs.is_none()
        && info.process_refs.is_none();
    Ok((!empty).then_some(info))
}

/// Tira o aviso que a emissão põe no início de `infCpl`, para ele não dobrar ao emitir de novo.
fn without_contingency_notice(
    note: String,
    contingency: Option<&ContingencyData>,
) -> Option<String> {
    let Some(contingency) = contingency else {
        return Some(note);
    };
    let notice = format!(
        "Emitida em contingencia ({}). Motivo: {}",
        contingency.contingency_type.as_str(),
        contingency.reason
    );
    match note.strip_prefix(&notice) {
        Some("") => None,
        Some(rest) => match rest.strip_prefix("; ") {
            Some(rest) => Some(rest.to_owned()),
            None => Some(note),
        },
        None => Some(note),
    }
}

pub(super) fn intermediary(node: &XmlNode) -> Result<IntermediaryData, FiscalError> {
    Ok(IntermediaryData {
        tax_id: node.required("CNPJ")?,
        id_cad_int_tran: node.string("idCadIntTran"),
    })
}

pub(super) fn ret_trib(node: &XmlNode) -> Result<RetTribData, FiscalError> {
    Ok(RetTribData {
        v_ret_pis: node.cents("vRetPIS")?,
        v_ret_cofins: node.cents("vRetCOFINS")?,
        v_ret_csll: node.cents("vRetCSLL")?,
        v_bc_irrf: node.cents("vBCIRRF")?,
        v_irrf: node.cents("vIRRF")?,
        v_bc_ret_prev: node.cents("vBCRetPrev")?,
        v_ret_prev: node.cents("vRetPrev")?,
    })
}

pub(super) fn tech_responsible(node: &XmlNode) -> Result<TechResponsibleData, FiscalError> {
    Ok(TechResponsibleData {
        tax_id: node.required("CNPJ")?,
        contact: node.required("xContato")?,
        email: node.required("email")?,
        phone: node.string("fone"),
        csrt: None,
        csrt_id: node.string("idCSRT"),
    })
}

pub(super) fn purchase(node: &XmlNode) -> PurchaseData {
    PurchaseData {
        order_number: node.string("xPed"),
        contract_number: node.string("xCont"),
        purchase_note: node.string("xNEmp"),
    }
}

pub(super) fn export(node: &XmlNode) -> Result<ExportData, FiscalError> {
    Ok(ExportData {
        exit_state: node.required("UFSaidaPais")?,
        export_location: node.required("xLocExporta")?,
        dispatch_location: node.string("xLocDespacho"),
    })
}

pub(super) fn issqn_tot(node: &XmlNode) -> Result<IssqnTotData, FiscalError> {
    Ok(IssqnTotData {
        v_serv: node.cents("vServ")?,
        v_bc: node.cents("vBC")?,
        v_iss: node.cents("vISS")?,
        v_pis: node.cents("vPIS")?,
        v_cofins: node.cents("vCOFINS")?,
        d_compet: node.required("dCompet")?,
        v_deducao: node.cents("vDeducao")?,
        v_outro: node.cents("vOutro")?,
        v_desc_incond: node.cents("vDescIncond")?,
        v_desc_cond: node.cents("vDescCond")?,
        v_iss_ret: node.cents("vISSRet")?,
        c_reg_trib: node.string("cRegTrib"),
    })
}

pub(super) fn cana(node: &XmlNode) -> Result<CanaData, FiscalError> {
    // As quantidades vão no XML com 10 casas, e o modelo as guarda com duas.
    let quantity = |n: &XmlNode, name: &str| n.rounded_cents(name)?.ok_or_else(|| n.missing(name));
    let for_dia = node
        .children_named("forDia")
        .map(|day| {
            let dia = day.attr("dia").ok_or_else(|| day.missing("@dia"))?;
            Ok(ForDiaData {
                dia: dia.parse().map_err(|_| day.invalid("@dia", dia))?,
                qtde: quantity(day, "qtde")?,
            })
        })
        .collect::<Result<_, FiscalError>>()?;
    let deducoes = node
        .children_named("deduc")
        .map(|d| {
            Ok(DeducData {
                x_ded: d.required("xDed")?,
                v_ded: d.required_cents("vDed")?,
            })
        })
        .collect::<Result<_, FiscalError>>()?;
    Ok(CanaData {
        safra: node.required("safra")?,
        referencia: node.required("ref")?,
        for_dia,
        q_tot_mes: quantity(node, "qTotMes")?,
        q_tot_ant: quantity(node, "qTotAnt")?,
        q_tot_ger: quantity(node, "qTotGer")?,
        deducoes: non_empty(deducoes),
        v_for: node.required_cents("vFor")?,
        v_tot_ded: node.required_cents("vTotDed")?,
        v_liq_for: node.required_cents("vLiqFor")?,
    })
}

pub(super) fn agropecuario(node: &XmlNode) -> Result<AgropecuarioData, FiscalError> {
    if let Some(guia) = node.child("guiaTransito") {
        return Ok(AgropecuarioData::Guia(AgropecuarioGuiaData {
            tp_guia: guia.required("tpGuia")?,
            uf_guia: guia.string("UFGuia"),
            serie_guia: guia.string("serieGuia"),
            n_guia: guia.required("nGuia")?,
        }));
    }
    let defensivos = node.children_named("defensivo").map(|d| {
        Ok(AgropecuarioDefensivoData {
            n_receituario: d.required("nReceituario")?,
            cpf_resp_tec: d.required("CPFRespTec")?,
        })
    });
    Ok(AgropecuarioData::Defensivos(
        defensivos.collect::<Result<_, FiscalError>>()?,
    ))
}
