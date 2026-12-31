//! NFS-e dos sistemas municipais: ABRASF, da 1.00 à 2.04, e Prefeitura de São Paulo.

use fiscal_core::newtypes::Cents;
use fiscal_core::xml_parser::XmlNode;
use fiscal_nfse_mun::model::LinkParams;
use fiscal_nfse_mun::saopaulo::gerar_link;

use super::{
    DanfseDoc, DanfseFederal, DanfseIbsCbs, DanfseIbsCbsTax, DanfseIssqn, DanfseParty,
    DanfseService, DanfseTotals, abrasf_ibs_cbs, catalog_name, cents, invalid, state, sum, text,
};
use crate::{PdfError, format};

const SAO_PAULO: &str = "3550308";

pub(super) fn read(note: &XmlNode) -> Result<DanfseDoc, PdfError> {
    if note.name() == "NFe" {
        sao_paulo(note)
    } else {
        abrasf(note)
    }
}

pub(super) fn city_and_state(code: &str) -> String {
    format::join(&[&catalog_name(code), &state(code)], " / ")
}

/// CPF ou CNPJ, direto ou dentro de `CpfCnpj`.
fn tax_id(node: Option<&XmlNode>) -> String {
    let inner = node.and_then(|n| n.child("CpfCnpj")).or(node);
    let id = ["Cnpj", "Cpf", "CNPJ", "CPF", "NIF"].iter();
    id.map(|name| text(inner, name))
        .find(|id| !id.is_empty())
        .unwrap_or_default()
}

fn abrasf(note: &XmlNode) -> Result<DanfseDoc, PdfError> {
    let inf = match note.name() {
        "InfNfse" => note,
        _ => note
            .find("InfNfse")
            .ok_or_else(|| invalid("falta InfNfse"))?,
    };
    // Até a 1.00, os dados do RPS ficam no próprio InfNfse.
    let rps = inf.find("InfDeclaracaoPrestacaoServico").unwrap_or(inf);
    let service = rps.child("Servico");
    let values = service.and_then(|s| s.child("Valores"));
    let result = inf.child("ValoresNfse").or(values);
    let id = rps.find("IdentificacaoRps");
    let agency = text(inf.child("OrgaoGerador"), "CodigoMunicipio");
    let provider = inf
        .child("PrestadorServico")
        .or_else(|| rps.child("Prestador"));
    let provider = provider.map(|n| party(n, "Prestador")).unwrap_or_default();
    let customer = rps.child("Tomador").or_else(|| rps.child("TomadorServico"));
    let broker = ["Intermediario", "IntermediarioServico"];
    let broker = broker.iter().find_map(|name| rps.child(name));
    let first = |options: &[(&XmlNode, &str)]| {
        let mut found = options.iter().filter_map(|(node, name)| node.string(name));
        found.next().unwrap_or_default()
    };
    let work = rps.child("ConstrucaoCivil");
    let info = [
        ("Outras informações", text(Some(inf), "OutrasInformacoes")),
        ("Cód. Obra", text(work, "CodigoObra")),
        ("ART", text(work, "Art")),
        ("NFS-e substituída", text(Some(inf), "NfseSubstituida")),
    ];
    let info = info.into_iter().filter(|(_, value)| !value.is_empty());
    let approximate = cents(values, "ValTotTributos")?;
    let url = note.find("Url").map(XmlNode::text);
    let issqn = abrasf_issqn(rps, service, values, result)?;
    let mut totals = abrasf_totals(service, values, result)?;
    // `ValorPis` e `ValorCofins` são do padrão. `tribFed` veio com a reforma, em alguns provedores.
    let own = values.and_then(|v| v.path(&["tribFed", "piscofins"]));
    let pis = cents(values, "ValorPis")?.or(cents(own, "vPis")?);
    let cofins = cents(values, "ValorCofins")?.or(cents(own, "vCofins")?);
    let excluded = [totals.unconditional_discount, issqn.value, pis, cofins];
    let ibs_cbs = abrasf_ibs_cbs::read(inf, rps, values, &excluded, &mut totals)?;
    Ok(DanfseDoc {
        municipal: true,
        number: text(Some(inf), "Numero"),
        verification_code: text(Some(inf), "CodigoVerificacao"),
        competence: first(&[(rps, "Competencia"), (inf, "Competencia")]),
        issued_at: text(Some(inf), "DataEmissao"),
        dps_number: text(id, "Numero"),
        dps_series: text(id, "Serie"),
        dps_issued_at: rps
            .path(&["Rps", "DataEmissao"])
            .map(|n| n.text().to_owned())
            .unwrap_or_else(|| text(Some(inf), "DataEmissaoRps")),
        city: city_and_state(&agency),
        cancelled: note.find("NfseCancelamento").is_some(),
        replaced: note.find("NfseSubstituicao").is_some(),
        consult_url: url
            .filter(|url| url.starts_with("http"))
            .map(ToOwned::to_owned),
        provider,
        simples: match &*first(&[
            (rps, "OptanteSimplesNacional"),
            (inf, "OptanteSimplesNacional"),
        ]) {
            "1" => "Optante".into(),
            "2" => "Não Optante".into(),
            other => other.to_owned(),
        },
        customer: customer.map(|n| party(n, "Tomador")),
        intermediary: broker.map(|n| party(n, "Intermediario")),
        service: DanfseService {
            code: format::join(
                &[
                    &text(service, "ItemListaServico"),
                    &text(service, "CodigoTributacaoMunicipio"),
                ],
                " / ",
            ),
            code_description: String::new(),
            nbs: first_text(service, &["CodigoNbs", "CodigoNBS"]),
            place: city_and_state(&text(service, "CodigoMunicipio")),
            description: text(service, "Discriminacao"),
        },
        issqn: Some(issqn),
        federal: DanfseFederal {
            irrf: cents(values, "ValorIr")?,
            social_security: cents(values, "ValorInss")?,
            contributions: cents(values, "ValorCsll")?,
            contributions_kind: String::new(),
            pis,
            cofins,
        },
        ibs_cbs,
        totals,
        additional_info: info
            .map(|(label, value)| format!("{label}: {value}"))
            .collect(),
        approximate_taxes: approximate.map(approximate_line).unwrap_or_default(),
        ..DanfseDoc::default()
    })
}

/// O primeiro dos campos que estiver preenchido.
fn first_text(node: Option<&XmlNode>, names: &[&str]) -> String {
    let mut found = names.iter().map(|name| text(node, name));
    found.find(|value| !value.is_empty()).unwrap_or_default()
}

fn approximate_line(value: Cents) -> String {
    let value = format::money(value);
    format!("Total aproximado dos tributos (Lei nº 12.741/2012): R$ {value}")
}

fn party(node: &XmlNode, role: &str) -> DanfseParty {
    let id = node.child(&format!("Identificacao{role}")).unwrap_or(node);
    let address = node.child("Endereco");
    let contact = node.child("Contato");
    let street = ["Endereco", "Numero", "Complemento", "Bairro"];
    let street = street.map(|name| text(address, name));
    let code = text(address, "CodigoMunicipio");
    let uf = text(address, "Uf");
    DanfseParty {
        tax_id: tax_id(Some(id)),
        municipal_tax_id: text(Some(id), "InscricaoMunicipal"),
        name: text(Some(node), "RazaoSocial"),
        phone: text(contact, "Telefone"),
        email: text(contact, "Email"),
        address: format::join(&street.each_ref().map(String::as_str), ", "),
        city: catalog_name(&code),
        state: if uf.is_empty() { state(&code) } else { uf },
        zip_code: text(address, "Cep"),
        city_code: code,
    }
}

fn abrasf_issqn(
    rps: &XmlNode,
    service: Option<&XmlNode>,
    values: Option<&XmlNode>,
    result: Option<&XmlNode>,
) -> Result<DanfseIssqn, PdfError> {
    let either = |name: &str| -> Option<&XmlNode> {
        let node = result.and_then(|n| n.child(name));
        node.or_else(|| values.and_then(|n| n.child(name)))
    };
    let base = either("BaseCalculo");
    let base = base
        .map(|n| format::cents("BaseCalculo", n.text()))
        .transpose()?;
    let value = either("ValorIss");
    let value = value
        .map(|n| format::cents("ValorIss", n.text()))
        .transpose()?;
    let rate = either("Aliquota").map(|n| percentage(n.text(), base, value));
    // O ISS retido fica no grupo de valores até a 1.00 e no de serviço a partir da 2.00.
    let withheld = [service, values].map(|n| text(n, "IssRetido"));
    let withheld = withheld.iter().find(|v| !v.is_empty());
    let place = text(service, "MunicipioIncidencia");
    let place = match &*place {
        "" => text(service, "CodigoMunicipio"),
        _ => place,
    };
    let (kind, suspension) = match &*text(service, "ExigibilidadeISS") {
        "1" => ("Exigível", ""),
        "2" => ("Não incidência", ""),
        "3" => ("Isenção", ""),
        "4" => ("Exportação", ""),
        "5" => ("Imunidade", ""),
        "6" => ("Exigibilidade suspensa", "Decisão Judicial"),
        "7" => ("Exigibilidade suspensa", "Processo Administrativo"),
        _ => match &*text(Some(rps), "NaturezaOperacao") {
            "1" => ("Tributação no município", ""),
            "2" => ("Tributação fora do município", ""),
            "3" => ("Isenção", ""),
            "4" => ("Imune", ""),
            "5" => ("Exigibilidade suspensa", "Decisão Judicial"),
            "6" => ("Exigibilidade suspensa", "Processo Administrativo"),
            _ => ("", ""),
        },
    };
    Ok(DanfseIssqn {
        kind: kind.into(),
        place: city_and_state(&place),
        special_regime: match &*text(Some(rps), "RegimeEspecialTributacao") {
            "1" => "Microempresa Municipal".into(),
            "2" => "Estimativa".into(),
            "3" => "Sociedade de Profissionais".into(),
            "4" => "Cooperativa".into(),
            "5" => "Microempresário Individual (MEI)".into(),
            "6" => "Microempresa ou Empresa de Pequeno Porte".into(),
            other => other.to_owned(),
        },
        suspension: suspension.into(),
        suspension_process: text(service, "NumeroProcesso"),
        deductions: cents(values, "ValorDeducoes")?,
        base,
        rate,
        withholding: match withheld.map(String::as_str) {
            Some("1") => match &*text(service, "ResponsavelRetencao") {
                "2" => "Retido pelo Intermediário".into(),
                _ => "Retido pelo Tomador".into(),
            },
            Some("2") => "Não Retido".into(),
            _ => String::new(),
        },
        value,
        ..DanfseIssqn::default()
    })
}

fn abrasf_totals(
    service: Option<&XmlNode>,
    values: Option<&XmlNode>,
    result: Option<&XmlNode>,
) -> Result<DanfseTotals, PdfError> {
    let mut withheld = Vec::new();
    for name in [
        "ValorPis",
        "ValorCofins",
        "ValorInss",
        "ValorIr",
        "ValorCsll",
        "OutrasRetencoes",
    ] {
        withheld.push(cents(values, name)?);
    }
    let iss = [service, values]
        .iter()
        .any(|n| text(*n, "IssRetido") == "1");
    if iss {
        let node = [result, values].into_iter().flatten();
        let mut found = node.filter(|n| n.child("ValorIss").is_some());
        withheld.push(cents(found.next(), "ValorIss")?);
    }
    Ok(DanfseTotals {
        service: cents(values, "ValorServicos")?,
        unconditional_discount: cents(values, "DescontoIncondicionado")?,
        conditional_discount: cents(values, "DescontoCondicionado")?,
        withholdings: sum(&withheld),
        net: cents(result, "ValorLiquidoNfse")?,
        ..DanfseTotals::default()
    })
}

/// Alíquota em percentual. O padrão não fixa a unidade, e há prefeituras que informam `0.05`
/// para 5%: a base e o valor do imposto dizem qual das duas é.
fn percentage(rate: &str, base: Option<Cents>, value: Option<Cents>) -> String {
    let scaled = is_fraction(rate, base, value).then(|| times_100(rate));
    scaled.flatten().unwrap_or_else(|| rate.to_owned())
}

/// O imposto confere com a alíquota lida como fração e não confere com ela em percentual.
pub(super) fn is_fraction(rate: &str, base: Option<Cents>, value: Option<Cents>) -> bool {
    let (Some(scaled), Some(base), Some(value)) = (millionths(rate), base, value) else {
        return false;
    };
    // Um centavo de folga para o arredondamento do imposto.
    let matches = |divisor: i128| {
        let expected = i128::from(base.0) * scaled;
        (expected - i128::from(value.0) * divisor).abs() <= divisor
    };
    !matches(100_000_000) && matches(1_000_000)
}

/// Decimal multiplicado por um milhão. `None` se tem mais de seis casas.
fn millionths(text: &str) -> Option<i128> {
    let (int, fraction) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
    let fraction = fraction.trim_end_matches('0');
    if fraction.len() > 6 {
        return None;
    }
    format!("{int}{fraction:0<6}").parse().ok()
}

/// Fração em percentual. `None` se o texto não é um decimal de até seis casas.
pub(super) fn times_100(rate: &str) -> Option<String> {
    let scaled = millionths(rate)?;
    Some(format!("{}.{:04}", scaled / 10_000, scaled % 10_000))
}

fn sao_paulo(note: &XmlNode) -> Result<DanfseDoc, PdfError> {
    let nota = Some(note);
    let key = note.child("ChaveNFe");
    let rps = note.child("ChaveRPS");
    let number = text(key, "NumeroNFe");
    let registration = text(key, "InscricaoPrestador");
    let code = text(key, "CodigoVerificacao");
    let provider = DanfseParty {
        municipal_tax_id: registration.clone(),
        ..sao_paulo_party(note, "Prestador")
    };
    let link = gerar_link(&LinkParams {
        numero_nfse: number.clone(),
        codigo_verificacao: (!code.is_empty()).then(|| code.clone()),
        cnpj_prestador: provider.tax_id.clone(),
        inscricao_municipal: Some(registration),
        codigo_municipio: SAO_PAULO.into(),
    });
    let services = cents(nota, "ValorServicos")?;
    let iss = cents(nota, "ValorISS")?;
    let deductions = cents(nota, "ValorDeducoes")?;
    let kind = match &*text(nota, "TributacaoNFe") {
        "T" => "Tributado em São Paulo",
        "F" => "Tributado fora de São Paulo",
        "A" => "Tributado em São Paulo, porém isento",
        "B" => "Tributado fora de São Paulo, porém isento",
        "M" => "Tributado em São Paulo, porém imune",
        "N" => "Tributado fora de São Paulo, porém imune",
        "X" => "Tributado em São Paulo, exigibilidade suspensa",
        "V" => "Tributado fora de São Paulo, exigibilidade suspensa",
        "P" => "Exportação de serviços",
        "I" => "Isento",
        "J" => "ISS suspenso por decisão judicial",
        _ => "",
    };
    let place = text(nota, "MunicipioPrestacao");
    let credit = cents(nota, "ValorCredito")?.filter(|v| v.0 != 0);
    let approximate = cents(nota, "ValorCargaTributaria")?;
    let work = ["MatriculaObra", "CodigoCEI"].iter();
    let work = work.filter_map(|name| Some(format!("{name}: {}", note.string(name)?)));
    let mut info: Vec<String> = work.collect();
    info.extend(credit.map(|v| format!("Valor do crédito: R$ {}", format::money(v))));
    Ok(DanfseDoc {
        municipal: true,
        access_key: text(key, "ChaveNotaNacional"),
        number,
        verification_code: code,
        competence: text(nota, "DataFatoGeradorNFe"),
        issued_at: text(nota, "DataEmissaoNFe"),
        dps_number: text(rps, "NumeroRPS"),
        dps_series: text(rps, "SerieRPS"),
        dps_issued_at: text(nota, "DataEmissaoRPS"),
        status: match &*text(nota, "StatusNFe") {
            "N" => "Normal".into(),
            "C" => "Cancelada".into(),
            "E" => "Extraviada".into(),
            other => other.to_owned(),
        },
        city: "São Paulo / SP".into(),
        cancelled: text(nota, "StatusNFe") == "C",
        consult_url: link,
        provider,
        simples: match &*text(nota, "OpcaoSimples") {
            "0" => "Não Optante".into(),
            "1" => "Optante pelo Simples Federal (1,0%)".into(),
            "2" => "Optante pelo Simples Federal (0,5%)".into(),
            "3" => "Optante pelo Simples Municipal".into(),
            "4" => "Optante pelo Simples Nacional - DAS".into(),
            "6" => "Optante pelo Simples Nacional - DAMSP".into(),
            other => other.to_owned(),
        },
        customer: (note.child("CPFCNPJTomador").is_some()
            || note.child("RazaoSocialTomador").is_some())
        .then(|| sao_paulo_party(note, "Tomador")),
        intermediary: note
            .child("CPFCNPJIntermediario")
            .map(|_| sao_paulo_party(note, "Intermediario")),
        service: DanfseService {
            code: text(nota, "CodigoServico"),
            code_description: String::new(),
            nbs: text(nota, "NBS"),
            place: city_and_state(if place.is_empty() { SAO_PAULO } else { &place }),
            // A prefeitura troca a quebra de linha por uma barra vertical.
            description: text(nota, "Discriminacao").replace('|', "\n"),
        },
        issqn: Some(DanfseIssqn {
            kind: kind.into(),
            deductions,
            base: services.map(|s| Cents(s.0 - deductions.unwrap_or_default().0)),
            rate: note
                .value("AliquotaServicos")
                .map(|rate| times_100(rate).unwrap_or_else(|| rate.to_owned())),
            withholding: if text(nota, "ISSRetido") == "true" {
                "Retido pelo Tomador".into()
            } else {
                "Não Retido".into()
            },
            value: iss,
            ..DanfseIssqn::default()
        }),
        federal: DanfseFederal {
            irrf: cents(nota, "ValorIR")?,
            social_security: cents(nota, "ValorINSS")?,
            contributions: cents(nota, "ValorCSLL")?,
            contributions_kind: String::new(),
            pis: cents(nota, "ValorPIS")?,
            cofins: cents(nota, "ValorCOFINS")?,
        },
        ibs_cbs: sao_paulo_ibs_cbs(note)?,
        totals: DanfseTotals {
            service: services,
            // O XML não traz o total das retenções nem o valor líquido.
            ibs_cbs: sum(&[
                cents(note.child("RetornoComplementarIBSCBS"), "ValorIBS")?,
                cents(note.child("RetornoComplementarIBSCBS"), "ValorCBS")?,
            ]),
            ..DanfseTotals::default()
        },
        additional_info: info,
        approximate_taxes: approximate.map(approximate_line).unwrap_or_default(),
        ..DanfseDoc::default()
    })
}

fn sao_paulo_party(note: &XmlNode, role: &str) -> DanfseParty {
    let field = |name: &str| text(Some(note), &format!("{name}{role}"));
    let address = note.child(&format!("Endereco{role}"));
    let street = [
        format::join(
            &[
                &text(address, "TipoLogradouro"),
                &text(address, "Logradouro"),
            ],
            " ",
        ),
        text(address, "NumeroEndereco"),
        text(address, "ComplementoEndereco"),
        text(address, "Bairro"),
    ];
    let code = text(address, "Cidade");
    let uf = text(address, "UF");
    let zip = text(address, "CEP");
    DanfseParty {
        tax_id: tax_id(note.child(&format!("CPFCNPJ{role}"))),
        municipal_tax_id: field("InscricaoMunicipal"),
        name: field("RazaoSocial"),
        email: field("Email"),
        phone: String::new(),
        address: format::join(&street.each_ref().map(String::as_str), ", "),
        city: catalog_name(&code),
        state: if uf.is_empty() { state(&code) } else { uf },
        // O CEP é um número no XML e perde o zero à esquerda.
        zip_code: match &*zip {
            "" => zip,
            zip => format!("{zip:0>8}"),
        },
        city_code: code,
    }
}

fn sao_paulo_ibs_cbs(note: &XmlNode) -> Result<Option<DanfseIbsCbs>, PdfError> {
    let Some(node) = note.child("RetornoComplementarIBSCBS") else {
        return Ok(None);
    };
    let node = Some(node);
    let info = note.child("IBSCBS");
    let tax = |rate: &str, reduction: &str, effective: &str, value: &str| {
        let rate_of = |name: &str| node.and_then(|n| n.string(name));
        Ok::<_, PdfError>(DanfseIbsCbsTax {
            rate: rate_of(rate),
            reduction: rate_of(reduction),
            effective_rate: rate_of(effective),
            value: cents(node, value)?,
        })
    };
    let class = info.and_then(|i| i.path(&["valores", "trib", "gIBSCBS"]));
    let class = text(class, "cClassTrib");
    Ok(Some(DanfseIbsCbs {
        cst: class.get(..3).unwrap_or_default().to_owned(),
        operation: text(info, "cIndOp"),
        place: String::new(),
        exclusions: cents(node, "ValorTotalReeRepRes")?,
        base: cents(node, "ValorBCIBSCBS")?,
        state: tax(
            "ValorAliqEstadualIBS",
            "ValorPercRedEstadualIBS",
            "ValorAliqEfetivaEstadualIBS",
            "ValorEstadualIBS",
        )?,
        city: tax(
            "ValorAliqMunicipalIBS",
            "ValorPercRedMunicipalIBS",
            "ValorAliqEfetivaMunicipalIBS",
            "ValorMunicipalIBS",
        )?,
        cbs: tax(
            "ValorAliqCBS",
            "ValorPercRedCBS",
            "ValorAliqEfetivaCBS",
            "ValorCBS",
        )?,
        ibs_total: cents(node, "ValorIBS")?,
        c_class_trib: class,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliquota_sai_sempre_em_percentual() {
        let percentual = |taxa, base, iss| percentage(taxa, Some(Cents(base)), Some(Cents(iss)));
        assert_eq!(percentual("5.00", 100_000, 5_000), "5.00");
        assert_eq!(percentual("0.0500", 100_000, 5_000), "5.0000");
        // 0,05% de verdade.
        assert_eq!(percentual("0.05", 100_000, 50), "0.05");
        // 2,01% de 333,33 arredondado.
        assert_eq!(percentual("0.0201", 33_333, 670), "2.0100");
        // Sem como conferir, fica o texto do XML.
        assert_eq!(percentage("0.05", None, None), "0.05");
        assert_eq!(percentual("0.05", 0, 0), "0.05");
    }
}
