//! Identificação, referências, emitente, destinatário e locais.

use fiscal_core::FiscalOffset;
use fiscal_core::newtypes::IbgeCode;
use fiscal_core::types::{
    AuthorizedXml, CalculationMethod, CompraGovData, ContingencyData, ContingencyType,
    EmissionType, InvoiceBuildData, InvoiceModel, IssuerData, LocationData, RecipientData,
    ReferenceDoc, SchemaVersion, SefazEnvironment, TaxRegime,
};

use super::Leitura;
use super::conferencia::Passo::Tag;
use crate::IniError;
use crate::parser::{Secao, fuso_da_uf};

pub(super) fn ler(l: &mut Leitura<'_>) -> Result<InvoiceBuildData, IniError> {
    if let Some(s) = l.doc.secao("infNFe") {
        s.codigo("versao", &["4.00"])?;
    }
    let ide = l.doc.exige_secao("Identificacao")?;
    let emitente = l.doc.exige_secao("Emitente")?;
    l.conferencia.incluir(ide, &[Tag("ide")]);
    l.conferencia
        .incluir_exceto(emitente, &[Tag("emit")], &["cUF"]);
    for chave in ["cNF", "cDV"] {
        if let Some(c) = ide.chave(chave) {
            let motivo = "o montador oficial gera o código numérico e o dígito da chave de acesso; \
                          deixe este campo vazio";
            return Err(ide.erro_na(c, motivo));
        }
    }
    // Conferidos com o XML: o montador tira os dois do emitente.
    ide.texto("cUF");
    ide.texto("cMunFG");

    let issuer = ler_emitente(emitente)?;
    let fuso = fuso_da_uf(&issuer.state_code);
    let environment = match ide
        .exigir("tpAmb", ide.codigo("tpAmb", &["1", "2"])?)?
        .as_str()
    {
        "1" => SefazEnvironment::Production,
        _ => SefazEnvironment::Homologation,
    };
    let model = match ide
        .exigir("mod", ide.codigo("mod", &["55", "65"])?)?
        .as_str()
    {
        "55" => InvoiceModel::Nfe,
        _ => InvoiceModel::Nfce,
    };
    let emission_type = ler_emissao(ide)?;
    let recipient = ler_destinatario(l, model, environment)?;

    Ok(InvoiceBuildData {
        schema_version: SchemaVersion::PL009,
        model,
        series: ide.exigir("serie", ide.inteiro("serie")?)?,
        number: ide.exigir("nNF", ide.inteiro("nNF")?)?,
        emission_type,
        environment,
        issued_at: ide.exige_data_hora("dhEmi", fuso)?,
        operation_nature: ide.exige_texto("natOp")?,
        contingency: ler_contingencia(ide, emission_type, fuso)?,
        exit_at: ide.data_hora("dhSaiEnt", fuso)?,
        operation_type: ide.inteiro("tpNF")?,
        purpose_code: ide.inteiro("finNFe")?,
        destination_indicator: ide.texto("idDest"),
        intermediary_indicator: ide.texto("indIntermed"),
        emission_process: ide.texto("procEmi"),
        consumer_type: ide.texto("indFinal"),
        buyer_presence: ide.texto("indPres"),
        print_format: ide.texto("tpImp"),
        ver_proc: ide.texto("verProc"),
        tp_nf_debito: ide.texto("tpNFDebito"),
        tp_nf_credito: ide.texto("tpNFCredito"),
        c_ind_op: ide.texto("cIndOp"),
        references: ler_referencias(l)?,
        compra_gov: ler_compra_gov(l)?,
        withdrawal: ler_local(l, "Retirada", "retirada")?,
        delivery: ler_local(l, "Entrega", "entrega")?,
        authorized_xml: ler_autorizados(l)?,
        issuer,
        recipient,
        items: Vec::new(),
        payments: Vec::new(),
        change_amount: None,
        payment_card_details: None,
        transport: None,
        billing: None,
        additional_info: None,
        intermediary: None,
        ret_trib: None,
        tech_responsible: None,
        purchase: None,
        export: None,
        issqn_tot: None,
        cana: None,
        agropecuario: None,
        pag_antecipado: None,
        pgto_vinc: Vec::new(),
        is_tot: None,
        ibs_cbs_tot: None,
        v_nf_tot_override: None,
        only_ascii: false,
        calculation_method: CalculationMethod::default(),
        faturamento_direto_sem_st: false,
    })
}

fn ler_emissao(ide: &Secao) -> Result<EmissionType, IniError> {
    ide.ler("tpEmis", |v| match v {
        "1" => Ok(EmissionType::Normal),
        "2" => Ok(EmissionType::FsIa),
        "4" => Ok(EmissionType::Epec),
        "5" => Ok(EmissionType::FsDa),
        "6" => Ok(EmissionType::SvcAn),
        "7" => Ok(EmissionType::SvcRs),
        "9" => Ok(EmissionType::Offline),
        _ => Err("forma de emissão deve ser 1, 2, 4, 5, 6, 7 ou 9"),
    })
    .map(Option::unwrap_or_default)
}

fn ler_contingencia(
    ide: &Secao,
    emissao: EmissionType,
    fuso: FiscalOffset,
) -> Result<Option<ContingencyData>, IniError> {
    let tipo = ContingencyType::from_tp_emis(emissao as u8);
    let entrada = ide.data_hora("dhCont", fuso)?;
    let motivo = ide.texto("xJust");
    let Some(tipo) = tipo else {
        return if entrada.is_some() || motivo.is_some() {
            Err(ide.erro_em("tpEmis", "dhCont e xJust exigem tpEmis de contingência"))
        } else {
            Ok(None)
        };
    };
    Ok(Some(ContingencyData::new(
        tipo,
        ide.exigir("xJust", motivo)?,
        ide.exigir("dhCont", entrada)?,
    )))
}

fn ler_referencias(l: &Leitura<'_>) -> Result<Option<Vec<ReferenceDoc>>, IniError> {
    let secoes = l.indexadas("NFRef", &[], 999)?;
    let referencias: Vec<_> = secoes
        .into_iter()
        .map(|(_, s)| ler_referencia(s))
        .collect::<Result<_, _>>()?;
    Ok((!referencias.is_empty()).then_some(referencias))
}

fn ler_referencia(s: &Secao) -> Result<ReferenceDoc, IniError> {
    let tipo = match s.texto("Tipo") {
        Some(t) => t.to_ascii_uppercase(),
        None => ["refNFeSig", "refNFe", "refCTe", "nECF", "IE", "AAMM"]
            .into_iter()
            .zip(["NFESIG", "NFE", "CTE", "ECF", "NFP", "NF"])
            .find(|(chave, _)| s.chave(chave).is_some())
            .map(|(_, tipo)| tipo.to_owned())
            .ok_or_else(|| s.erro("referência sem documento"))?,
    };
    let modelo = || s.texto("mod").or_else(|| s.texto("ModECF"));
    let documento = || -> Result<String, IniError> {
        let doc = s.cpf_cnpj("CNPJCPF")?.or(s.cpf_cnpj("CNPJ")?);
        s.exigir("CNPJCPF", doc.or(s.cpf_cnpj("CPF")?))
    };
    let comum = || -> Result<(IbgeCode, String, String, String), IniError> {
        Ok((
            IbgeCode(s.exige_texto("cUF")?),
            s.exige_texto("AAMM")?,
            s.exige_texto("Serie")?,
            s.exige_texto("nNF")?,
        ))
    };
    match tipo.as_str() {
        "NFE" | "NFCE" => Ok(ReferenceDoc::Nfe {
            access_key: s.exigir("refNFe", s.chave_acesso("refNFe")?)?,
        }),
        "NFESIG" => Ok(ReferenceDoc::NfeSig {
            access_key: s.exigir("refNFeSig", s.chave_acesso("refNFeSig")?)?,
        }),
        "CTE" => Ok(ReferenceDoc::Cte {
            access_key: s.exigir("refCTe", s.chave_acesso("refCTe")?)?,
        }),
        "NF" => {
            let (state_code, year_month, series, number) = comum()?;
            Ok(ReferenceDoc::Nf {
                state_code,
                year_month,
                tax_id: documento()?,
                model: s.exigir("mod", modelo())?,
                series,
                number,
            })
        }
        "NFP" => {
            let (state_code, year_month, series, number) = comum()?;
            Ok(ReferenceDoc::Nfp {
                state_code,
                year_month,
                tax_id: documento()?,
                ie: s.exigir("IE", s.compacto("IE"))?,
                model: s.exigir("mod", modelo())?,
                series,
                number,
            })
        }
        "ECF" => Ok(ReferenceDoc::Ecf {
            model: s.exigir("ModECF", modelo())?,
            ecf_number: s.exige_texto("nECF")?,
            coo_number: s.exige_texto("nCOO")?,
        }),
        _ => Err(s.erro_em(
            "Tipo",
            "tipo deve ser NFe, NFCe, NFeSig, NF, NFP, CTe ou ECF",
        )),
    }
}

fn ler_compra_gov(l: &mut Leitura<'_>) -> Result<Option<CompraGovData>, IniError> {
    let Some(s) = l.doc.secao("gCompraGov") else {
        return Ok(None);
    };
    l.conferencia.incluir(s, &[Tag("ide"), Tag("gCompraGov")]);
    let mut grupo = CompraGovData::new(
        s.exige_texto("tpEnteGov")?,
        s.exige_decimal("pRedutor", 2, 4)?,
        s.exige_texto("tpOperGov")?,
    );
    grupo.ref_dfe_ant.extend(s.chave_acesso("refDFeAnt")?);
    for (_, r) in l.indexadas("refDFeAnt", &[], 99)? {
        let chave = r.exigir("refDFeAnt", r.chave_acesso("refDFeAnt")?)?;
        grupo.ref_dfe_ant.push(chave);
    }
    Ok(Some(grupo))
}

fn ler_emitente(s: &Secao) -> Result<IssuerData, IniError> {
    let regime = s.ler("CRT", |v| match v {
        "1" => Ok(TaxRegime::SimplesNacional),
        "2" => Ok(TaxRegime::SimplesExcess),
        "3" => Ok(TaxRegime::Normal),
        "4" => Ok(TaxRegime::Mei),
        _ => Err("regime tributário deve ser 1, 2, 3 ou 4"),
    })?;
    // Conferidos com o XML: o montador deriva os três.
    for chave in ["cUF", "cPais", "xPais"] {
        s.texto(chave);
    }
    if let Some(c) = s.chave("cUF") {
        let uf = s.exige_texto("UF")?;
        if fiscal_core::state_codes::get_state_code(&uf).ok() != Some(c.valor()) {
            return Err(s.erro_na(c, format!("código não corresponde à UF {uf}")));
        }
    }
    let mut e = IssuerData::new(
        s.exigir("CNPJCPF", documento(s)?)?,
        s.exigir("IE", s.compacto("IE"))?,
        s.exige_texto("xNome")?,
        s.exigir("CRT", regime)?,
        s.exige_texto("UF")?,
        IbgeCode(s.exige_texto("cMun")?),
        s.exige_texto("xMun")?,
        s.exige_texto("xLgr")?,
        s.exige_texto("nro")?,
        s.exige_texto("xBairro")?,
        s.exigir("CEP", s.compacto("CEP"))?,
    );
    e.trade_name = s.texto("xFant");
    e.address_complement = s.texto("xCpl");
    e.phone = s.compacto("fone");
    e.iest = s.compacto("IEST");
    e.im = s.texto("IM");
    e.cnae = s.compacto("CNAE");
    e.tp_regime_ibs_cbs = s.texto("tpRegimeIBSCBS");
    e.isuf_emit = s.compacto("ISUFEmit");
    e.c_ind_op_cn = s.texto("cIndOpCN");
    Ok(e)
}

/// CPF ou CNPJ em `CNPJCPF`, `CNPJ` ou `CPF`.
pub(super) fn documento(s: &Secao) -> Result<Option<String>, IniError> {
    let unico = s.cpf_cnpj("CNPJCPF")?;
    let cnpj = s.cnpj("CNPJ")?;
    let cpf = s.cpf("CPF")?;
    if [&unico, &cnpj, &cpf].into_iter().flatten().count() > 1 {
        return Err(s.erro("informe um só documento entre CNPJCPF, CNPJ e CPF"));
    }
    Ok(unico.or(cnpj).or(cpf))
}

fn ler_destinatario(
    l: &mut Leitura<'_>,
    modelo: InvoiceModel,
    ambiente: SefazEnvironment,
) -> Result<Option<RecipientData>, IniError> {
    let Some(s) = l.doc.secao("Destinatario").filter(|s| !s.vazia()) else {
        if modelo == InvoiceModel::Nfe {
            let s = l.doc.exige_secao("Destinatario")?;
            return Err(s.erro("a NF-e modelo 55 exige os dados do destinatário"));
        }
        return Ok(None);
    };
    // Em homologação o montador troca o nome pelo texto exigido pela SEFAZ.
    let nome_trocado: &[&str] = if ambiente == SefazEnvironment::Homologation {
        &["xNome"]
    } else {
        &[]
    };
    l.conferencia
        .incluir_exceto(s, &[Tag("dest")], nome_trocado);
    let documento = documento(s)?;
    let estrangeiro = s.texto("idEstrangeiro");
    if documento.is_some() && estrangeiro.is_some() {
        return Err(s.erro_em("idEstrangeiro", "não pode ir junto com CNPJ ou CPF"));
    }
    let id = s.exigir("CNPJCPF", documento.or(estrangeiro))?;
    let nome = if modelo == InvoiceModel::Nfe {
        s.exige_texto("xNome")?
    } else {
        s.texto("xNome").unwrap_or_default()
    };
    let mut d = RecipientData::new(id, nome);
    if modelo == InvoiceModel::Nfe {
        // Sem estes campos o montador usaria o endereço do emitente.
        for chave in ["xLgr", "nro", "xBairro", "cMun", "xMun", "UF", "CEP"] {
            s.exige_texto(chave)?;
        }
    }
    d.street = s.texto("xLgr");
    d.street_number = s.texto("nro");
    d.complement = s.texto("xCpl");
    d.district = s.texto("xBairro");
    d.city_code = s.texto("cMun").map(IbgeCode);
    d.city_name = s.texto("xMun");
    d.state_code = s.texto("UF");
    d.zip_code = s.compacto("CEP");
    d.country_code = s.texto("cPais");
    d.country_name = s.texto("xPais");
    d.phone = s.compacto("fone");
    d.ind_ie_dest = s.codigo("indIEDest", &["1", "2", "9"])?;
    d.state_tax_id = s.compacto("IE");
    d.isuf = s.compacto("ISUF");
    d.im = s.texto("IM");
    d.email = s.texto("email");
    Ok(Some(d))
}

fn ler_local(
    l: &mut Leitura<'_>,
    nome: &'static str,
    tag: &'static str,
) -> Result<Option<LocationData>, IniError> {
    let Some(s) = l.doc.secao(nome).filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    l.conferencia.incluir(s, &[Tag(tag)]);
    let mut local = LocationData::new(
        s.exigir("CNPJCPF", documento(s)?)?,
        s.exige_texto("xLgr")?,
        s.exige_texto("nro")?,
        s.exige_texto("xBairro")?,
        IbgeCode(s.exige_texto("cMun")?),
        s.exige_texto("xMun")?,
        s.exige_texto("UF")?,
    );
    local.name = s.texto("xNome");
    local.complement = s.texto("xCpl");
    local.zip_code = s.compacto("CEP");
    local.c_pais = s.texto("cPais");
    local.x_pais = s.texto("xPais");
    local.fone = s.compacto("fone");
    local.email = s.texto("email");
    local.ie = s.compacto("IE");
    Ok(Some(local))
}

fn ler_autorizados(l: &Leitura<'_>) -> Result<Option<Vec<AuthorizedXml>>, IniError> {
    let mut autorizados = Vec::new();
    for (_, s) in l.indexadas("autXML", &[], 10)? {
        autorizados.push(AuthorizedXml::new(s.exigir("CNPJCPF", documento(s)?)?));
    }
    Ok((!autorizados.is_empty()).then_some(autorizados))
}
