//! Municípios de descarga e os documentos vinculados a cada um.

use fiscal_mdfe::types::{
    InfCte, InfEntregaParcial, InfMdfeTransp, InfNfe, MunDescarga, Peri, PrestacaoParcial,
    UnidCarga, UnidTransp,
};

use super::lista;
use crate::IniError;
use crate::parser::{Documento, Secao};

pub(super) fn ler(doc: &Documento) -> Result<Vec<MunDescarga>, IniError> {
    let mut municipios = Vec::new();
    // Os subgrupos levam os índices do documento, sem dizer o tipo dele. Como CT-e, NF-e e
    // MDF-e podem repetir o índice no mesmo município, o par usado só pode valer para um.
    for (m, s) in doc.indexadas("DESC", &[])? {
        let ctes = doc.indexadas("infCTe", &[m])?;
        let nfes = doc.indexadas("infNFe", &[m])?;
        let mdfes = doc.indexadas("infMDFeTransp", &[m])?;
        if ctes.is_empty() && nfes.is_empty() && mdfes.is_empty() {
            return Err(s.erro("município de descarga sem documentos"));
        }
        conferir_indices(doc, m, [&ctes, &nfes, &mdfes])?;
        let mut municipio = MunDescarga {
            c_mun: s.exige_texto("cMunDescarga")?,
            x_mun: s.exige_texto("xMunDescarga")?,
            inf_nfe: Vec::new(),
            inf_cte: Vec::new(),
            inf_mdfe: Vec::new(),
        };
        for (d, s) in ctes {
            municipio.inf_cte.push(ler_cte(doc, s, [m, d])?);
        }
        for (d, s) in nfes {
            municipio.inf_nfe.push(InfNfe {
                ch_nfe: s.exigir("chNFe", s.chave_acesso("chNFe")?)?,
                seg_cod_barra: s.texto("SegCodBarra"),
                ind_reentrega: s.codigo("indReentrega", &["1"])?,
                inf_unid_transp: ler_unidades_de_transporte(doc, [m, d])?,
                peri: ler_perigosos(doc, [m, d])?,
            });
        }
        for (d, s) in mdfes {
            municipio.inf_mdfe.push(InfMdfeTransp {
                ch_mdfe: s.exigir("chMDFe", s.chave_acesso("chMDFe")?)?,
                ind_reentrega: s.codigo("indReentrega", &["1"])?,
                inf_unid_transp: ler_unidades_de_transporte(doc, [m, d])?,
                peri: ler_perigosos(doc, [m, d])?,
            });
        }
        municipios.push(municipio);
    }
    if municipios.is_empty() {
        let motivo = "o MDF-e precisa de ao menos um município de descarga";
        return Err(IniError::da_secao("DESC001", 0, motivo));
    }
    Ok(municipios)
}

/// Recusa subgrupo que serviria a dois documentos de tipos diferentes.
fn conferir_indices(
    doc: &Documento,
    m: u32,
    tipos: [&Vec<(u32, &Secao)>; 3],
) -> Result<(), IniError> {
    let mut vistos: Vec<(u32, &Secao)> = Vec::new();
    for (d, s) in tipos.into_iter().flatten() {
        if let Some((_, outro)) = vistos.iter().find(|(v, _)| v == d) {
            for subgrupo in ["peri", "infUnidTransp"] {
                if let Some((_, repetido)) = doc.indexadas(subgrupo, &[m, *d])?.first() {
                    let motivo = format!("serve a [{}] e a [{}]", outro.nome(), s.nome());
                    return Err(repetido.erro(motivo));
                }
            }
        }
        vistos.push((*d, s));
    }
    Ok(())
}

fn ler_cte(doc: &Documento, s: &Secao, indices: [u32; 2]) -> Result<InfCte, IniError> {
    let entrega = doc
        .do_indice("infEntregaParcial", &indices)?
        .map(|e| {
            Ok::<_, IniError>(InfEntregaParcial {
                qtd_total: e.exige_decimal("qtdTotal", 4, 4)?,
                qtd_parcial: e.exige_decimal("qtdParcial", 4, 4)?,
            })
        })
        .transpose()?;
    let ch_nfe = doc
        .indexadas("infNFePrestParcial", &indices)?
        .into_iter()
        .map(|(_, n)| n.exigir("chNFe", n.chave_acesso("chNFe")?))
        .collect::<Result<Vec<_>, _>>()?;
    let prestacao_parcial = match (s.codigo("indPrestacaoParcial", &["1"])?, ch_nfe.is_empty()) {
        (Some(ind_prestacao_parcial), _) => Some(PrestacaoParcial {
            ind_prestacao_parcial,
            ch_nfe,
        }),
        (None, true) => None,
        (None, false) => {
            let motivo = "obrigatória com notas em [infNFePrestParcial001001001]";
            return Err(s.erro_em("indPrestacaoParcial", motivo));
        }
    };
    Ok(InfCte {
        ch_cte: s.exigir("chCTe", s.chave_acesso("chCTe")?)?,
        seg_cod_barra: s.texto("SegCodBarra"),
        ind_reentrega: s.codigo("indReentrega", &["1"])?,
        inf_unid_transp: ler_unidades_de_transporte(doc, indices)?,
        peri: ler_perigosos(doc, indices)?,
        inf_entrega_parcial: entrega,
        prestacao_parcial,
    })
}

fn ler_perigosos(doc: &Documento, indices: [u32; 2]) -> Result<Vec<Peri>, IniError> {
    doc.indexadas("peri", &indices)?
        .into_iter()
        .map(|(_, s)| {
            Ok(Peri {
                n_onu: s.exige_texto("nONU")?,
                x_nome_ae: s.texto("xNomeAE"),
                x_cla_risco: s.texto("xClaRisco"),
                gr_emb: s.texto("grEmb"),
                q_tot_prod: s.exige_texto("qTotProd")?,
                q_vol_tipo: s.texto("qVolTipo"),
            })
        })
        .collect()
}

fn ler_unidades_de_transporte(
    doc: &Documento,
    [m, d]: [u32; 2],
) -> Result<Vec<UnidTransp>, IniError> {
    let mut unidades = Vec::new();
    for (u, s) in doc.indexadas("infUnidTransp", &[m, d])? {
        let mut cargas = Vec::new();
        for (c, s) in doc.indexadas("infUnidCarga", &[m, d, u])? {
            cargas.push(UnidCarga {
                tp_unid_carga: s.exige_texto("tpUnidCarga")?,
                id_unid_carga: s.exige_texto("idUnidCarga")?,
                lac_unid_carga: lista(doc, "lacUnidCarga", &[m, d, u, c], "nLacre")?,
                qtd_rat: s.decimal("qtdRat", 2, 2)?,
            });
        }
        unidades.push(UnidTransp {
            tp_unid_transp: s.exige_texto("tpUnidTransp")?,
            id_unid_transp: s.exige_texto("idUnidTransp")?,
            lac_unid_transp: lista(doc, "lacUnidTransp", &[m, d, u], "nLacre")?,
            inf_unid_carga: cargas,
            qtd_rat: s.decimal("qtdRat", 2, 2)?,
        });
    }
    Ok(unidades)
}
