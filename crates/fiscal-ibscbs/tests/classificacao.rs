use std::process::Command;

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;
use fiscal_ibscbs::classificacao::{
    CCLASSTRIB, CCREDPRES, CClassTrib, CST, Documento, Grupo, Regra, TipoAliquota,
};
use fiscal_ibscbs::{Erro, Tributo, classificar, credito_presumido};

fn dia(s: &str) -> FiscalDate {
    s.parse().unwrap()
}

fn classe(codigo: &str) -> &'static CClassTrib {
    classificar(&codigo[..3], codigo, dia("2027-03-01")).unwrap()
}

/// Impede edição à mão: refaz a tabela a partir das planilhas, com o hash
/// conferido, e compara.
#[test]
fn tabela_gerada_confere_com_as_planilhas() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/dados/gerar.py");
    let saida = Command::new("python3")
        .args([script, "--conferir"])
        .output()
        .expect("este teste precisa do python3");
    let erro = String::from_utf8_lossy(&saida.stderr);
    assert!(saida.status.success(), "{erro}");
}

#[test]
fn tabelas_tem_todos_os_codigos_publicados() {
    assert_eq!(CST.len(), 18);
    assert_eq!(CCLASSTRIB.len(), 182);
    assert_eq!(CCREDPRES.len(), 13);
}

/// Confere a planilha com outra fonte: a lista de mudanças escrita no texto do
/// IT 2025.002 v1.80, itens 07.09 e 07.11.
#[test]
fn tabela_traz_as_mudancas_descritas_no_informe_tecnico() {
    for codigo in [
        "200057", "200058", "200059", "410038", "410039", "510002", "550030", "550031", "820010",
    ] {
        classe(codigo);
    }
    for (codigo, documento, aceita) in [
        ("550024", Documento::Nfe, true),
        ("550025", Documento::Nfe, true),
        ("410029", Documento::NfCom, true),
        ("200015", Documento::Nfce, false),
        ("200032", Documento::Dir, false),
        ("515001", Documento::Duimp, false),
        ("410022", Documento::Nfe, true),
        ("410028", Documento::Nfse, false),
        ("200001", Documento::CteOs, false),
    ] {
        assert_eq!(classe(codigo).aceita(documento), aceita, "{codigo}");
    }
    let regra = classe("410014").regra(Grupo::CreditoPresumidoOperacao);
    assert_eq!(regra, Regra::Veda);
}

#[test]
fn reducoes_vem_da_tabela_e_podem_diferir_entre_ibs_e_cbs() {
    // LC 214/2025, art. 308: Prouni.
    let c = classe("200025");
    assert_eq!(c.reducao_ibs, Rate4(600_000));
    assert_eq!(c.reducao_cbs, Rate4(1_000_000));
    assert_eq!(c.tipo_aliquota, TipoAliquota::Padrao);
    // Só existe redução onde o CST exige o grupo.
    for c in CCLASSTRIB {
        if c.regra(Grupo::Reducao) == Regra::Veda {
            assert_eq!(
                (c.reducao_ibs, c.reducao_cbs),
                (Rate4(0), Rate4(0)),
                "{c:?}"
            );
        }
    }
}

#[test]
fn codigo_inexistente_ou_de_outro_cst_e_recusado() {
    let data = dia("2027-03-01");
    let erro = |cst, classe| classificar(cst, classe, data).unwrap_err();
    assert_eq!(erro("999", "000001"), Erro::CstInexistente("999".into()));
    assert_eq!(erro("", "000001"), Erro::CstInexistente("".into()));
    // O código fictício usado hoje nos testes da NF-e.
    assert_eq!(
        erro("000", "123456"),
        Erro::ClassificacaoInexistente("123456".into())
    );
    assert_eq!(
        erro("000", "200001"),
        Erro::ClassificacaoIncompativel {
            cst: "000".into(),
            c_class_trib: "200001",
        }
    );
    assert_eq!(
        credito_presumido("99"),
        Err(Erro::CreditoPresumidoInexistente("99".into()))
    );
    assert_eq!(
        erro("000", "200001").to_string(),
        "o cClassTrib 200001 não pertence ao CST 000"
    );
}

#[test]
fn codigo_fora_de_vigencia_e_recusado() {
    // A tabela encerra os três códigos do CST 220 no próprio dia de início.
    assert!(classificar("220", "220001", dia("2026-01-01")).is_ok());
    for (codigo, d) in [("220001", "2026-01-02"), ("000001", "2025-12-31")] {
        assert_eq!(
            classificar(&codigo[..3], codigo, dia(d)),
            Err(Erro::ForaDeVigencia {
                codigo: CCLASSTRIB
                    .iter()
                    .find(|c| c.codigo == codigo)
                    .unwrap()
                    .codigo,
                data: dia(d),
            })
        );
    }
}

#[test]
fn grupo_exigido_ausente_e_grupo_vedado_presente_sao_apontados() {
    let integral = classe("000001");
    assert_eq!(integral.conferir_grupos(&[Grupo::IbsCbs]), []);
    assert_eq!(
        integral.conferir_grupos(&[Grupo::Reducao]),
        [(Grupo::IbsCbs, Regra::Exige), (Grupo::Reducao, Regra::Veda)]
    );
    // Isenção, imunidade e documento específico não levam gIBSCBS.
    for codigo in ["400001", "410001", "820001"] {
        assert_eq!(classe(codigo).conferir_grupos(&[]), []);
        assert_eq!(
            classe(codigo).conferir_grupos(&[Grupo::IbsCbs]),
            [(Grupo::IbsCbs, Regra::Veda)]
        );
    }
    // Diferimento com redução leva os três grupos.
    assert_eq!(
        classe("515001").conferir_grupos(&[Grupo::IbsCbs]),
        [
            (Grupo::Reducao, Regra::Exige),
            (Grupo::Diferimento, Regra::Exige)
        ]
    );
}

/// Observação 2 da regra UB120-20 da NT 2025.002 v1.62.
#[test]
fn credito_presumido_da_operacao_e_permitido_sem_ser_exigido() {
    let c = classe("000003");
    assert_eq!(c.regra(Grupo::CreditoPresumidoOperacao), Regra::Permite);
    assert_eq!(c.conferir_grupos(&[Grupo::IbsCbs]), []);
    let com_credito = [Grupo::IbsCbs, Grupo::CreditoPresumidoOperacao];
    assert_eq!(c.conferir_grupos(&com_credito), []);
}

/// Um grupo interno só aparece quando o CST exige o grupo que o contém.
#[test]
fn grupos_internos_combinam_com_o_cst() {
    for c in CCLASSTRIB {
        for grupo in c.grupos {
            let externo = match grupo {
                Grupo::TributacaoRegular => Grupo::IbsCbs,
                Grupo::MonofasiaPadrao
                | Grupo::MonofasiaRetencao
                | Grupo::MonofasiaRetidaAnteriormente
                | Grupo::DiferencaBiocombustivel => Grupo::IbsCbsMono,
                _ => continue,
            };
            assert_eq!(c.regra(externo), Regra::Exige, "{c:?}");
        }
    }
}

#[test]
fn vigencia_do_credito_presumido_depende_do_tributo() {
    // LC 214/2025, art. 170: CBS desde 2027 e IBS só a partir de 2029.
    let reciclagem = credito_presumido("03").unwrap();
    assert!(!reciclagem.vigente(Tributo::Cbs, dia("2026-12-31")));
    assert!(reciclagem.vigente(Tributo::Cbs, dia("2027-01-01")));
    assert!(!reciclagem.vigente(Tributo::IbsUf, dia("2028-12-31")));
    assert!(reciclagem.vigente(Tributo::IbsMun, dia("2029-01-01")));
    // A planilha guarda 7.0000000000000007E-2.
    assert_eq!(reciclagem.percentual_cbs, Some("7%"));
    // Art. 311: só CBS.
    let automotivo = credito_presumido("05").unwrap();
    assert!(!automotivo.vigente(Tributo::IbsUf, dia("2030-01-01")));
    assert!(automotivo.grupo_cbs && !automotivo.grupo_ibs);
}
