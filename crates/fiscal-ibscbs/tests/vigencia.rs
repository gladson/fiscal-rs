use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;
use fiscal_ibscbs::vigencia::{TABELA, aliquota_aceita, redutor_cbs};
use fiscal_ibscbs::{Aliquotas, Erro, Tributo, vigencia_em};

fn dia(s: &str) -> FiscalDate {
    s.parse().unwrap()
}

/// `[IBS da UF, IBS do município, CBS]`.
fn vigentes(s: &str) -> [i64; 3] {
    let a = Aliquotas::vigentes(dia(s)).unwrap();
    [a.ibs_uf.0, a.ibs_mun.0, a.cbs.0]
}

/// 2026: LC 214/2025, arts. 343 e 346. 2027: IT 2025.002 v1.80 e
/// IT 2026.002 v2.00.
#[test]
fn aliquotas_mudam_na_virada_para_2027() {
    for d in ["2026-01-01", "2026-12-31"] {
        assert_eq!(vigentes(d), [1_000, 0, 9_000], "{d}");
    }
    for d in ["2027-01-01", "2027-02-28", "2027-03-01", "2027-12-31"] {
        assert_eq!(vigentes(d), [500, 500, 104_000], "{d}");
    }
}

/// Comunicado Conjunto RFB/CGIBS de 24/12/2026.
#[test]
fn cobranca_comeca_em_marco_de_2027() {
    assert!(!vigencia_em(dia("2027-02-28")).unwrap().cobranca);
    assert!(vigencia_em(dia("2027-03-01")).unwrap().cobranca);
}

/// O `fiscalbr-core` tem a sua própria constante, porque não depende deste crate.
#[test]
fn inicio_da_cobranca_e_o_mesmo_do_core() {
    let primeira = TABELA.iter().find(|v| v.cobranca).unwrap();
    assert_eq!(
        primeira.inicio,
        fiscal_core::xml_builder::total::RTC_COLLECTION_START
    );
}

#[test]
fn aliquota_nao_publicada_e_recusada() {
    let data = dia("2028-01-01");
    let esperado = Erro::AliquotaNaoPublicada {
        tributo: Tributo::Cbs,
        data,
    };
    assert_eq!(Aliquotas::vigentes(data), Err(esperado.clone()));
    assert_eq!(
        aliquota_aceita(data, Tributo::Cbs, Rate4(104_000)),
        Err(esperado)
    );
    // O IBS de 2028 já está na lei.
    assert_eq!(aliquota_aceita(data, Tributo::IbsUf, Rate4(500)), Ok(true));
}

#[test]
fn data_fora_da_tabela_e_recusada() {
    for d in ["2025-12-31", "2029-01-01"] {
        assert_eq!(
            Aliquotas::vigentes(dia(d)),
            Err(Erro::DataSemVigencia(dia(d)))
        );
    }
}

/// NT 2025.002 v1.62: exceção 4 de UB18-10 e de UB37-10 e exceção 7 de UB56-20.
#[test]
fn conferencia_aceita_as_aliquotas_de_2026_ate_fevereiro_de_2027() {
    let aceita = |d, t, a| aliquota_aceita(dia(d), t, Rate4(a)).unwrap();
    for (tributo, de_2026, de_2027) in [
        (Tributo::IbsUf, 1_000, 500),
        (Tributo::IbsMun, 0, 500),
        (Tributo::Cbs, 9_000, 104_000),
    ] {
        assert!(aceita("2026-12-31", tributo, de_2026));
        assert!(!aceita("2026-12-31", tributo, de_2027));
        for d in ["2027-01-01", "2027-02-28"] {
            assert!(aceita(d, tributo, de_2026) && aceita(d, tributo, de_2027));
            assert!(!aceita(d, tributo, 112_000));
        }
        assert!(!aceita("2027-03-01", tributo, de_2026));
        assert!(aceita("2027-03-01", tributo, de_2027));
    }
}

/// IT 2026.005 v1.00.
#[test]
fn redutor_da_cbs_existe_so_em_2027() {
    assert_eq!(redutor_cbs(dia("2027-01-01")), Ok(Rate4(397_000)));
    assert_eq!(redutor_cbs(dia("2027-12-31")), Ok(Rate4(397_000)));
    for d in ["2026-12-31", "2028-01-01"] {
        assert_eq!(redutor_cbs(dia(d)), Err(Erro::RedutorNaoPublicado(dia(d))));
    }
}

#[test]
fn tabela_nao_tem_intervalo_nem_sobreposicao() {
    let data = |(a, m, d)| FiscalDate::new(a, m, d).unwrap();
    for v in TABELA {
        assert!(data(v.inicio) <= data(v.fim));
    }
    for par in TABELA.windows(2) {
        let (a, m, d) = par[0].fim;
        let seguinte = [(a, m, d + 1), (a, m + 1, 1), (a + 1, 1, 1)]
            .into_iter()
            .find(|&(a, m, d)| FiscalDate::new(a, m, d).is_ok());
        assert_eq!(seguinte, Some(par[1].inicio));
    }
}
