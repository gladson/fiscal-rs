//! NFS-e do padrão nacional, leiautes 1.01 e 1.02.

use fiscal_core::xml_parser::XmlNode;
use fiscal_nfse::parser::{NfseParseada, parse_nfse_xml};

use super::{
    DanfseDoc, DanfseFederal, DanfseIbsCbs, DanfseIbsCbsTax, DanfseIssqn, DanfseParty,
    DanfseRecipient, DanfseService, DanfseTotals, catalog_name, cents, invalid, state, sum, text,
};
use crate::{PdfError, format};

/// Consulta pública, da NT SE/CGNFS-e 008/2026.
const CONSULT: &str = "https://www.nfse.gov.br/ConsultaPublica/?tpc=1&chave=";

/// Partes do XML usadas por mais de um quadro.
struct Source<'a> {
    parsed: NfseParseada,
    inf: &'a XmlNode,
    dps: Option<&'a XmlNode>,
}

pub(super) fn read(xml: &str, root: &XmlNode) -> Result<DanfseDoc, PdfError> {
    let parsed = parse_nfse_xml(xml).map_err(|e| invalid(&e.mensagem))?;
    let inf = root.required_child("infNFSe")?;
    let source = Source {
        parsed,
        inf,
        dps: inf.path(&["DPS", "infDPS"]),
    };
    source.doc()
}

impl Source<'_> {
    fn dps(&self, path: &[&str]) -> Option<&XmlNode> {
        self.dps.and_then(|dps| dps.path(path))
    }

    /// Nome do município, se o documento o traz junto do código.
    fn city_name(&self, code: &str) -> String {
        let p = &self.parsed;
        let place = self.dps(&["serv", "locPrest"]);
        let ibs = p.ibscbs.as_ref();
        let known = [
            (p.c_loc_incid.clone(), &p.x_loc_incid),
            (self.dps.and_then(|d| d.string("cLocEmi")), &p.x_loc_emi),
            (
                place.and_then(|l| l.string("cLocPrestacao")),
                &p.x_loc_prestacao,
            ),
            (
                ibs.and_then(|i| i.c_localidade_incid.clone()),
                ibs.map_or(&None, |i| &i.x_localidade_incid),
            ),
        ];
        let known = known.into_iter().find(|(c, _)| c.as_deref() == Some(code));
        let name = known.and_then(|(_, name)| name.clone());
        name.unwrap_or_else(|| catalog_name(code))
    }

    fn city_and_state(&self, code: &str) -> String {
        format::join(&[&self.city_name(code), &state(code)], " / ")
    }

    fn doc(&self) -> Result<DanfseDoc, PdfError> {
        let p = &self.parsed;
        let regime = self.dps(&["prest", "regTrib"]);
        let service = self.dps(&["serv", "cServ"]);
        let simples = text(regime, "opSimpNac");
        let regime = text(regime, "regApTribSN");
        // Item 99 da lista: a operação não é de serviço, e o município não aparece.
        let outside_issqn = text(service, "cTribNac").starts_with("99");
        let issuer_state = p.emitente.as_ref().and_then(|e| e.uf.clone());
        let city = [
            p.x_loc_emi.as_deref().unwrap_or_default(),
            issuer_state.as_deref().unwrap_or_default(),
        ];
        let ibs_info = self.dps(&["IBSCBS"]);
        // O 1.01 põe finalidade e destinatário no grupo do IBS e da CBS, e o 1.02, na DPS.
        let either = |name: &str| {
            let value = self.dps.and_then(|d| d.string(name));
            value.unwrap_or_else(|| text(ibs_info, name))
        };
        let mut doc = DanfseDoc {
            access_key: p.chave.clone(),
            number: p.numero.clone(),
            competence: text(self.dps, "dCompet"),
            issued_at: p.dh_proc.clone().unwrap_or_default(),
            dps_number: text(self.dps, "nDPS"),
            dps_series: text(self.dps, "serie"),
            dps_issued_at: text(self.dps, "dhEmi"),
            issued_by: issued_by(&text(self.dps, "tpEmit")).into(),
            status: status(p.c_stat.as_deref().unwrap_or_default()).into(),
            purpose: match &*either("finNFSe") {
                "0" => "NFS-e regular".into(),
                other => other.to_owned(),
            },
            city: match outside_issqn {
                true => String::new(),
                false => format::join(&city, " / "),
            },
            generator: match p.amb_ger.as_deref() {
                Some("1") => "Prefeitura".into(),
                Some("2") => "Sistema Nacional da NFS-e".into(),
                _ => String::new(),
            },
            homologation: text(self.dps, "tpAmb") == "2",
            consult_url: (!p.chave.is_empty()).then(|| format!("{CONSULT}{}", p.chave)),
            provider: self.provider(),
            simples: simples_nacional(&simples).into(),
            simples_regime: simples_regime(&regime).into(),
            customer: self.dps(&["toma"]).map(|n| self.party(n)),
            intermediary: self.dps(&["interm"]).map(|n| self.party(n)),
            service: self.service(),
            issqn: self.issqn(outside_issqn)?,
            federal: self.federal()?,
            additional_info: self.additional_info(),
            approximate_taxes: self.approximate_taxes()?,
            ..DanfseDoc::default()
        };
        let recipient = self.dps(&["dest"]);
        let recipient = recipient.or_else(|| self.dps(&["IBSCBS", "dest"]));
        doc.recipient = match (&*either("indDest"), recipient) {
            ("0", _) => DanfseRecipient::Customer,
            (_, Some(node)) => DanfseRecipient::Other(Box::new(self.party(node))),
            _ => DanfseRecipient::Unknown,
        };
        doc.totals = self.totals()?;
        doc.ibs_cbs = self.ibs_cbs(&doc)?;
        Ok(doc)
    }

    /// O emitente traz os dados do cadastro, que a DPS pode omitir.
    fn provider(&self) -> DanfseParty {
        let mut party = self
            .dps(&["prest"])
            .map(|n| self.party(n))
            .unwrap_or_default();
        let Some(e) = &self.parsed.emitente else {
            return party;
        };
        let id = e.doc.clone().unwrap_or_default();
        if !party.tax_id.is_empty() && party.tax_id != id {
            return party;
        }
        let value = |v: &Option<String>| v.clone().unwrap_or_default();
        let code = value(&e.c_mun);
        let parts = [&e.x_lgr, &e.nro, &e.x_cpl, &e.x_bairro].map(value);
        let filled = [
            (&mut party.tax_id, id),
            (&mut party.municipal_tax_id, value(&e.im)),
            (&mut party.name, value(&e.x_nome)),
            (&mut party.phone, value(&e.fone)),
            (&mut party.email, value(&e.email)),
            (&mut party.city, self.city_name(&code)),
            (&mut party.state, value(&e.uf)),
            (&mut party.zip_code, value(&e.cep)),
            (
                &mut party.address,
                format::join(&parts.each_ref().map(String::as_str), ", "),
            ),
            (&mut party.city_code, code),
        ];
        for (field, value) in filled {
            if field.is_empty() {
                *field = value;
            }
        }
        party
    }

    fn party(&self, node: &XmlNode) -> DanfseParty {
        let value = |name: &str| node.string(name).unwrap_or_default();
        let id = ["CNPJ", "CPF", "NIF"]
            .iter()
            .find_map(|name| node.string(name));
        let address = node.child("end");
        let national = address.and_then(|a| a.child("endNac"));
        let foreign = address.and_then(|a| a.child("endExt"));
        let code = text(national, "cMun");
        let street = ["xLgr", "nro", "xCpl", "xBairro"].map(|name| text(address, name));
        DanfseParty {
            tax_id: id.unwrap_or_default(),
            municipal_tax_id: value("IM"),
            name: value("xNome"),
            phone: value("fone"),
            email: value("email"),
            address: format::join(&street.each_ref().map(String::as_str), ", "),
            city: match foreign {
                Some(_) => text(foreign, "xCidade"),
                None => self.city_name(&code),
            },
            state: match foreign {
                Some(_) => text(foreign, "cPais"),
                None => state(&code),
            },
            zip_code: match foreign {
                Some(_) => text(foreign, "cEndPost"),
                None => text(national, "CEP"),
            },
            city_code: code,
        }
    }

    fn service(&self) -> DanfseService {
        let p = &self.parsed;
        let node = self.dps(&["serv", "cServ"]);
        let place = self.dps(&["serv", "locPrest"]);
        let country = text(place, "cPaisPrestacao");
        let code = text(place, "cLocPrestacao");
        let name = p.x_loc_prestacao.clone().unwrap_or_default();
        let country = if country.is_empty() { "BR" } else { &country };
        let national = mask_national_code(&text(node, "cTribNac"));
        let description = p.x_trib_mun.clone().filter(|d| !d.is_empty());
        DanfseService {
            code: format::join(&[&national, &text(node, "cTribMun")], " / "),
            code_description: description
                .or_else(|| p.x_trib_nac.clone())
                .unwrap_or_default(),
            nbs: text(node, "cNBS"),
            place: format::join(&[&name, &state(&code), country], " / "),
            description: text(node, "xDescServ"),
        }
    }

    fn issqn(&self, outside: bool) -> Result<Option<DanfseIssqn>, PdfError> {
        let v = &self.parsed.valores;
        let tax = self.dps(&["valores", "trib", "tribMun"]);
        let kind = text(tax, "tribISSQN");
        if outside || kind == "4" {
            return Ok(None);
        }
        let value = |name: &str, v: &Option<String>| {
            v.as_deref().map(|v| format::cents(name, v)).transpose()
        };
        let suspension = tax.and_then(|t| t.child("exigSusp"));
        let country = text(tax, "cPaisResult");
        let country = if country.is_empty() { "BR" } else { &country };
        let code = self.parsed.c_loc_incid.as_deref().unwrap_or_default();
        let name = self.parsed.x_loc_incid.as_deref().unwrap_or_default();
        let computed = value("vCalcAjusteBCISSQN", &v.v_calc_ajuste_bc_issqn)?;
        let informed = match self.dps(&["valores", "vDedRed"]) {
            Some(node) => cents(Some(node), "vDR")?,
            None => cents(self.dps(&["valores", "vAjusteBC"]), "vAjusteBCISSQN")?,
        };
        Ok(Some(DanfseIssqn {
            kind: match &*kind {
                "1" => "Operação tributável".into(),
                "2" => "Imunidade".into(),
                "3" => "Exportação de serviço".into(),
                _ => kind,
            },
            place: format::join(&[name, &state(code), country], " / "),
            special_regime: special_regime(&text(self.dps(&["prest", "regTrib"]), "regEspTrib"))
                .into(),
            immunity: immunity(&text(tax, "tpImunidade")).into(),
            suspension: match &*text(suspension, "tpSusp") {
                "1" => "Exigibilidade Suspensa por Decisão Judicial".into(),
                "2" => "Exigibilidade Suspensa por Processo Administrativo".into(),
                other => other.to_owned(),
            },
            suspension_process: text(suspension, "nProcesso"),
            benefit: match v.tp_bm.as_deref().unwrap_or_default() {
                "1" => "Isenção".into(),
                "2" => "Redução da BC em percentual".into(),
                "3" => "Redução da BC em R$".into(),
                "4" => "Alíquota Diferenciada".into(),
                other => other.to_owned(),
            },
            benefit_value: value("vCalcBM", &v.v_calc_bm)?,
            deductions: computed.or(informed),
            base: value("vBC", &v.v_bc)?,
            rate: v.p_aliq_aplic.clone(),
            withholding: match &*text(tax, "tpRetISSQN") {
                "1" => "Não Retido".into(),
                "2" => "Retido pelo Tomador".into(),
                "3" => "Retido pelo Intermediário".into(),
                other => other.to_owned(),
            },
            value: value("vISSQN", &v.v_issqn)?,
        }))
    }

    fn federal(&self) -> Result<DanfseFederal, PdfError> {
        let tax = self.dps(&["valores", "trib", "tribFed"]);
        let pis_cofins = tax.and_then(|t| t.child("piscofins"));
        Ok(DanfseFederal {
            irrf: cents(tax, "vRetIRRF")?,
            social_security: cents(tax, "vRetCP")?,
            contributions: cents(tax, "vRetCSLL")?,
            contributions_kind: withheld(&text(pis_cofins, "tpRetPisCofins")).into(),
            pis: cents(pis_cofins, "vPis")?,
            cofins: cents(pis_cofins, "vCofins")?,
        })
    }

    fn totals(&self) -> Result<DanfseTotals, PdfError> {
        let values = self.dps(&["valores"]);
        let discounts = values.and_then(|v| v.child("vDescCondIncond"));
        let result = self.inf.child("valores");
        let ibs = self.inf.path(&["IBSCBS", "totCIBS"]);
        let ibs_total = cents(ibs.and_then(|t| t.child("gIBS")), "vIBSTot")?;
        let cbs = cents(ibs.and_then(|t| t.child("gCBS")), "vCBS")?;
        Ok(DanfseTotals {
            service: cents(values.and_then(|v| v.child("vServPrest")), "vServ")?,
            unconditional_discount: cents(discounts, "vDescIncond")?,
            conditional_discount: cents(discounts, "vDescCond")?,
            withholdings: cents(result, "vTotalRet")?,
            net: cents(result, "vLiq")?,
            ibs_cbs: sum(&[ibs_total, cbs]),
            net_with_ibs_cbs: cents(ibs, "vTotNF")?,
        })
    }

    /// Alíquotas e valores calculados pelo sistema nacional.
    fn ibs_cbs(&self, doc: &DanfseDoc) -> Result<Option<DanfseIbsCbs>, PdfError> {
        let Some(node) = self.inf.child("IBSCBS") else {
            return Ok(None);
        };
        let values = node.child("valores");
        let total = |path: &[&str]| node.child("totCIBS").and_then(|t| t.path(path));
        let tax = |group: &str, suffix: &str, rate: &str, value| {
            let group = values.and_then(|v| v.child(group));
            let get = |name: String| group.and_then(|g| g.string(&name));
            DanfseIbsCbsTax {
                rate: get(rate.to_owned()),
                reduction: get(format!("pRedAliq{suffix}")),
                effective_rate: get(format!("pAliqEfet{suffix}")),
                value,
            }
        };
        // A 1.01 traz a classificação em `gIBSCBS`; a 1.02, no grupo `trib`.
        let class = self.dps(&["IBSCBS", "valores", "trib"]);
        let class = match class.and_then(|c| c.child("CST")) {
            Some(_) => class,
            None => class.and_then(|c| c.child("gIBSCBS")),
        };
        let code = text(Some(node), "cLocalidadeIncid");
        // A NT soma descontos, reembolsos e os tributos que saem da base.
        let exclusions = [
            doc.totals.unconditional_discount,
            cents(values, "vCalcReeRepRes")?,
            cents(values, "vCalcAjusteBCLocImoveis")?,
            cents(values, "vCalcAjusteBCIBSCBS")?,
            cents(self.inf.child("valores"), "vISSQN")?,
            doc.federal.pis,
            doc.federal.cofins,
        ];
        let uf = cents(total(&["gIBS", "gIBSUFTot"]), "vIBSUF")?;
        let mun = cents(total(&["gIBS", "gIBSMunTot"]), "vIBSMun")?;
        let cbs = cents(total(&["gCBS"]), "vCBS")?;
        Ok(Some(DanfseIbsCbs {
            cst: text(class, "CST"),
            c_class_trib: text(class, "cClassTrib"),
            operation: text(self.dps(&["IBSCBS"]), "cIndOp"),
            place: format::join(&[&code, &self.city_and_state(&code)], " / "),
            exclusions: sum(&exclusions),
            base: cents(values, "vBC")?,
            state: tax("uf", "UF", "pIBSUF", uf),
            city: tax("mun", "Mun", "pIBSMun", mun),
            cbs: tax("fed", "CBS", "pCBS", cbs),
            ibs_total: cents(total(&["gIBS"]), "vIBSTot")?,
        }))
    }

    /// Na ordem da NT 008/2026.
    fn additional_info(&self) -> Vec<String> {
        let info = self.dps(&["serv", "infoCompl"]);
        let work = self.dps(&["serv", "obra"]);
        let property = self.dps(&["IBSCBS", "imovel"]);
        let registration = work.and_then(|w| w.string("inscImobFisc"));
        let items = info.and_then(|i| i.child("gItemPed"));
        let items: Vec<&str> = items
            .iter()
            .flat_map(|g| g.children_named("xItemPed"))
            .map(XmlNode::text)
            .collect();
        let entries = [
            ("Inf. Cont.", text(info, "xInfComp")),
            ("NFS-e Subst.", text(self.dps(&["subst"]), "chSubstda")),
            ("Doc. Ref.", text(info, "docRef")),
            ("Cod. Obra", text(work, "cObra")),
            (
                "Insc. Imob.",
                registration.unwrap_or_else(|| text(property, "inscImobFisc")),
            ),
            (
                "Cod. Evt.",
                text(self.dps(&["serv", "atvEvento"]), "idAtvEvt"),
            ),
            ("Doc. Tec.", text(info, "idDocTec")),
            ("Núm. Ped.", text(info, "xPed")),
            ("Item Ped.", items.join(", ")),
            (
                "Inf. A. T. Mun.",
                self.parsed.x_out_inf.clone().unwrap_or_default(),
            ),
        ];
        let filled = entries.into_iter().filter(|(_, value)| !value.is_empty());
        filled
            .map(|(label, value)| format!("{label}: {value}"))
            .collect()
    }

    fn approximate_taxes(&self) -> Result<String, PdfError> {
        let total = self.dps(&["valores", "trib", "totTrib"]);
        let group = |name: &str| total.and_then(|t| t.child(name));
        let line = |[federal, state, city]: [String; 3]| {
            format!(
                "Totais Aproximados dos Tributos cfe. Lei nº 12.741/2012: Federais: {federal}; \
                 Estaduais: {state}; Municipais: {city}"
            )
        };
        if let Some(values) = group("vTotTrib") {
            let mut parts = [const { String::new() }; 3];
            for (part, name) in parts.iter_mut().zip(["Fed", "Est", "Mun"]) {
                let value = cents(Some(values), &format!("vTotTrib{name}"))?;
                *part = value.map_or("-".into(), |v| format!("R$ {}", format::money(v)));
            }
            return Ok(line(parts));
        }
        if let Some(rates) = group("pTotTrib") {
            return Ok(line(["Fed", "Est", "Mun"].map(|name| {
                let rate = text(Some(rates), &format!("pTotTrib{name}"));
                format!("{}%", format::decimal(&rate, 2))
            })));
        }
        let simples = text(total, "pTotTribSN");
        if simples.is_empty() {
            return Ok(line(["-"; 3].map(String::from)));
        }
        Ok(format!(
            "Totais Aproximados dos Tributos cfe. Lei nº 12.741/2012: Simples Nacional: {}%",
            format::decimal(&simples, 2)
        ))
    }
}

/// `010101` vira `01.01.01`.
fn mask_national_code(code: &str) -> String {
    match (code.get(..2), code.get(2..4), code.get(4..6)) {
        (Some(a), Some(b), Some(c)) if code.len() == 6 => format!("{a}.{b}.{c}"),
        _ => code.to_owned(),
    }
}

fn issued_by(code: &str) -> &str {
    match code {
        "1" => "Prestador",
        "2" => "Tomador",
        "3" => "Intermediário",
        other => other,
    }
}

fn status(code: &str) -> &str {
    match code {
        "100" => "NFS-e Gerada",
        "102" => "NFS-e de Decisão Judicial",
        "103" => "NFS-e Avulsa",
        "107" => "NFS-e MEI",
        other => other,
    }
}

fn simples_nacional(code: &str) -> &str {
    match code {
        "1" => "Não Optante",
        "2" => "Optante - Microempreendedor Individual (MEI)",
        "3" => "Optante - Microempresa ou Empresa de Pequeno Porte (ME/EPP)",
        other => other,
    }
}

fn simples_regime(code: &str) -> &str {
    match code {
        "1" => "Regime de apuração dos tributos federais e municipal pelo SN",
        "2" => "Regime de apuração dos tributos federais pelo SN e ISSQN por fora do SN",
        "3" => "Regime de apuração dos tributos federais e municipal por fora do SN",
        other => other,
    }
}

fn special_regime(code: &str) -> &str {
    match code {
        "0" => "Nenhum",
        "1" => "Ato Cooperado (Cooperativa)",
        "2" => "Estimativa",
        "3" => "Microempresa Municipal",
        "4" => "Notário ou Registrador",
        "5" => "Profissional Autônomo",
        "6" => "Sociedade de Profissionais",
        "9" => "Outros",
        other => other,
    }
}

fn immunity(code: &str) -> &str {
    match code {
        "0" => "Tipo não informado na nota de origem",
        "1" => "Patrimônio, renda ou serviços, uns dos outros",
        "2" => "Templos de qualquer culto",
        "3" => "Partidos, sindicatos, educação e assistência social sem fins lucrativos",
        "4" => "Livros, jornais, periódicos e o papel destinado a sua impressão",
        "5" => "Fonogramas e videofonogramas musicais produzidos no Brasil",
        other => other,
    }
}

fn withheld(code: &str) -> &str {
    match code {
        "0" => "PIS/COFINS/CSLL Não Retidos",
        "1" => "PIS/COFINS Retidos",
        "2" => "PIS/COFINS Não Retidos",
        "3" => "PIS/COFINS/CSLL Retidos",
        "4" => "PIS/COFINS Retidos, CSLL Não Retido",
        "5" => "PIS Retido, COFINS/CSLL Não Retido",
        "6" => "COFINS Retido, PIS/CSLL Não Retido",
        "7" => "PIS Não Retido, COFINS/CSLL Retidos",
        "8" => "PIS/COFINS Não Retidos, CSLL Retido",
        "9" => "COFINS Não Retido, PIS/CSLL Retidos",
        other => other,
    }
}
