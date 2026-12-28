//! Conferência dos campos da reforma na NF-e e na NFC-e, regra por regra.

mod comum;

use fiscal_core::newtypes::{Cents, IbgeCode};
use fiscal_core::tax_ibs_cbs::*;
use fiscal_core::tax_issqn::IssqnData;
use fiscal_core::types::*;
use fiscal_core::xml_builder::access_key::calculate_mod11;
use fiscal_ibscbs::conferencia::{
    ATIVIDADE_DO_SIMPLES, GRUPOS_DO_SIMPLES, IDENTIFICACAO_DO_PRODUTO, REGIME_DO_SIMPLES,
};
use fiscal_ibscbs::{Erro, conferir_campos_nfe, conferir_nfe, conferir_valor_total_nfe};

type Nota = InvoiceBuildData;
/// Nota de partida sem divergência, o que muda nela e as regras que passam a falhar.
type Caso = (fn() -> Nota, fn(&mut Nota), &'static [(&'static str, u16)]);

/// Chave válida do modelo, diferente para cada número.
fn chave(modelo: &str, numero: u32) -> String {
    let base = format!("3527021122233300018{}{modelo}001{numero:09}112345678", 1);
    format!("{base}{}", calculate_mod11(&base))
}

fn dfe(modelo: &str, numero: u32) -> DFeReferenciadoData {
    DFeReferenciadoData::new(chave(modelo, numero))
}

fn referencias(modelos: &[&str]) -> Option<Vec<ReferenceDoc>> {
    let referencia = |(numero, modelo): (u32, &&str)| ReferenceDoc::Nfe {
        access_key: chave(modelo, numero),
    };
    Some((1..).zip(modelos).map(referencia).collect())
}

fn com_classe(data: &str, classe: &str) -> Nota {
    let mut nota = comum::nota(data);
    nota.items
        .push(comum::produto(1, IbsCbsData::new(&classe[..3], classe)));
    nota
}

fn normal() -> Nota {
    com_classe("2027-03-01", "000001")
}

fn nfce() -> Nota {
    let mut nota = normal();
    nota.model = InvoiceModel::Nfce;
    nota
}

fn debito(tipo: &str, classe: &str) -> Nota {
    let mut nota = com_classe("2027-03-01", classe);
    nota.purpose_code = Some(6);
    nota.tp_nf_debito = Some(tipo.into());
    nota.items[0].so_ibs_cbs = true;
    if matches!(tipo, "04" | "09") {
        nota.items[0].dfe_referenciado = Some(dfe("55", 1));
    }
    nota
}

fn credito(tipo: &str, classe: &str) -> Nota {
    let mut nota = com_classe("2029-01-02", classe);
    nota.purpose_code = Some(5);
    nota.tp_nf_credito = Some(tipo.into());
    nota.operation_type = Some(0);
    nota.items[0].so_ibs_cbs = true;
    if matches!(tipo, "01" | "03" | "04") {
        nota.references = referencias(&["55"]);
    }
    if tipo == "06" {
        nota.items[0].dfe_referenciado = Some(dfe("55", 1));
    }
    nota
}

/// Perda em estoque que estorna IBS, CBS e ICMS.
fn perda() -> Nota {
    let mut nota = debito("07", "410030");
    nota.items[0].so_ibs_cbs = false;
    nota.items[0].dfe_referenciados = vec![dfe("55", 1).ind_ref_perda("3")];
    ibs_cbs(&mut nota).g_estorno_cred = Some(GEstornoCredData::new("1.00", "1.00"));
    nota
}

/// Pagamento antecipado, que troca o ICMS pelo previsto.
fn antecipado() -> Nota {
    let mut nota = debito("06", "000001");
    nota.items[0].v_icms_previsto = Some(Cents(18_000));
    nota
}

fn com_antecipacao() -> Nota {
    let mut nota = normal();
    let chaves = vec![chave("55", 1), chave("55", 2)];
    nota.items[0].pag_antecipado = Some(PagAntecipadoData::new(chaves));
    nota
}

fn importacao() -> Nota {
    let mut nota = normal();
    nota.items[0].n_dpi = Some(format!(
        "26BR0000012345{}",
        calculate_mod11("26BR0000012345")
    ));
    nota.items[0].ii_v_bc = Some(Cents(100_000));
    nota
}

fn contranota() -> Nota {
    let mut nota = normal();
    nota.operation_type = Some(0);
    nota.issuer.c_ind_op_cn = Some("1".into());
    nota.references = referencias(&["55"]);
    nota
}

fn devolucao() -> Nota {
    let mut nota = normal();
    nota.purpose_code = Some(4);
    nota.items[0].dfe_referenciado = Some(dfe("55", 1));
    nota
}

fn retirada() -> Nota {
    let mut nota = normal();
    nota.c_ind_op = Some("010104".into());
    nota.withdrawal = Some(LocationData::new(
        "11222333000181",
        "Rua Um",
        "1",
        "Centro",
        IbgeCode("1302603".into()),
        "Manaus",
        "AM",
    ));
    nota
}

fn simples() -> Nota {
    let mut nota = normal();
    nota.issuer.tax_regime = TaxRegime::SimplesNacional;
    nota.items[0].c_ativ_sn = Some("01".into());
    nota.items[0].ibs_cbs = Some(IbsCbsData::new("000", "000001").g_trib_sn(grupo_sn(true)));
    nota
}

fn grupo_sn(com_ibs: bool) -> GTribSnData {
    let grupo = GTribSnData::new(GTributoSnData::new("1.20", "12.00"));
    if com_ibs {
        grupo.g_ibs_sn(GTributoSnData::new("0.20", "2.00"))
    } else {
        grupo
    }
}

fn ibs_cbs(nota: &mut Nota) -> &mut IbsCbsData {
    nota.items[0].ibs_cbs.as_mut().unwrap()
}

fn classe(nota: &mut Nota, codigo: &str) {
    nota.items[0].ibs_cbs = Some(IbsCbsData::new(&codigo[..3], codigo));
}

fn regras(nota: &Nota) -> Vec<(&'static str, Option<u16>)> {
    let divergencias = conferir_campos_nfe(nota).unwrap();
    divergencias.iter().map(|d| (d.regra, d.rejeicao)).collect()
}

fn conferir(casos: &[Caso]) {
    for (n, (partida, alterar, esperadas)) in casos.iter().enumerate() {
        let mut nota = partida();
        assert_eq!(regras(&nota), [], "partida do caso {n}, {esperadas:?}");
        alterar(&mut nota);
        let esperadas: Vec<_> = esperadas.iter().map(|(r, c)| (*r, Some(*c))).collect();
        assert_eq!(regras(&nota), esperadas, "caso {n}");
    }
}

#[test]
fn notas_validas_passam() {
    let debitos = [
        ("01", "800002"),
        ("02", "811001"),
        ("04", "000001"),
        ("05", "800001"),
        ("08", "811003"),
        ("09", "000001"),
    ];
    for (tipo, classe) in debitos {
        // O tipo 08 está bloqueado.
        let esperadas: &[_] = if tipo == "08" {
            &[("B25.1-30", Some(1289))]
        } else {
            &[]
        };
        assert_eq!(regras(&debito(tipo, classe)), esperadas, "débito {tipo}");
    }
    let creditos = [
        ("01", "000001"),
        ("02", "810001"),
        ("03", "000001"),
        ("04", "000001"),
        ("05", "800001"),
        ("06", "000001"),
    ];
    for (tipo, classe) in creditos {
        assert_eq!(regras(&credito(tipo, classe)), [], "crédito {tipo}");
    }
}

#[test]
fn tipo_da_nota_de_credito_e_de_debito() {
    let nota_04 = || debito("04", "000001");
    let credito_01 = || credito("01", "000001");
    let credito_02 = || credito("02", "810001");
    let credito_03 = || credito("03", "000001");
    conferir(&[
        (
            normal,
            |n| n.tp_nf_debito = Some("04".into()),
            &[("B25.1-10", 1139), ("VC01-30", 1038)],
        ),
        (nota_04, |n| n.tp_nf_debito = None, &[("B25.1-20", 1009)]),
        (
            nota_04,
            |n| n.operation_type = Some(0),
            &[("B25-120", 1162)],
        ),
        (
            normal,
            |n| n.tp_nf_credito = Some("05".into()),
            &[("B25.2-10", 1163), ("UB14-80", 1201)],
        ),
        (
            credito_01,
            |n| n.tp_nf_credito = None,
            &[("B25.2-20", 1164)],
        ),
        (
            credito_01,
            |n| n.operation_type = Some(1),
            &[("B25-110", 1161)],
        ),
        (
            credito_02,
            |n| n.issued_at = comum::nota("2028-12-31").issued_at,
            &[("B25.2-30", 1145)],
        ),
        (
            credito_02,
            |n| n.references = referencias(&["55"]),
            &[("B25-65", 1027)],
        ),
        (credito_01, |n| n.references = None, &[("B25-30", 254)]),
        (
            credito_01,
            |n| n.references = referencias(&["55", "55"]),
            &[("B25-40", 255)],
        ),
        (
            credito_01,
            |n| n.references = referencias(&["65"]),
            &[("B25-100", 1003)],
        ),
        // O retorno por recusa aceita também a NFC-e.
        (credito_03, |n| n.references = referencias(&["65"]), &[]),
        (
            credito_03,
            |n| n.references = referencias(&["57"]),
            &[("B25-100", 1003)],
        ),
        (normal, |n| n.purpose_code = Some(2), &[("B25-30", 254)]),
        (
            normal,
            |n| {
                let chaves = vec![chave("55", 1)];
                n.pag_antecipado = Some(PagAntecipadoData::new(chaves));
            },
            &[("BC01-10", 1290)],
        ),
    ]);
}

#[test]
fn local_da_operacao() {
    conferir(&[
        (retirada, |n| n.withdrawal = None, &[("B25d-30", 1110)]),
        (retirada, |n| n.c_ind_op = Some("010105".into()), &[]),
        (
            retirada,
            |n| n.c_ind_op = Some("010101".into()),
            &[("B25d-20", 1102)],
        ),
        (
            nfce,
            |n| n.c_ind_op = Some("010104".into()),
            &[("B25d-10", 1099)],
        ),
    ]);
}

#[test]
fn emitente_e_destinatario() {
    fn destino(n: &mut Nota) -> &mut RecipientData {
        n.recipient.as_mut().unwrap()
    }
    conferir(&[
        (
            normal,
            |n| n.issuer.isuf_emit = Some("100000001".into()),
            &[],
        ),
        (
            normal,
            |n| {
                n.issuer.isuf_emit = Some("100000001".into());
                n.issuer.city_code = IbgeCode("3550308".into());
            },
            &[("C22-10", 1185)],
        ),
        (
            normal,
            |n| n.issuer.id_adicional = Some("52998224725".into()),
            &[],
        ),
        (
            normal,
            |n| n.issuer.id_adicional = Some("52998224724".into()),
            &[("C24-20", 1292)],
        ),
        (
            normal,
            |n| n.issuer.id_adicional = Some("11111111111".into()),
            &[("C24-20", 1292)],
        ),
        (
            normal,
            |n| n.issuer.id_adicional = Some("11222333000181".into()),
            &[("C25-10", 1293)],
        ),
        (
            normal,
            |n| {
                n.issuer.tax_id = "52998224725".into();
                n.issuer.id_adicional = Some("12ABC34501DE35".into());
            },
            &[],
        ),
        (
            normal,
            |n| {
                n.issuer.tax_id = "52998224725".into();
                n.issuer.id_adicional = Some("12ABC34501DE36".into());
            },
            &[("C25-20", 1294)],
        ),
        (
            normal,
            |n| {
                n.issuer.tax_id = "52998224725".into();
                n.issuer.id_adicional = Some("52998224725".into());
            },
            &[("C24-10", 1291)],
        ),
        (
            normal,
            |n| destino(n).id_adicional = Some("52998224724".into()),
            &[("E22-20", 1300)],
        ),
        (
            normal,
            |n| destino(n).id_adicional = Some("11222333000181".into()),
            &[("E23-10", 1301)],
        ),
        (
            normal,
            |n| {
                destino(n).tax_id = "52998224725".into();
                destino(n).id_adicional = Some("52998224725".into());
            },
            &[("E22-10", 1299)],
        ),
        (
            normal,
            |n| {
                destino(n).tax_id = "52998224725".into();
                destino(n).id_adicional = Some("11222333000180".into());
            },
            &[("E23-20", 1302)],
        ),
    ]);
}

#[test]
fn contranota_do_produtor() {
    conferir(&[
        (contranota, |n| n.references = None, &[("C27-10", 1297)]),
        (
            contranota,
            |n| n.operation_type = Some(1),
            &[("C26-20", 1296)],
        ),
        (
            nfce,
            |n| n.issuer.c_ind_op_cn = Some("1".into()),
            &[("C26-10", 1295)],
        ),
    ]);
}

#[test]
fn vinculo_com_o_pagamento() {
    let vinculo = |cnpj: &str| PgtoVincData::new("1", "17", cnpj, "11222333");
    let mut nota = normal();
    nota.pgto_vinc = vec![vinculo("11222333000181"), vinculo("12ABC34501DE35")];
    assert_eq!(regras(&nota), []);
    nota.pgto_vinc.push(vinculo("11222333000182"));
    let divergencias = conferir_campos_nfe(&nota).unwrap();
    assert_eq!(regras(&nota), [("YC06-10", Some(1274))]);
    assert_eq!(divergencias[0].motivo, "CNPJReceb inválido no pagamento 3");
}

#[test]
fn grupos_de_imposto_por_tipo_de_nota() {
    let debito_01 = || debito("01", "800002");
    let compra_paga = || {
        let mut nota = normal();
        nota.compra_gov = Some(CompraGovData::new("1", "0.00", "2"));
        nota.items[0].so_ibs_cbs = true;
        nota
    };
    let vedado: &[_] = &[("B25-80", 1001)];
    conferir(&[
        (
            normal,
            |n| n.items[0].so_ibs_cbs = true,
            &[("B25-90", 1002)],
        ),
        (debito_01, |n| n.items[0].so_ibs_cbs = false, vedado),
        (
            debito_01,
            |n| n.items[0].ipi_cst = Some("53".into()),
            vedado,
        ),
        (debito_01, |n| n.items[0].ii_v_bc = Some(Cents(1)), vedado),
        (
            debito_01,
            |n| n.items[0].issqn = Some(IssqnData::new(0, 0, 0, "1302603", "01.01")),
            vedado,
        ),
        (compra_paga, |n| n.items[0].so_ibs_cbs = false, vedado),
        // O pagamento antecipado aceita IPI, e PIS e COFINS só até fevereiro.
        (antecipado, |n| n.items[0].ipi_cst = Some("53".into()), &[]),
        (antecipado, |n| n.items[0].so_ibs_cbs = false, vedado),
        (
            antecipado,
            |n| {
                n.issued_at = comum::nota("2027-02-28").issued_at;
                n.items[0].so_ibs_cbs = false;
            },
            &[],
        ),
    ]);
}

#[test]
fn icms_previsto() {
    conferir(&[
        (
            nfce,
            |n| n.items[0].v_icms_previsto = Some(Cents(1)),
            &[("NB01-10", 1280)],
        ),
        (
            normal,
            |n| n.items[0].v_icms_previsto = Some(Cents(1)),
            &[("NB01-20", 1280)],
        ),
        (
            antecipado,
            |n| n.items[0].v_icms_previsto = None,
            &[("NB01-30", 1281)],
        ),
        // A exigência começa em 01/03/2027 na produção e um mês antes na homologação.
        (
            antecipado,
            |n| {
                n.issued_at = comum::nota("2027-02-28").issued_at;
                n.items[0].v_icms_previsto = None;
            },
            &[],
        ),
        (
            antecipado,
            |n| {
                n.issued_at = comum::nota("2027-02-01").issued_at;
                n.environment = SefazEnvironment::Homologation;
                n.items[0].v_icms_previsto = None;
            },
            &[("NB01-30", 1281)],
        ),
    ]);
}

#[test]
fn classe_por_tipo_de_nota() {
    let debito_01 = || debito("01", "800002");
    let credito_05 = || credito("05", "800001");
    conferir(&[
        (normal, |n| classe(n, "800002"), &[("UB14-60", 1202)]),
        (normal, |n| classe(n, "410030"), &[("UB14-60", 1202)]),
        (debito_01, |n| classe(n, "000001"), &[("UB14-70", 1200)]),
        (
            debito_01,
            |n| classe(n, "811001"),
            &[("UB14-60", 1202), ("UB14-70", 1200)],
        ),
        (credito_05, |n| classe(n, "000001"), &[("UB14-80", 1201)]),
        // A NFC-e fica fora das três regras.
        (nfce, |n| classe(n, "800002"), &[]),
    ]);
}

#[test]
fn dpi_e_valor_liquido() {
    conferir(&[
        (
            importacao,
            |n| n.items[0].n_dpi = Some("26BR00000123450".into()),
            &[("I07-20", 1304)],
        ),
        (
            importacao,
            |n| n.items[0].ii_v_bc = None,
            &[("I07-30", 1305)],
        ),
        (
            nfce,
            |n| n.items[0].n_dpi = Some("26BR00000123450".into()),
            &[("I07-10", 1303)],
        ),
    ]);
    // 3 x 33,3333333333 = 100,00, com um centavo de tolerância.
    let liquido = |unitario: &str, total| {
        let mut nota = normal();
        nota.items[0].quantity = 3.0;
        nota.items[0].valor_liquido = Some(ValorLiquidoData::new(unitario, Cents(total)));
        nota
    };
    for total in [9_999, 10_000, 10_001] {
        assert_eq!(regras(&liquido("33.3333333333", total)), [], "{total}");
    }
    for total in [9_998, 10_002] {
        let esperada = [("I11c-20", Some(1279))];
        assert_eq!(
            regras(&liquido("33.3333333333", total)),
            esperada,
            "{total}"
        );
    }
    // Só vale para a nota normal.
    let mut devolvida = liquido("33.3333333333", 1);
    devolvida.purpose_code = Some(4);
    devolvida.references = referencias(&["55"]);
    assert_eq!(regras(&devolvida), []);
    for texto in ["", "1,5", "-1", "1.", ".5", "1.12345678901"] {
        let erro = conferir_campos_nfe(&liquido(texto, 1)).unwrap_err();
        assert!(
            matches!(
                erro,
                Erro::NumeroInvalido {
                    campo: "vUnComLiq",
                    ..
                }
            ),
            "{texto}: {erro}"
        );
    }
}

#[test]
fn documentos_referenciados() {
    let debito_04 = || debito("04", "000001");
    let credito_01 = || credito("01", "000001");
    let credito_06 = || credito("06", "000001");
    let usado = || {
        let mut nota = normal();
        nota.items[0].ind_bem_movel_usado = Some(true);
        nota.items[0].dfe_referenciado = Some(dfe("55", 1));
        nota
    };
    /// Chave com o código numérico zerado, que não fecha o dígito.
    fn sigilosa() -> DFeReferenciadoData {
        let c = chave("55", 1);
        DFeReferenciadoData::new(format!("{}00000000{}", &c[..35], &c[43..]))
    }
    conferir(&[
        (
            nfce,
            |n| n.items[0].dfe_referenciado = Some(dfe("55", 1)),
            &[("VC01-10", 708)],
        ),
        (
            normal,
            |n| {
                n.print_format = Some("6".into());
                n.items[0].dfe_referenciado = Some(dfe("55", 1));
            },
            &[("VC01-10", 708)],
        ),
        (
            debito_04,
            |n| n.references = referencias(&["55"]),
            &[("VC01-20", 1010)],
        ),
        (
            debito_04,
            |n| n.items[0].dfe_referenciado = None,
            &[("VC01-30", 1038)],
        ),
        (
            credito_06,
            |n| n.items[0].dfe_referenciado = None,
            &[("VC01-30", 1038)],
        ),
        (
            usado,
            |n| n.items[0].dfe_referenciado = None,
            &[("VC01-30", 1038)],
        ),
        (
            normal,
            |n| ibs_cbs(n).g_estorno_cred = Some(GEstornoCredData::new("1.00", "1.00")),
            &[("VC01-30", 1038)],
        ),
        (
            credito_01,
            |n| n.items[0].dfe_referenciado = Some(dfe("55", 1)),
            &[("VC01-20", 1010), ("VC01-40", 1042)],
        ),
        (
            devolucao,
            |n| n.items[0].dfe_referenciado = None,
            &[("VC01-50", 321)],
        ),
        (
            devolucao,
            |n| {
                n.items[0].dfe_referenciado = None;
                n.items[0].cfop = "5921".into();
            },
            &[],
        ),
        (
            debito_04,
            |n| n.items[0].dfe_referenciados = vec![dfe("55", 1).n_item("2")],
            &[("VC01-60", 1326)],
        ),
        (
            debito_04,
            |n| n.items[0].dfe_referenciados = vec![dfe("55", 2)],
            &[("VC01-60", 1326), ("VC02-30", 1130)],
        ),
        (
            usado,
            |n| n.items[0].dfe_referenciado = Some(sigilosa()),
            &[],
        ),
        (
            debito_04,
            |n| n.items[0].dfe_referenciado = Some(sigilosa()),
            &[("VC02-03", 1329)],
        ),
        (
            normal,
            |n| n.items[0].dfe_referenciado = Some(dfe("65", 1)),
            &[("VC02-40", 679)],
        ),
        (
            normal,
            |n| n.items[0].dfe_referenciado = Some(dfe("59", 1)),
            &[("VC02-40", 679)],
        ),
        (
            debito_04,
            |n| n.items[0].dfe_referenciado = Some(dfe("65", 1)),
            &[],
        ),
        (
            devolucao,
            |n| n.items[0].dfe_referenciado = Some(dfe("65", 1)),
            &[],
        ),
    ]);
    // O tipo 03 está bloqueado, mas as regras dele continuam na NT.
    let mut nota = debito("03", "811002");
    nota.items[0].dfe_referenciado = Some(dfe("55", 1).n_item("1"));
    let esperadas = [("B25.1-30", Some(1289)), ("VC03-10", Some(1039))];
    assert_eq!(regras(&nota), esperadas);
}

#[test]
fn chave_de_acesso_invalida() {
    let boa = chave("55", 1);
    let com_digito = |base: &str| format!("{base}{}", calculate_mod11(base));
    let ruins = [
        String::new(),
        boa[..43].into(),
        format!("{}é", &boa[..42]),
        com_digito(&format!("99{}", &boa[2..43])),
        com_digito(&format!("{}13{}", &boa[..4], &boa[6..43])),
    ];
    for ruim in ruins {
        let mut nota = normal();
        nota.items[0].dfe_referenciado = Some(DFeReferenciadoData::new(ruim.clone()));
        assert_eq!(regras(&nota), [("VC02-03", Some(1329))], "{ruim}");
    }
}

#[test]
fn perda_em_estoque() {
    fn indicar(n: &mut Nota, indicador: &str) {
        n.items[0].dfe_referenciados = vec![dfe("55", 1).ind_ref_perda(indicador)];
    }
    let so_icms = || {
        let mut nota = perda();
        nota.items[0].ibs_cbs = Some(IbsCbsData::new("410", "410029"));
        indicar(&mut nota, "2");
        nota
    };
    conferir(&[
        // Um documento por tributo, de notas diferentes, também serve.
        (
            perda,
            |n| {
                let (um, dois) = (dfe("55", 1), dfe("55", 2));
                n.items[0].dfe_referenciados = vec![um.ind_ref_perda("1"), dois.ind_ref_perda("2")];
            },
            &[],
        ),
        (normal, |n| indicar(n, "1"), &[("VC04-10", 1331)]),
        (
            perda,
            |n| n.items[0].dfe_referenciados.push(dfe("55", 2)),
            &[("VC04-20", 1332)],
        ),
        (perda, |n| indicar(n, "1"), &[("VC04-60", 1337)]),
        (
            perda,
            |n| indicar(n, "2"),
            &[("VC01-70", 1327), ("VC04-50", 1336)],
        ),
        (perda, |n| n.items[0].ibs_cbs = None, &[("VC04-30", 1333)]),
        (
            perda,
            |n| n.items[0].so_ibs_cbs = true,
            &[("VC04-40", 1335)],
        ),
        (so_icms, |n| indicar(n, "3"), &[("VC04-32", 1334)]),
    ]);
}

#[test]
fn pagamento_antecipado_no_item() {
    fn chaves(n: &mut Nota) -> &mut Vec<String> {
        &mut n.items[0].pag_antecipado.as_mut().unwrap().ref_nfe
    }
    conferir(&[
        (
            nfce,
            |n| n.items[0].pag_antecipado = com_antecipacao().items[0].pag_antecipado.clone(),
            &[("VD01-10", 1146)],
        ),
        (
            com_antecipacao,
            |n| n.pag_antecipado = n.items[0].pag_antecipado.clone(),
            &[("BC01-10", 1290), ("VD01-20", 1338)],
        ),
        (
            com_antecipacao,
            |n| chaves(n)[1] = chave("55", 1),
            &[("VD03-05", 1339)],
        ),
        (
            com_antecipacao,
            |n| {
                let boa = chave("55", 1);
                let outro = if boa.ends_with('0') { '1' } else { '0' };
                chaves(n)[0] = format!("{}{outro}", &boa[..43]);
            },
            &[("VD03-10", 1340)],
        ),
        (
            com_antecipacao,
            |n| chaves(n)[0] = chave("65", 1),
            &[("VD03-20", 1341)],
        ),
    ]);
}

/// Regras de preenchimento sem rejeição publicada.
#[test]
fn orientacoes_sem_codigo_oficial() {
    fn regime(n: &mut Nota, crt: TaxRegime, regime: Option<&str>, com_atividade: bool) {
        n.issuer.tax_regime = crt;
        n.issuer.tp_regime_ibs_cbs = regime.map(Into::into);
        n.items[0].c_ativ_sn = com_atividade.then(|| "01".into());
    }
    type Orientacao = (fn(&mut Nota), &'static [&'static str]);
    use TaxRegime::{Normal, SimplesExcess, SimplesNacional};
    let casos: [Orientacao; 22] = [
        (|_| {}, &[]),
        (|n| n.items[0].c_ativ_sn = None, &[ATIVIDADE_DO_SIMPLES]),
        (|n| ibs_cbs(n).g_trib_sn = None, &[GRUPOS_DO_SIMPLES]),
        (
            |n| ibs_cbs(n).g_trib_sn = Some(grupo_sn(false)),
            &[GRUPOS_DO_SIMPLES],
        ),
        // Regime 1: IBS e CBS por fora do Simples.
        (
            |n| regime(n, SimplesNacional, Some("1"), true),
            &[GRUPOS_DO_SIMPLES],
        ),
        (
            |n| {
                regime(n, SimplesNacional, Some("1"), true);
                ibs_cbs(n).g_trib_sn = None;
            },
            &[],
        ),
        // Excesso de sublimite: só a CBS fica no Simples.
        (
            |n| regime(n, SimplesExcess, None, true),
            &[GRUPOS_DO_SIMPLES],
        ),
        (
            |n| {
                regime(n, SimplesExcess, None, true);
                ibs_cbs(n).g_trib_sn = Some(grupo_sn(false));
            },
            &[],
        ),
        // Opção pendente, com CRT 3.
        (|n| regime(n, Normal, Some("2"), true), &[]),
        (
            |n| regime(n, Normal, Some("2"), false),
            &[ATIVIDADE_DO_SIMPLES],
        ),
        (|n| regime(n, Normal, Some("3"), true), &[GRUPOS_DO_SIMPLES]),
        (|n| regime(n, Normal, Some("4"), true), &[GRUPOS_DO_SIMPLES]),
        (|n| regime(n, Normal, None, false), &[GRUPOS_DO_SIMPLES]),
        (
            |n| regime(n, Normal, None, true),
            &[ATIVIDADE_DO_SIMPLES, GRUPOS_DO_SIMPLES],
        ),
        (
            |n| regime(n, Normal, Some("1"), false),
            &[REGIME_DO_SIMPLES, GRUPOS_DO_SIMPLES],
        ),
        (
            |n| regime(n, SimplesNacional, Some("2"), true),
            &[REGIME_DO_SIMPLES, GRUPOS_DO_SIMPLES],
        ),
        // Antes de 2027 a tabela ainda não vale.
        (
            |n| {
                n.issued_at = comum::nota("2026-12-31").issued_at;
                n.items[0].c_ativ_sn = None;
                ibs_cbs(n).g_trib_sn = None;
            },
            &[],
        ),
        (
            |n| n.items[0].ncm = "85171300".into(),
            &[IDENTIFICACAO_DO_PRODUTO],
        ),
        (
            |n| {
                n.items[0].ncm = "85171300".into();
                n.items[0].ident_prod = Some(IdentProdData::new("04", vec!["1".into()]));
            },
            &[],
        ),
        (
            |n| n.items[0].ident_prod = Some(IdentProdData::new("01", vec![])),
            &[IDENTIFICACAO_DO_PRODUTO],
        ),
        (
            |n| n.items[0].ident_prod = Some(IdentProdData::new("99", vec![])),
            &[],
        ),
        (
            |n| n.items[0].ncm = "87116000".into(),
            &[IDENTIFICACAO_DO_PRODUTO],
        ),
    ];
    for (n, (alterar, esperadas)) in casos.iter().enumerate() {
        let mut nota = simples();
        alterar(&mut nota);
        let esperadas: Vec<_> = esperadas.iter().map(|r| (*r, None)).collect();
        assert_eq!(regras(&nota), esperadas, "caso {n}");
    }
    let mut nota = simples();
    nota.items[0].c_ativ_sn = None;
    let texto = conferir_campos_nfe(&nota).unwrap()[0].to_string();
    assert!(texto.starts_with("item 1: "), "{texto}");
    assert!(
        texto.ends_with("(fiscalbr:cAtivSN, sem código oficial)"),
        "{texto}"
    );
}

/// Nota de MEI sem os grupos do IBS e da CBS.
fn mei() -> Nota {
    let mut nota = normal();
    nota.issuer.tax_regime = TaxRegime::Mei;
    nota.items[0].icms_cst = "102".into();
    nota.items[0].ibs_cbs = None;
    nota
}

fn mei_nfce() -> Nota {
    let mut nota = mei();
    nota.model = InvoiceModel::Nfce;
    nota
}

fn mei_devolucao() -> Nota {
    let mut nota = mei();
    nota.purpose_code = Some(4);
    nota.items[0].dfe_referenciado = Some(dfe("55", 1));
    icms(&mut nota, "900", "5202");
    nota
}

fn icms(nota: &mut Nota, csosn: &str, cfop: &str) {
    nota.items[0].icms_cst = csosn.into();
    nota.items[0].cfop = cfop.into();
}

/// CSOSN e CFOP do MEI, aceitos e recusados, dentro e fora do país.
#[test]
fn csosn_e_cfop_do_mei() {
    conferir(&[
        (mei, |n| icms(n, "", "6102"), &[]),
        (mei, |n| icms(n, "300", "5101"), &[]),
        (mei, |n| icms(n, "400", "5101"), &[]),
        (mei, |n| icms(n, "900", "5904"), &[]),
        (mei, |n| icms(n, "900", "6933"), &[]),
        (mei, |n| icms(n, "101", "5102"), &[("N12a-80", 782)]),
        (mei, |n| icms(n, "103", "5102"), &[("N12a-80", 782)]),
        (mei, |n| icms(n, "500", "5405"), &[("N12a-80", 782)]),
        (mei, |n| icms(n, "102", "5101"), &[("N12a-90", 337)]),
        (mei, |n| icms(n, "", "5202"), &[("N12a-90", 337)]),
        (mei, |n| icms(n, "900", "5102"), &[("N12a-90", 337)]),
        (mei_nfce, |n| icms(n, "300", "5102"), &[]),
        (mei_nfce, |n| icms(n, "400", "5102"), &[("N12a-81", 782)]),
        (mei_nfce, |n| icms(n, "900", "5102"), &[("N12a-81", 782)]),
        (mei_nfce, |n| icms(n, "102", "5101"), &[("N12a-91", 337)]),
        (mei_devolucao, |n| icms(n, "900", "1553"), &[]),
        (
            mei_devolucao,
            |n| icms(n, "900", "5904"),
            &[("I08-141", 1179)],
        ),
        (
            mei_devolucao,
            |n| icms(n, "102", "5202"),
            &[("N12a-90", 337)],
        ),
        // As regras não valem para o exterior.
        (
            mei,
            |n| {
                n.destination_indicator = Some("3".into());
                icms(n, "103", "7102");
            },
            &[],
        ),
        (
            mei_devolucao,
            |n| {
                n.destination_indicator = Some("3".into());
                icms(n, "900", "7202");
            },
            &[],
        ),
        // Sem o grupo do ICMS, não há CSOSN para conferir.
        (
            mei,
            |n| {
                n.items[0].issqn = Some(IssqnData::new(0, 0, 0, "1302603", "01.01"));
                icms(n, "", "5933");
            },
            &[],
        ),
        // Os outros regimes não têm essas restrições.
        (
            mei,
            |n| {
                n.issuer.tax_regime = TaxRegime::SimplesNacional;
                n.items[0].c_ativ_sn = Some("01".into());
                icms(n, "101", "5101");
            },
            &[],
        ),
    ]);
}

/// O MEI não informa `IBSCBS`, `tpRegimeIBSCBS` nem `cAtivSN`.
#[test]
fn campos_da_reforma_que_o_mei_nao_informa() {
    type Orientacao = (fn() -> Nota, fn(&mut Nota), &'static [&'static str]);
    let grupo = |n: &mut Nota| {
        n.items[0].ibs_cbs = Some(IbsCbsData::new("000", "000001").g_trib_sn(grupo_sn(true)));
    };
    let casos: [Orientacao; 7] = [
        (mei, |_| {}, &[]),
        (mei, grupo, &[GRUPOS_DO_SIMPLES]),
        (mei_nfce, grupo, &[GRUPOS_DO_SIMPLES]),
        // A devolução espelha a nota de origem, que pode ter o grupo.
        (mei_devolucao, grupo, &[]),
        (
            mei,
            |n| n.items[0].c_ativ_sn = Some("01".into()),
            &[ATIVIDADE_DO_SIMPLES],
        ),
        (
            mei,
            |n| n.issuer.tp_regime_ibs_cbs = Some("1".into()),
            &[REGIME_DO_SIMPLES],
        ),
        (
            mei,
            |n| n.issuer.tp_regime_ibs_cbs = Some("2".into()),
            &[REGIME_DO_SIMPLES],
        ),
    ];
    for (n, (partida, alterar, esperadas)) in casos.iter().enumerate() {
        let mut nota = partida();
        alterar(&mut nota);
        let esperadas: Vec<_> = esperadas.iter().map(|r| (*r, None)).collect();
        assert_eq!(regras(&nota), esperadas, "caso {n}");
    }

    // As outras conferências aceitam a nota sem os grupos, e o XML sai.
    for nota in [mei(), mei_nfce(), mei_devolucao()] {
        assert_eq!(conferir_nfe(&nota).unwrap(), []);
        assert_eq!(conferir_valor_total_nfe(&nota).unwrap(), []);
    }
}

/// O optante sem regime regular não leva `gIBSCBS`, e o PL_009 não tem estes campos.
#[test]
fn optante_do_simples_e_leiaute_antigo() {
    let mut nota = simples();
    let zero = || "0.00".to_string();
    ibs_cbs(&mut nota).g_ibs_cbs = Some(GIbsCbsData::new(
        "1000.00",
        GIbsUfData::new(zero(), zero()),
        GIbsMunData::new(zero(), zero()),
        GCbsData::new(zero(), zero()),
    ));
    assert_eq!(regras(&nota), [(GRUPOS_DO_SIMPLES, None)]);
    nota.schema_version = SchemaVersion::PL009;
    let erro = conferir_campos_nfe(&nota).unwrap_err();
    assert!(matches!(erro, Erro::LeiauteSemIbsCbs), "{erro}");
}
