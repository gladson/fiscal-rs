mod comum;

use comum::*;
use fiscal_core::FiscalDateTime;
use fiscal_core::newtypes::Cents;
use fiscal_nfse_via::evento::*;
use fiscal_nfse_via::nota::*;
use fiscal_nfse_via::regras::*;
use fiscal_nfse_via::{ChaveAcesso, EventoVia};

fn data(s: &str) -> FiscalDateTime {
    s.parse().unwrap()
}

fn agora() -> FiscalDateTime {
    data("2026-12-27T12:00:00-03:00")
}

fn codigos(violacoes: &[Violacao]) -> Vec<Option<u16>> {
    violacoes.iter().map(|v| v.codigo).collect()
}

fn ibscbs(n: &mut NfseVia) -> &mut IbsCbs {
    n.valores.ibscbs.as_mut().unwrap()
}

/// Nota que substitui `original`, com número novo e placa corrigida.
fn substituta(original: &NfseVia) -> NfseVia {
    let mut n = original.clone();
    n.c_stat = Situacao::Substituicao;
    n.serv.n_nfse_via = 2;
    n.serv.expl_via.placa = "XYZ9W87".into();
    n.subst = Some(Substituicao {
        ch_substda: chave(original),
        c_motivo: MotivoSubstituicao::ErroVeiculo,
        x_motivo: None,
    });
    n
}

fn cancelamento_por_substituicao(antiga: ChaveAcesso, nova: ChaveAcesso) -> EventoVia {
    EventoVia {
        tp_amb: Ambiente::Homologacao,
        ver_aplic: "teste-1.0".into(),
        dh_evento: agora(),
        ch_nfse_via: antiga,
        detalhe: DetalheEvento::CancelamentoPorSubstituicao {
            x_motivo: None,
            ch_substituta: nova,
        },
    }
}

#[test]
fn documentos_coerentes_nao_tem_violacao() {
    let original = nota();
    assert_eq!(conferir_nota(&original, agora()), []);
    assert_eq!(conferir_nota(&substituta(&original), agora()), []);

    let mut gratuita = nota();
    gratuita.serv.expl_via.categ_veic = CategoriaVeiculo::Gratuidade;
    gratuita.valores.v_serv = Cents(0);
    gratuita.valores.issqn.v_bc = Cents(0);
    gratuita.valores.issqn.v_issqn = Cents(0);
    gratuita.valores.ibscbs = None;
    assert_eq!(conferir_nota(&gratuita, agora()), []);

    let mut motivo_99 = substituta(&original);
    let subst = motivo_99.subst.as_mut().unwrap();
    subst.c_motivo = MotivoSubstituicao::Outros;
    subst.x_motivo = Some("Correção pedida pelo usuário".into());
    assert_eq!(conferir_nota(&motivo_99, agora()), []);
}

/// Cada alteração quebra uma só regra.
#[test]
fn cada_regra_da_nota_aponta_o_codigo_oficial() {
    type Alteracao = fn(&mut NfseVia);
    let casos: &[(Option<u16>, Alteracao)] = &[
        (Some(1105), |n| {
            n.dh_compet = data("2026-12-27T10:05:01-03:00")
        }),
        (Some(1132), |n| n.dh_emi = data("2026-12-27T12:00:01-03:00")),
        (Some(1147), |n| {
            n.subst = substituta(n).subst;
        }),
        (Some(1148), |n| n.c_stat = Situacao::Substituicao),
        (Some(1106), |n| {
            *n = substituta(n);
            let mut outra = nota();
            outra.serv.c_loc_oper = "0000200".into();
            n.subst.as_mut().unwrap().ch_substda = chave(&outra);
        }),
        (Some(1106), |n| {
            *n = substituta(n);
            let mut outra = nota();
            outra.fornec.cnpj = "12ABC34501DE35".parse().unwrap();
            n.subst.as_mut().unwrap().ch_substda = chave(&outra);
        }),
        (Some(1172), |n| {
            *n = substituta(n);
            n.subst.as_mut().unwrap().c_motivo = MotivoSubstituicao::Outros;
        }),
        (Some(1163), |n| {
            n.valores.v_serv = Cents(0);
            n.valores.issqn.v_bc = Cents(0);
            n.valores.issqn.v_issqn = Cents(0);
            n.valores.ibscbs = None;
        }),
        (Some(1122), |n| {
            // Um centavo a mais na base não altera o ISSQN arredondado.
            n.valores.issqn.v_bc = Cents(3001);
        }),
        (Some(1112), |n| {
            n.valores.issqn.v_issqn = Cents(52);
            n.valores.ibscbs = None;
        }),
        (Some(1123), |n| ibscbs(n).v_bc = Cents(2948)),
        (Some(1125), |n| {
            ibscbs(n).v_liq = Cents(2946);
            ibscbs(n).v_tot_nf = Cents(2976);
        }),
        (Some(1126), |n| ibscbs(n).v_tot_nf = Cents(2976)),
        (Some(1128), |n| {
            ibscbs(n).v_ibs_uf = Cents(4);
            ibscbs(n).v_ibs_tot = Cents(4);
            ibscbs(n).v_tot_nf = Cents(2978);
        }),
        (Some(1129), |n| {
            ibscbs(n).v_ibs_mun = Cents(1);
            ibscbs(n).v_ibs_tot = Cents(4);
            ibscbs(n).v_tot_nf = Cents(2978);
        }),
        (Some(1130), |n| {
            ibscbs(n).v_cbs = Cents(26);
            ibscbs(n).v_tot_nf = Cents(2976);
        }),
        (None, |n| {
            ibscbs(n).v_ibs_tot = Cents(4);
            ibscbs(n).v_tot_nf = Cents(2978);
        }),
    ];
    for (codigo, alterar) in casos {
        let mut n = nota();
        alterar(&mut n);
        assert_eq!(codigos(&conferir_nota(&n, agora())), [*codigo]);
    }
}

#[test]
fn todas_as_violacoes_sao_listadas() {
    let mut n = nota();
    n.dh_emi = data("2027-01-05T00:00:00-03:00");
    n.valores.issqn.v_issqn = Cents(1);
    let violacoes = conferir_nota(&n, agora());
    assert_eq!(
        codigos(&violacoes),
        [Some(1132), Some(1112), Some(1123), Some(1125)]
    );
    assert_eq!(violacoes[0].to_string(), "1132: dhEmi: a emissão é futura");
}

#[test]
fn manifestacao_anterior_a_2026_e_apontada() {
    let evento = |quando: &str, detalhe: DetalheEvento| EventoVia {
        tp_amb: Ambiente::Homologacao,
        ver_aplic: "teste-1.0".into(),
        dh_evento: data(quando),
        ch_nfse_via: chave(&nota()),
        detalhe,
    };
    let aceite = || DetalheEvento::ManifestacaoAceite {
        adquirente: Adquirente {
            documento: DocumentoAdquirente::Cpf("12345678909".parse().unwrap()),
            x_razao_social: "FULANO DE TESTE".into(),
        },
    };
    let antes = "2025-12-31T23:59:59-03:00";
    let violacoes = conferir_evento(&evento(antes, aceite()));
    assert_eq!(codigos(&violacoes), [Some(1193)]);
    assert_eq!(
        conferir_evento(&evento("2026-01-01T00:00:00-03:00", aceite())),
        []
    );
    let cancelamento = DetalheEvento::Cancelamento {
        x_motivo: "Serviço não prestado".into(),
    };
    assert_eq!(conferir_evento(&evento(antes, cancelamento)), []);
}

#[test]
fn substituicao_coerente_nao_tem_violacao() {
    let original = nota();
    let nova = substituta(&original);
    let (antiga, atual) = (chave(&original), chave(&nova));
    let evento = cancelamento_por_substituicao(antiga.clone(), atual.clone());
    assert_eq!(
        conferir_substituicao((&original, &antiga), (&nova, &atual), &evento),
        []
    );
}

#[test]
fn substituicao_com_vinculo_errado_e_apontada() {
    let original = nota();
    let nova = substituta(&original);
    let (antiga, atual) = (chave(&original), chave(&nova));
    let mut outra = original.clone();
    outra.serv.n_nfse_via = 3;
    let outra = chave(&outra);
    let conferir = |nova: &NfseVia, evento: &EventoVia| {
        codigos(&conferir_substituicao(
            (&original, &antiga),
            (nova, &atual),
            evento,
        ))
    };

    let evento = cancelamento_por_substituicao(outra.clone(), atual.clone());
    assert_eq!(conferir(&nova, &evento), [Some(1170)]);

    let evento = cancelamento_por_substituicao(antiga.clone(), atual.clone());
    let mut aponta_outra = nova.clone();
    aponta_outra.subst.as_mut().unwrap().ch_substda = outra.clone();
    assert_eq!(conferir(&aponta_outra, &evento), [Some(1170)]);

    let evento = cancelamento_por_substituicao(antiga.clone(), outra);
    assert_eq!(conferir(&nova, &evento), [Some(1142)]);
}

#[test]
fn nota_substituta_precisa_repetir_os_campos_da_original() {
    type Alteracao = fn(&mut NfseVia);
    let casos: &[(&str, Alteracao)] = &[
        ("serie", |n| n.serv.serie = "002".into()),
        ("tpAmb", |n| n.tp_amb = Ambiente::Producao),
        ("cPracaEmi", |n| n.serv.c_praca_emi = "0000002".into()),
        ("cLocOper", |n| n.serv.c_loc_oper = "0000200".into()),
        ("CNPJ", |n| {
            n.fornec.cnpj = "12ABC34501DE35".parse().unwrap()
        }),
        ("dhCompet", |n| {
            n.dh_compet = data("2026-12-27T10:00:01-03:00")
        }),
        ("codAcessoPed", |n| {
            n.serv.expl_via.cod_acesso_ped = "ACESSO00000000002".into()
        }),
    ];
    let original = nota();
    let antiga = chave(&original);
    for (campo, alterar) in casos {
        let mut nova = substituta(&original);
        alterar(&mut nova);
        let atual = chave(&nova);
        let evento = cancelamento_por_substituicao(antiga.clone(), atual.clone());
        let violacoes = conferir_substituicao((&original, &antiga), (&nova, &atual), &evento);
        assert_eq!(codigos(&violacoes), [Some(1143)]);
        assert_eq!(violacoes[0].campo, *campo);
    }
}
