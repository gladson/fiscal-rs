//! Produtos, serviços e os detalhamentos do item.

use fiscal_core::newtypes::{Cents, Rate};
use fiscal_core::types::{
    AdiData, ArmaData, BemCapitalUsado, CideData, CombData, DFeReferenciadoData, DetExportData,
    DiData, EncerranteData, GCredData, ImpostoDevolData, InvoiceBuildData, InvoiceItemData,
    InvoiceModel, MedData, OrigCombData, RastroData, SefazEnvironment, ValorLiquidoData,
    VeicProdData,
};

use super::conferencia::Passo::{Item, Tag};
use super::{Leitura, reforma, tributos};
use crate::IniError;
use crate::parser::Secao;

pub(super) fn ler(
    l: &mut Leitura<'_>,
    nota: &InvoiceBuildData,
) -> Result<Vec<InvoiceItemData>, IniError> {
    let produtos = l.indexadas("Produto", &[], 990)?;
    if produtos.is_empty() {
        return Err(IniError::da_secao(
            "Produto001",
            0,
            "a nota precisa de ao menos um item",
        ));
    }
    let mut itens = Vec::with_capacity(produtos.len());
    for (n, s) in produtos {
        if !(1..=990).contains(&n) {
            return Err(s.erro("o número do item vai de 1 a 990"));
        }
        // Em homologação o montador troca a descrição do primeiro item da NFC-e.
        let descricao_trocada = n == 1
            && nota.model == InvoiceModel::Nfce
            && nota.environment == SefazEnvironment::Homologation;
        let dispensadas: &[&str] = if descricao_trocada { &["xProd"] } else { &[] };
        l.conferencia.incluir_exceto(s, &[Item(n)], dispensadas);
        let mut item = ler_produto(s, n)?;
        ler_detalhes(l, s, &mut item, n)?;
        tributos::ler(l, s, nota, &mut item, n)?;
        reforma::ler_item(l, &mut item, n)?;
        itens.push(item);
    }
    Ok(itens)
}

fn ler_produto(s: &Secao, n: u32) -> Result<InvoiceItemData, IniError> {
    let mut item = InvoiceItemData::new(
        n,
        s.exige_texto("cProd")?,
        s.exige_texto("xProd")?,
        s.exigir("NCM", s.compacto("NCM"))?,
        s.exigir("CFOP", s.compacto("CFOP"))?,
        s.exige_texto("uCom")?,
        s.exigir("qCom", s.quantidade("qCom", 4)?)?,
        s.exigir("vUnCom", preco_unitario(s, "vUnCom")?)?,
        s.exige_centavos("vProd")?,
        "",
        Rate(0),
        Cents(0),
        "",
        "",
    );
    item.c_ean = s.texto("cEAN");
    item.c_barra = s.texto("cBarra");
    item.c_ean_trib = s.texto("cEANTrib");
    item.c_barra_trib = s.texto("cBarraTrib");
    item.nve.extend(s.texto("NVE"));
    item.cest = s.compacto("CEST");
    item.cest_ind_escala = s.texto("indEscala");
    item.cest_cnpj_fab = s.cnpj("CNPJFab")?;
    item.c_benef = s.texto("cBenef");
    item.tp_cred_pres_ibs_zfm = s.texto("tpCredPresIBSZFM");
    item.extipi = s.texto("EXTIPI");
    item.n_dpi = s.texto("nDPI");
    item.taxable_unit = s.texto("uTrib");
    item.taxable_quantity = s.quantidade("qTrib", 4)?;
    item.taxable_unit_price = preco_unitario(s, "vUnTrib")?;
    item.v_frete = s.centavos_nao_zero("vFrete")?;
    item.v_seg = s.centavos_nao_zero("vSeg")?;
    item.v_desc = s.centavos_nao_zero("vDesc")?;
    item.v_outro = s.centavos_nao_zero("vOutro")?;
    item.ind_tot = s.codigo("indTot", &["0", "1"])?.map(|v| u8::from(v == "1"));
    item.x_ped = s.texto("xPed");
    item.n_item_ped = s.texto("nItemPed");
    item.n_fci = s.texto("nFCI");
    item.n_recopi = s.texto("nRECOPI");
    item.v_tot_trib = s.centavos("vTotTrib")?;
    item.inf_ad_prod = s.texto("infAdProd");
    item.c_ativ_sn = s.texto("cAtivSN");
    item.v_item = s.centavos("vItem")?;
    match s
        .codigo("indBemMovelUsado", &["0", "1", "2", "3"])?
        .as_deref()
    {
        Some("1") => item.ind_bem_movel_usado = Some(true),
        Some("2") => item.bem_capital_usado = Some(BemCapitalUsado::Venda),
        Some("3") => item.bem_capital_usado = Some(BemCapitalUsado::Revenda),
        _ => {}
    }
    let unitario_liquido = s.decimal("vUnComLiq", 2, 10)?;
    let valor_liquido = s.centavos("vProdLiq")?;
    if unitario_liquido.is_some() || valor_liquido.is_some() {
        item.valor_liquido = Some(ValorLiquidoData::new(
            s.exigir("vUnComLiq", unitario_liquido)?,
            s.exigir("vProdLiq", valor_liquido)?,
        ));
    }
    Ok(item)
}

/// O leiaute aceita dez casas no valor unitário, mas o tipo público guarda centavos.
fn preco_unitario(s: &Secao, chave: &str) -> Result<Option<Cents>, IniError> {
    let exato = s.decimal(chave, 2, 10)?;
    s.centavos(chave).map_err(|erro| match exato {
        Some(_) => s.erro_em(
            chave,
            "o tipo público do valor unitário guarda centavos: no máximo 2 casas",
        ),
        None => erro,
    })
}

fn ler_detalhes(
    l: &mut Leitura<'_>,
    produto: &Secao,
    item: &mut InvoiceItemData,
    n: u32,
) -> Result<(), IniError> {
    for (_, s) in l.indexadas("NVE", &[n], 8)? {
        item.nve.push(s.exige_texto("NVE")?);
    }
    if item.nve.len() > 8 {
        return Err(produto.erro("o leiaute aceita no máximo 8 NVE por item"));
    }
    for (_, s) in l.indexadas("gCred", &[n], 4)? {
        let taxa = s.exigir("pCredPresumido", s.taxa4("pCredPresumido")?)?;
        let mut credito = GCredData::new(s.exige_texto("cCredPresumido")?, taxa);
        credito.v_cred_presumido = s.centavos("vCredPresumido")?;
        item.g_cred.push(credito);
    }
    let importacoes = ler_importacoes(l, n)?;
    item.di = (!importacoes.is_empty()).then_some(importacoes);
    let mut exportacoes = Vec::new();
    for (_, s) in l.indexadas("detExport", &[n], 500)? {
        let mut e = DetExportData::new();
        e.n_draw = s.texto("nDraw");
        e.n_re = s.texto("nRE");
        e.ch_nfe = s.chave_acesso("chNFe")?;
        e.q_export = s.quantidade("qExport", 4)?;
        exportacoes.push(e);
    }
    item.det_export = (!exportacoes.is_empty()).then_some(exportacoes);
    let mut lotes = Vec::new();
    for (_, s) in l.indexadas("rastro", &[n], 500)? {
        let mut lote = RastroData::new(
            s.exige_texto("nLote")?,
            s.exigir("qLote", s.quantidade("qLote", 3)?)?,
            s.exige_data("dFab")?,
            s.exige_data("dVal")?,
        );
        lote.c_agreg = s.texto("cAgreg");
        lotes.push(lote);
    }
    item.rastro = (!lotes.is_empty()).then_some(lotes);
    ler_produto_especifico(l, produto, item, n)?;
    item.comb = ler_combustivel(l, n)?;
    if let Some(s) = l.doc.do_indice("impostoDevol", &[n])? {
        l.conferencia.incluir(s, &[Item(n), Tag("impostoDevol")]);
        item.imposto_devol = Some(ImpostoDevolData::new(
            s.exigir("pDevol", s.taxa("pDevol")?)?,
            s.exige_centavos("vIPIDevol")?,
        ));
    }
    ler_dfe_referenciado(l, item, n)
}

fn ler_dfe_referenciado(
    l: &Leitura<'_>,
    item: &mut InvoiceItemData,
    n: u32,
) -> Result<(), IniError> {
    let unico = l.doc.do_indice("DFeReferenciado", &[n])?;
    let varios = l.indexadas("DFeReferenciado", &[n], 99)?;
    let secoes: Vec<&Secao> = unico
        .into_iter()
        .chain(varios.into_iter().map(|(_, s)| s))
        .collect();
    for s in secoes {
        let chave = s.exigir("chaveAcesso", s.chave_acesso("chaveAcesso")?)?;
        let mut dfe = DFeReferenciadoData::new(chave);
        dfe.n_item = s.texto("nItem");
        dfe.ind_ref_perda = s.codigo("indRefPerda", &["1", "2", "3"])?;
        if item.dfe_referenciado.is_none() {
            item.dfe_referenciado = Some(dfe);
        } else {
            item.dfe_referenciados.push(dfe);
        }
    }
    Ok(())
}

fn ler_importacoes(l: &Leitura<'_>, n: u32) -> Result<Vec<DiData>, IniError> {
    let mut importacoes = Vec::new();
    for (i, s) in l.indexadas("DI", &[n], 100)? {
        let mut adicoes = Vec::new();
        for (_, a) in l.indexadas("LADI", &[n, i], 999)? {
            let mut adicao =
                AdiData::new(a.exige_texto("nSeqAdic")?, a.exige_texto("cFabricante")?);
            adicao.n_adicao = a.texto("nAdicao");
            adicao.v_desc_di = a.centavos_nao_zero("vDescDI")?;
            adicao.n_draw = a.texto("nDraw");
            adicoes.push(adicao);
        }
        if adicoes.is_empty() {
            return Err(s.erro(format!("faltam as adições [LADI{n:03}{i:03}001]")));
        }
        let mut di = DiData::new(
            s.exige_texto("nDI")?,
            s.exige_data("dDI")?,
            s.exige_texto("xLocDesemb")?,
            s.exige_texto("UFDesemb")?,
            s.exige_data("dDesemb")?,
            s.exige_texto("tpViaTransp")?,
            s.exige_texto("tpIntermedio")?,
            s.exige_texto("cExportador")?,
            adicoes,
        );
        di.v_afrmm = s.centavos("vAFRMM")?;
        di.cnpj = s.cnpj("CNPJ")?;
        di.cpf = s.cpf("CPF")?;
        if di.cnpj.is_some() && di.cpf.is_some() {
            return Err(s.erro_em("CPF", "não pode ir junto com o CNPJ"));
        }
        di.uf_terceiro = s.texto("UFTerceiro");
        importacoes.push(di);
    }
    Ok(importacoes)
}

/// Veículo, medicamento, arma e papel imune ocupam o mesmo lugar no leiaute.
fn ler_produto_especifico(
    l: &Leitura<'_>,
    produto: &Secao,
    item: &mut InvoiceItemData,
    n: u32,
) -> Result<(), IniError> {
    if let Some(s) = l.doc.do_indice("Veiculo", &[n])? {
        let t = |chave| s.exige_texto(chave);
        item.veic_prod = Some(VeicProdData::new(
            t("tpOp")?,
            t("chassi")?,
            t("cCor")?,
            t("xCor")?,
            t("pot")?,
            t("cilin")?,
            t("pesoL")?,
            t("pesoB")?,
            t("nSerie")?,
            t("tpComb")?,
            t("nMotor")?,
            t("CMT")?,
            t("dist")?,
            t("anoMod")?,
            t("anoFab")?,
            t("tpPint")?,
            t("tpVeic")?,
            t("espVeic")?,
            t("VIN")?,
            t("condVeic")?,
            t("cMod")?,
            t("cCorDENATRAN")?,
            t("lota")?,
            t("tpRest")?,
        ));
    }
    if let Some(s) = l.doc.do_indice("Medicamento", &[n])? {
        let mut med = MedData::new(s.exige_centavos("vPMC")?);
        med.c_prod_anvisa = s.texto("cProdANVISA");
        med.x_motivo_isencao = s.texto("xMotivoIsencao");
        item.med = Some(med);
    }
    let mut armas = Vec::new();
    for (_, s) in l.indexadas("Arma", &[n], 500)? {
        armas.push(ArmaData::new(
            s.exige_texto("tpArma")?,
            s.exige_texto("nSerie")?,
            s.exige_texto("nCano")?,
            s.exige_texto("descr")?,
        ));
    }
    item.arma = (!armas.is_empty()).then_some(armas);
    let grupos = [
        item.veic_prod.is_some(),
        item.med.is_some(),
        item.arma.is_some(),
        item.n_recopi.is_some(),
    ];
    if grupos.into_iter().filter(|g| *g).count() > 1 {
        let motivo = "veículo, medicamento, arma e nRECOPI não podem ir no mesmo item";
        return Err(produto.erro(motivo));
    }
    Ok(())
}

fn ler_combustivel(l: &mut Leitura<'_>, n: u32) -> Result<Option<CombData>, IniError> {
    let Some(s) = l.doc.do_indice("Combustivel", &[n])? else {
        return Ok(None);
    };
    l.conferencia.incluir(s, &[Item(n), Tag("comb")]);
    let mut comb = CombData::new(
        s.exige_texto("cProdANP")?,
        s.exige_texto("descANP")?,
        s.exige_texto("UFCons")?,
    );
    comb.p_glp = s.decimal("pGLP", 4, 4)?;
    comb.p_gn_n = s.decimal("pGNn", 4, 4)?;
    comb.p_gn_i = s.decimal("pGNi", 4, 4)?;
    comb.v_part = s.decimal("vPart", 2, 2)?;
    comb.codif = s.texto("CODIF");
    comb.q_temp = s.decimal("qTemp", 4, 4)?;
    comb.p_bio = s.decimal("pBio", 4, 4)?;
    if let Some(c) = l.doc.do_indice("CIDE", &[n])? {
        comb.cide = Some(CideData::new(
            c.exige_decimal("qBCProd", 4, 4)?,
            c.exige_decimal("vAliqProd", 4, 4)?,
            c.exige_decimal("vCIDE", 2, 2)?,
        ));
    }
    if let Some(e) = l.doc.do_indice("encerrante", &[n])? {
        let mut encerrante = EncerranteData::new(
            e.exige_texto("nBico")?,
            e.exige_texto("nTanque")?,
            e.exige_decimal("vEncIni", 3, 3)?,
            e.exige_decimal("vEncFin", 3, 3)?,
        );
        encerrante.n_bomba = e.texto("nBomba");
        comb.encerrante = Some(encerrante);
    }
    let mut origens = Vec::new();
    for (_, o) in l.indexadas("origComb", &[n], 30)? {
        origens.push(OrigCombData::new(
            o.exige_texto("indImport")?,
            o.exige_texto("cUFOrig")?,
            o.exige_decimal("pOrig", 4, 4)?,
        ));
    }
    comb.orig_comb = (!origens.is_empty()).then_some(origens);
    Ok(Some(comb))
}
