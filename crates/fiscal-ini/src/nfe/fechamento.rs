//! Totais, transporte, cobrança, pagamento e informações finais.

use fiscal_core::newtypes::IbgeCode;
use fiscal_core::types::{
    AdditionalInfo, AgropecuarioData, AgropecuarioDefensivoData, AgropecuarioGuiaData, BillingData,
    BillingInvoice, CanaData, CarrierData, DeducData, ExportData, FieldText, ForDiaData,
    Installment, IntermediaryData, InvoiceBuildData, IssqnTotData, PaymentCardDetail, PaymentData,
    PgtoVincData, ProcessRef, PurchaseData, RetTribData, RetainedIcmsTransp, TechResponsibleData,
    TransportData, VehicleData, VolumeData,
};

use super::cabecalho::documento;
use super::conferencia::Passo::{Posicao, Tag};
use super::{Leitura, reforma};
use crate::IniError;
use crate::parser::Secao;

/// Tags do `ICMSTot`.
const TOTAIS_DO_ICMS: &[&str] = &[
    "vBC",
    "vICMS",
    "vICMSDeson",
    "vFCPUFDest",
    "vICMSUFDest",
    "vICMSUFRemet",
    "vFCP",
    "vBCST",
    "vST",
    "vFCPST",
    "vFCPSTRet",
    "qBCMono",
    "vICMSMono",
    "qBCMonoReten",
    "vICMSMonoReten",
    "qBCMonoRet",
    "vICMSMonoRet",
    "vProd",
    "vFrete",
    "vSeg",
    "vDesc",
    "vII",
    "vIPI",
    "vIPIDevol",
    "vPIS",
    "vCOFINS",
    "vOutro",
    "vNF",
    "vTotTrib",
];

pub(super) fn ler(l: &mut Leitura<'_>, dados: &mut InvoiceBuildData) -> Result<(), IniError> {
    ler_totais(l, dados)?;
    reforma::ler_totais(l, dados)?;
    dados.transport = ler_transporte(l)?;
    dados.billing = ler_cobranca(l)?;
    ler_pagamentos(l, dados)?;
    dados.additional_info = ler_informacoes(l)?;
    if let Some(s) = secao(l, "infIntermed", "infIntermed") {
        let mut i = IntermediaryData::new(s.exigir("CNPJ", s.cnpj("CNPJ")?)?);
        i.id_cad_int_tran = s.texto("idCadIntTran");
        dados.intermediary = Some(i);
    }
    if let Some(s) = secao(l, "Exporta", "exporta") {
        let mut e = ExportData::new(s.exige_texto("UFSaidaPais")?, s.exige_texto("xLocExporta")?);
        e.dispatch_location = s.texto("xLocDespacho");
        dados.export = Some(e);
    }
    if let Some(s) = secao(l, "Compra", "compra") {
        let mut c = PurchaseData::new();
        c.purchase_note = s.texto("xNEmp");
        c.order_number = s.texto("xPed");
        c.contract_number = s.texto("xCont");
        dados.purchase = Some(c);
    }
    dados.cana = ler_cana(l)?;
    dados.agropecuario = ler_agropecuario(l)?;
    if let Some(s) = l.doc.secao("infRespTec").filter(|s| !s.vazia()) {
        // O CSRT não vai ao XML: o montador emite o hash dele com a chave de acesso.
        l.conferencia
            .incluir_exceto(s, &[Tag("infRespTec")], &["CSRT"]);
        let mut r = TechResponsibleData::new(
            s.exigir("CNPJ", s.cnpj("CNPJ")?)?,
            s.exige_texto("xContato")?,
            s.exige_texto("email")?,
        );
        r.phone = Some(s.exigir("fone", s.compacto("fone"))?);
        r.csrt = s.texto("CSRT");
        r.csrt_id = s.texto("idCSRT");
        if r.csrt.is_some() != r.csrt_id.is_some() {
            return Err(s.erro("CSRT e idCSRT precisam vir juntos"));
        }
        dados.tech_responsible = Some(r);
    }
    Ok(())
}

/// Seção única com valor, já incluída na conferência.
fn secao<'d>(l: &mut Leitura<'d>, nome: &str, tag: &'static str) -> Option<&'d Secao> {
    let s = l.doc.secao(nome).filter(|s| !s.vazia())?;
    l.conferencia.incluir(s, &[Tag(tag)]);
    Some(s)
}

fn ler_totais(l: &mut Leitura<'_>, dados: &mut InvoiceBuildData) -> Result<(), IniError> {
    if let Some(s) = l.doc.secao("Total") {
        // O montador soma os itens; cada total informado é conferido com o XML.
        for chave in TOTAIS_DO_ICMS {
            s.centavos(chave)?;
        }
        dados.v_nf_tot_override = s.centavos("vNFTot")?;
        s.centavos("vProdLiqTot")?;
        l.conferencia.incluir_exceto(
            s,
            &[Tag("total"), Tag("ICMSTot")],
            &["vNFTot", "vProdLiqTot"],
        );
        l.conferencia
            .incluir_exceto(s, &[Tag("total")], TOTAIS_DO_ICMS);
    }
    let tem_servico = dados.items.iter().any(|i| i.issqn.is_some());
    if let Some(s) = secao_do_total(l, "ISSQNtot", "ISSQNtot") {
        let mut t = IssqnTotData::new(s.exige_data("dCompet")?);
        t.v_serv = s.centavos_nao_zero("vServ")?;
        t.v_bc = s.centavos_nao_zero("vBC")?;
        t.v_iss = s.centavos_nao_zero("vISS")?;
        t.v_pis = s.centavos_nao_zero("vPIS")?;
        t.v_cofins = s.centavos_nao_zero("vCOFINS")?;
        t.v_deducao = s.centavos_nao_zero("vDeducao")?;
        t.v_outro = s.centavos_nao_zero("vOutro")?;
        t.v_desc_incond = s.centavos_nao_zero("vDescIncond")?;
        t.v_desc_cond = s.centavos_nao_zero("vDescCond")?;
        t.v_iss_ret = s.centavos_nao_zero("vISSRet")?;
        t.c_reg_trib = s.texto("cRegTrib");
        dados.issqn_tot = Some(t);
    } else if tem_servico {
        let motivo = "seção obrigatória ausente: a nota tem item com ISSQN";
        return Err(IniError::da_secao("ISSQNtot", 0, motivo));
    }
    if let Some(s) = secao_do_total(l, "retTrib", "retTrib") {
        let mut r = RetTribData::new();
        r.v_ret_pis = s.centavos_nao_zero("vRetPIS")?;
        r.v_ret_cofins = s.centavos_nao_zero("vRetCOFINS")?;
        r.v_ret_csll = s.centavos_nao_zero("vRetCSLL")?;
        r.v_bc_irrf = s.centavos_nao_zero("vBCIRRF")?;
        r.v_irrf = s.centavos_nao_zero("vIRRF")?;
        r.v_bc_ret_prev = s.centavos_nao_zero("vBCRetPrev")?;
        r.v_ret_prev = s.centavos_nao_zero("vRetPrev")?;
        dados.ret_trib = Some(r);
    }
    Ok(())
}

fn secao_do_total<'d>(l: &mut Leitura<'d>, nome: &str, tag: &'static str) -> Option<&'d Secao> {
    let s = l.doc.secao(nome).filter(|s| !s.vazia())?;
    l.conferencia.incluir(s, &[Tag("total"), Tag(tag)]);
    Some(s)
}

fn ler_transporte(l: &mut Leitura<'_>) -> Result<Option<TransportData>, IniError> {
    let Some(s) = secao(l, "Transportador", "transp") else {
        return Ok(None);
    };
    let mut t = TransportData::new(s.exige_texto("modFrete")?);
    let mut c = CarrierData::new();
    c.tax_id = documento(s)?;
    c.name = s.texto("xNome");
    c.state_tax_id = s.compacto("IE");
    c.address = s.texto("xEnder");
    c.municipality = s.texto("xMun");
    c.state_code = s.texto("UF");
    let tem_transportador = c.tax_id.is_some()
        || c.name.is_some()
        || c.state_tax_id.is_some()
        || c.address.is_some()
        || c.municipality.is_some()
        || c.state_code.is_some();
    t.carrier = tem_transportador.then_some(c);
    let retencao = ["vServ", "vBCRet", "pICMSRet", "vICMSRet", "CFOP", "cMunFG"];
    if retencao.iter().any(|c| s.chave(c).is_some()) {
        t.retained_icms = Some(RetainedIcmsTransp::new(
            s.exige_centavos("vServ")?,
            s.exige_centavos("vBCRet")?,
            s.exigir("pICMSRet", s.taxa("pICMSRet")?)?,
            s.exige_centavos("vICMSRet")?,
            s.exigir("CFOP", s.compacto("CFOP"))?,
            IbgeCode(s.exige_texto("cMunFG")?),
        ));
    }
    if ["placa", "UFPlaca", "RNTC"]
        .iter()
        .any(|c| s.chave(c).is_some())
    {
        t.vehicle = Some(ler_veiculo(s, "UFPlaca")?);
    }
    t.vagao = s.texto("vagao");
    t.balsa = s.texto("balsa");
    let reboques = l
        .indexadas("Reboque", &[], 5)?
        .into_iter()
        .map(|(_, r)| ler_veiculo(r, "UF"))
        .collect::<Result<Vec<_>, _>>()?;
    t.trailers = (!reboques.is_empty()).then_some(reboques);
    let mut volumes = Vec::new();
    for (posicao, (n, v)) in l.indexadas("Volume", &[], 5000)?.into_iter().enumerate() {
        l.conferencia
            .incluir(v, &[Tag("transp"), Posicao("vol", posicao)]);
        let mut volume = VolumeData::new();
        volume.quantity = v.inteiro("qVol")?;
        volume.species = v.texto("esp");
        volume.brand = v.texto("marca");
        volume.number = v.texto("nVol");
        volume.net_weight = v.quantidade("pesoL", 3)?;
        volume.gross_weight = v.quantidade("pesoB", 3)?;
        let lacres = l
            .indexadas("Lacre", &[n], 5000)?
            .into_iter()
            .map(|(_, s)| s.exige_texto("nLacre"))
            .collect::<Result<Vec<_>, _>>()?;
        volume.seals = (!lacres.is_empty()).then_some(lacres);
        volumes.push(volume);
    }
    t.volumes = (!volumes.is_empty()).then_some(volumes);
    Ok(Some(t))
}

fn ler_veiculo(s: &Secao, uf: &str) -> Result<VehicleData, IniError> {
    let placa = s.exigir("placa", s.compacto("placa"))?;
    let mut v = VehicleData::new(placa, s.exige_texto(uf)?);
    v.rntc = s.texto("RNTC");
    Ok(v)
}

fn ler_cobranca(l: &mut Leitura<'_>) -> Result<Option<BillingData>, IniError> {
    let mut b = BillingData::new();
    if let Some(s) = secao(l, "Fatura", "fat") {
        let mut f = BillingInvoice::new(
            s.exige_texto("nFat")?,
            s.exige_centavos("vOrig")?,
            s.exige_centavos("vLiq")?,
        );
        f.discount_value = s.centavos("vDesc")?;
        b.invoice = Some(f);
    }
    let mut parcelas = Vec::new();
    for (posicao, (_, s)) in l.indexadas("Duplicata", &[], 120)?.into_iter().enumerate() {
        l.conferencia
            .incluir(s, &[Tag("cobr"), Posicao("dup", posicao)]);
        parcelas.push(Installment::new(
            s.exige_texto("nDup")?,
            s.exige_data("dVenc")?,
            s.exige_centavos("vDup")?,
        ));
    }
    b.installments = (!parcelas.is_empty()).then_some(parcelas);
    Ok((b.invoice.is_some() || b.installments.is_some()).then_some(b))
}

fn ler_pagamentos(l: &mut Leitura<'_>, dados: &mut InvoiceBuildData) -> Result<(), IniError> {
    let secoes = l.indexadas("pag", &[], 100)?;
    if secoes.is_empty() {
        let motivo = "a nota precisa de ao menos um pagamento; use tPag=90 para nota sem pagamento";
        return Err(IniError::da_secao("pag001", 0, motivo));
    }
    let mut cartoes = Vec::new();
    for (posicao, (_, s)) in secoes.into_iter().enumerate() {
        // O troco fica fora do detPag no leiaute.
        l.conferencia
            .incluir_exceto(s, &[Tag("pag"), Posicao("detPag", posicao)], &["vTroco"]);
        let mut p = PaymentData::new(s.exige_texto("tPag")?, s.exige_centavos("vPag")?);
        p.ind_pag = s.texto("indPag");
        p.x_pag = s.texto("xPag");
        p.d_pag = s.data("dPag")?;
        p.cnpj_pag = s.cnpj("CNPJPag")?;
        p.uf_pag = s.texto("UFPag");
        dados.payments.push(p);
        let mut c = PaymentCardDetail::new();
        c.integ_type = s.texto("tpIntegra");
        c.card_tax_id = s.cnpj("CNPJ")?;
        c.card_brand = s.texto("tBand");
        c.auth_code = s.texto("cAut");
        c.cnpj_receb = s.cnpj("CNPJReceb")?;
        c.id_term_pag = s.texto("idTermPag");
        cartoes.push(c);
        if let Some(troco) = s.centavos("vTroco")?.filter(|t| t.0 > 0)
            && dados.change_amount.replace(troco).is_some()
        {
            return Err(s.erro_em("vTroco", "o troco já foi informado em outro pagamento"));
        }
    }
    if cartoes.iter().any(|c| c.integ_type.is_some()) {
        dados.payment_card_details = Some(cartoes);
    }
    for (_, s) in l.indexadas("pgtoVinc", &[], 99)? {
        dados.pgto_vinc.push(PgtoVincData::new(
            s.exige_texto("idTransacao")?,
            s.exige_texto("tpMeioPgto")?,
            s.exigir("CNPJReceb", s.cnpj("CNPJReceb")?)?,
            s.exigir("CNPJBasePSP", s.compacto("CNPJBasePSP"))?,
        ));
    }
    Ok(())
}

fn ler_informacoes(l: &mut Leitura<'_>) -> Result<Option<AdditionalInfo>, IniError> {
    let mut i = AdditionalInfo::new();
    if let Some(s) = l.doc.secao("DadosAdicionais") {
        // Em contingência o montador junta o motivo ao texto do contribuinte.
        l.conferencia
            .incluir_exceto(s, &[Tag("infAdic")], &["infCpl"]);
        i.tax_authority_note = s.texto("infAdFisco");
        i.taxpayer_note = s.texto("infCpl");
    }
    let campos = |prefixo| -> Result<Option<Vec<FieldText>>, IniError> {
        let achados = l
            .indexadas(prefixo, &[], 10)?
            .into_iter()
            .map(|(_, s)| {
                Ok(FieldText::new(
                    s.exige_texto("xCampo")?,
                    s.exige_texto("xTexto")?,
                ))
            })
            .collect::<Result<Vec<_>, IniError>>()?;
        Ok((!achados.is_empty()).then_some(achados))
    };
    i.contributor_obs = campos("InfAdic")?;
    i.fiscal_obs = campos("ObsFisco")?;
    let mut processos = Vec::new();
    for (_, s) in l.indexadas("procRef", &[], 100)? {
        let mut p = ProcessRef::new(s.exige_texto("nProc")?, s.exige_texto("indProc")?);
        p.tp_ato = s.texto("tpAto");
        processos.push(p);
    }
    i.process_refs = (!processos.is_empty()).then_some(processos);
    let informado = i.tax_authority_note.is_some()
        || i.taxpayer_note.is_some()
        || i.contributor_obs.is_some()
        || i.fiscal_obs.is_some()
        || i.process_refs.is_some();
    Ok(informado.then_some(i))
}

fn ler_cana(l: &mut Leitura<'_>) -> Result<Option<CanaData>, IniError> {
    let Some(s) = secao(l, "cana", "cana") else {
        return Ok(None);
    };
    let mut dias = Vec::new();
    for (_, d) in l.indexadas("forDia", &[], 31)? {
        dias.push(ForDiaData::new(
            d.exigir("dia", d.inteiro("dia")?)?,
            d.exige_centavos("qtde")?,
        ));
    }
    let mut cana = CanaData::new(
        s.exige_texto("safra")?,
        s.exige_texto("ref")?,
        dias,
        s.exige_centavos("qTotMes")?,
        s.exige_centavos("qTotAnt")?,
        s.exige_centavos("qTotGer")?,
        s.exige_centavos("vFor")?,
        s.exige_centavos("vTotDed")?,
        s.exige_centavos("vLiqFor")?,
    );
    let mut deducoes = Vec::new();
    for (_, d) in l.indexadas("deduc", &[], 10)? {
        deducoes.push(DeducData::new(
            d.exige_texto("xDed")?,
            d.exige_centavos("vDed")?,
        ));
    }
    cana.deducoes = (!deducoes.is_empty()).then_some(deducoes);
    Ok(Some(cana))
}

fn ler_agropecuario(l: &mut Leitura<'_>) -> Result<Option<AgropecuarioData>, IniError> {
    let mut defensivos = Vec::new();
    for (_, s) in l.indexadas("defensivo", &[], 20)? {
        defensivos.push(AgropecuarioDefensivoData::new(
            s.exige_texto("nReceituario")?,
            s.exigir("CPFRespTec", s.cpf("CPFRespTec")?)?,
        ));
    }
    let Some(s) = secao(l, "guiaTransito", "guiaTransito") else {
        return Ok((!defensivos.is_empty()).then_some(AgropecuarioData::Defensivos(defensivos)));
    };
    if !defensivos.is_empty() {
        return Err(s.erro("guia de trânsito e defensivos não podem ir na mesma nota"));
    }
    let mut guia = AgropecuarioGuiaData::new(s.exige_texto("tpGuia")?, s.exige_texto("nGuia")?);
    guia.uf_guia = s.texto("UFGuia");
    guia.serie_guia = s.texto("serieGuia");
    Ok(Some(AgropecuarioData::Guia(guia)))
}
