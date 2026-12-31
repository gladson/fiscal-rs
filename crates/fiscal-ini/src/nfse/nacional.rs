//! DPS nacional 1.02: [`DpsBuildData`] e o evento de cancelamento.

use fiscal_nfse::evento_102::{DetalheEvento, PedidoEvento, build_evento_xml};
use fiscal_nfse::nfse_102::{
    AjusteBc, AtividadeEvento, BeneficioMunicipal, BuildError, ComercioExterior, Descontos,
    Destinatario, DocAjusteBc, DocDfeNacional, DocFiscalOutro, DocOutro, Documento as Doc,
    DpsBuildData, Endereco, EnderecoExterior, EnderecoExteriorSimples, EnderecoImovelIbscbs,
    EnderecoNacional, EnderecoObraEvento, ExigibilidadeSuspensa, Ibscbs, IbscbsSituacao, IdeDps,
    ImovelIbscbs, InfoComplementar, LocacaoImovelIbscbs, Obra, Pessoa, PisCofins, Prestador,
    RegTrib, Servico, Substituicao, TotTrib, TribFed, TribMun, Tributacao,
    UnidadeImobiliariaIbscbs, Valores, build_dps_substituta_xml, build_dps_xml, id_dps,
};

use super::{compacto, cpf_cnpj, exige_texto, forma, texto};
use crate::IniError;
use crate::parser::{Documento, Secao, decimal, eh_cpf, fuso_da_uf, sem_mascara};

/// DPS lida do INI, com a substituição quando o arquivo traz `[NFSeSubstituicao]`.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct NfseNacionalIniResult {
    /// Dados do montador oficial.
    pub dps: DpsBuildData,
    /// Nota substituída, para [`build_dps_substituta_xml`].
    pub substituicao: Option<Substituicao>,
}

/// XML da DPS e o identificador dela.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct NfseNacionalXml {
    /// XML sem assinatura.
    pub xml: String,
    /// `Id` do `infDPS`.
    pub id: String,
}

/// Lê o INI de uma DPS do padrão nacional 1.02.
///
/// # Errors
///
/// Devolve [`IniError`] para erro de sintaxe, seção ou chave não reconhecida, valor inválido,
/// campo obrigatório ausente e recusa do montador oficial.
pub fn parse_nfse_nacional_ini(texto: &str) -> Result<NfseNacionalIniResult, IniError> {
    ler(texto).map(|(dados, _)| dados)
}

/// Lê o INI e devolve o XML da DPS sem assinatura, pelo montador oficial.
///
/// # Errors
///
/// Os mesmos de [`parse_nfse_nacional_ini`].
pub fn nfse_nacional_ini_to_xml(texto: &str) -> Result<NfseNacionalXml, IniError> {
    ler(texto).map(|(_, xml)| xml)
}

fn ler(texto: &str) -> Result<(NfseNacionalIniResult, NfseNacionalXml), IniError> {
    let doc = Documento::ler(texto)?;
    let dados = NfseNacionalIniResult {
        dps: ler_dps(&doc)?,
        substituicao: ler_substituicao(&doc)?,
    };
    doc.conferir_uso()?;
    let gerado = match &dados.substituicao {
        Some(s) => build_dps_substituta_xml(&dados.dps, s),
        None => build_dps_xml(&dados.dps),
    };
    let xml = NfseNacionalXml {
        xml: gerado.map_err(|e| da_recusa(&doc, &e))?,
        id: id_dps(&dados.dps).map_err(|e| da_recusa(&doc, &e))?,
    };
    Ok((dados, xml))
}

/// Acha no arquivo a chave que levou à recusa do montador, pelo nome do campo e pelo valor.
fn da_recusa(doc: &Documento, erro: &BuildError) -> IniError {
    let campo = erro.field.rsplit('.').next().unwrap_or(erro.field);
    let tag = sem_mascara(&campo.replace('_', ""));
    let formas: &[&str] = match campo {
        "v_serv" => &["ValorServicos"],
        "v_receb" => &["ValorRecebido"],
        "v_desc_incond" => &["DescontoIncondicionado"],
        "v_desc_cond" => &["DescontoCondicionado"],
        "n_dps" => &["Numero"],
        "d_compet" => &["Competencia"],
        "dh_emi" => &["DataEmissao"],
        "c_loc_prestacao" => &["CodigoMunicipio"],
        "c_pais_prestacao" => &["CodigoPais"],
        "c_trib_nac" => &["ItemListaServico"],
        "c_trib_mun" => &["CodigoTributacaoMunicipio"],
        "c_nbs" => &["CodigoNBS"],
        "doc" => &["CNPJCPF", "CNPJ", "CPF", "NIF", "cNaoNIF"],
        "ch_substda" => &["chSubstda"],
        _ => &[],
    };
    let mesmo_valor = |v: &str| {
        v == erro.value
            || sem_mascara(v) == sem_mascara(&erro.value)
            || decimal(v, 0, 4).is_ok_and(|d| Ok(d) == decimal(&erro.value, 0, 4))
    };
    let motivo = format!("o montador oficial recusou o valor: {}", erro.rule);
    for s in doc.secoes() {
        for c in s.chaves() {
            let nome = c.nome();
            let e_o_campo = nome.replace('_', "").eq_ignore_ascii_case(&tag)
                || formas.iter().any(|f| f.eq_ignore_ascii_case(nome));
            if e_o_campo && !c.valor().is_empty() && mesmo_valor(c.valor()) {
                return s.erro_na(c, motivo);
            }
        }
    }
    IniError::da_secao(
        "IdentificacaoRps",
        0,
        format!("o montador oficial recusou: {erro}"),
    )
}

fn valor(s: &Secao, nomes: &[&str]) -> Result<Option<String>, IniError> {
    s.decimal(forma(s, nomes)?, 2, 2)
}

fn exige_valor(s: &Secao, nomes: &[&str]) -> Result<String, IniError> {
    s.exige_decimal(forma(s, nomes)?, 2, 2)
}

fn ler_dps(doc: &Documento) -> Result<DpsBuildData, IniError> {
    let ide = doc.exige_secao("IdentificacaoRps")?;
    let reforma = doc.secao("IBSCBSDPS");
    let dest = ler_destinatario(doc)?;
    let ind_dest = match reforma.and_then(|s| s.texto("indDest")) {
        Some(ind) => ind,
        None => match (reforma, &dest) {
            (_, None) => "0".to_owned(),
            (Some(s), Some(_)) => {
                return Err(s.erro_em("indDest", "obrigatória com [Destinatario]"));
            }
            (None, Some(_)) => {
                let motivo = "seção obrigatória com [Destinatario], para informar indDest";
                return Err(IniError::da_secao("IBSCBSDPS", 0, motivo));
            }
        },
    };
    let c_loc_emi = ide.exige_texto("cLocEmi")?;
    let uf = c_loc_emi
        .get(..2)
        .and_then(|c| fiscal_core::state_codes::get_state_by_code(c).ok())
        .ok_or_else(|| ide.erro_em("cLocEmi", "código IBGE do município inválido"))?;
    Ok(DpsBuildData {
        ide: IdeDps {
            tp_amb: ide.exigir("tpAmb", ide.codigo("tpAmb", &["1", "2"])?)?,
            dh_emi: ide.exige_data_hora(forma(ide, &["DataEmissao", "dhEmi"])?, fuso_da_uf(uf))?,
            ver_aplic: ide.exige_texto("verAplic")?,
            serie: ide.exige_texto("Serie")?,
            n_dps: {
                let nome = forma(ide, &["Numero", "nDPS"])?;
                ide.exigir(nome, ide.inteiro(nome)?)?
            },
            d_compet: ide.exige_data(forma(ide, &["Competencia", "dCompet"])?)?,
            tp_emit: ide.exigir("tpEmit", ide.codigo("tpEmit", &["1", "2", "3"])?)?,
            fin_nfse: reforma
                .map(|s| s.codigo("finNFSe", &["0"]))
                .transpose()?
                .flatten()
                .unwrap_or_else(|| "0".to_owned()),
            c_loc_emi,
            c_motivo_emis_ti: ide.texto("cMotivoEmisTI"),
        },
        prest: ler_prestador(doc.exige_secao("Prestador")?)?,
        toma: ler_pessoa(doc, "Tomador")?,
        ind_dest,
        dest,
        interm: ler_pessoa(doc, "Intermediario")?,
        serv: ler_servico(doc)?,
        valores: ler_valores(doc)?,
        ibscbs: ler_ibscbs(doc)?,
    })
}

fn ler_substituicao(doc: &Documento) -> Result<Option<Substituicao>, IniError> {
    let Some(s) = doc.secao("NFSeSubstituicao").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    Ok(Some(Substituicao {
        ch_substda: s.exigir("chSubstda", s.compacto("chSubstda"))?,
        c_motivo: s.exige_texto("cMotivo")?,
        x_motivo: s.texto("xMotivo"),
    }))
}

fn ler_documento(s: &Secao) -> Result<Doc, IniError> {
    let cpf_cnpj = cpf_cnpj(s)?;
    match (cpf_cnpj, s.texto("NIF"), s.texto("cNaoNIF")) {
        (Some(d), None, None) if eh_cpf(&d) => Ok(Doc::Cpf(d)),
        (Some(d), None, None) => Ok(Doc::Cnpj(d)),
        (None, Some(nif), None) => Ok(Doc::Nif(nif)),
        (None, None, Some(motivo)) => Ok(Doc::NaoInformado(motivo)),
        (None, None, None) => {
            Err(s.erro_em("CNPJCPF", "falta o documento: CNPJCPF, NIF ou cNaoNIF"))
        }
        _ => Err(s.erro("informe um só documento entre CNPJCPF, NIF e cNaoNIF")),
    }
}

/// O endereço é opcional, mas não pode vir pela metade.
///
/// Endereço no Brasil (município e CEP) ou no exterior (país, código postal, cidade e estado).
fn ler_endereco(s: &Secao) -> Result<Option<Endereco>, IniError> {
    let logradouro = forma(s, &["Endereco", "xLgr"])?;
    let numero = forma(s, &["Numero", "nro"])?;
    let complemento = forma(s, &["Complemento", "xCpl"])?;
    let bairro = forma(s, &["Bairro", "xBairro"])?;
    let municipio = forma(s, &["CodigoMunicipio", "cMun"])?;
    let pais = forma(s, &["CodigoPais", "cPais"])?;
    let informada = |c: &&str| s.chave(c).is_some();
    let no_brasil = [municipio, "CEP"];
    let no_exterior = [pais, "cEndPost", "xCidade", "xEstProvReg"];
    let comuns = [logradouro, numero, complemento, bairro];
    let e_exterior = no_exterior.iter().any(informada);
    let e_nacional = no_brasil.iter().any(informada);
    if e_exterior && e_nacional {
        return Err(s.erro("informe o endereço no Brasil ou no exterior, não os dois"));
    }
    if !e_exterior && !e_nacional && !comuns.iter().any(informada) {
        return Ok(None);
    }
    let (nacional, exterior) = if e_exterior {
        let exterior = EnderecoExterior {
            c_pais: s.exige_texto(pais)?,
            c_end: Some(s.exige_texto("cEndPost")?),
            x_cidade: s.exige_texto("xCidade")?,
            x_est: Some(s.exige_texto("xEstProvReg")?),
        };
        (None, Some(exterior))
    } else {
        let nacional = EnderecoNacional {
            c_mun: s.exige_texto(municipio)?,
            cep: s.exigir("CEP", s.compacto("CEP"))?,
        };
        (Some(nacional), None)
    };
    Ok(Some(Endereco {
        nacional,
        exterior,
        x_lgr: s.exige_texto(logradouro)?,
        nro: s.exige_texto(numero)?,
        x_cpl: s.texto(complemento),
        x_bairro: s.exige_texto(bairro)?,
    }))
}

fn nome(s: &Secao) -> Result<Option<String>, IniError> {
    texto(s, &["RazaoSocial", "xNome"])
}

fn telefone(s: &Secao) -> Result<Option<String>, IniError> {
    compacto(s, &["Telefone", "fone"])
}

fn ler_prestador(s: &Secao) -> Result<Prestador, IniError> {
    Ok(Prestador {
        doc: ler_documento(s)?,
        im: compacto(s, &["InscricaoMunicipal", "IM"])?,
        x_nome: nome(s)?,
        end: ler_endereco(s)?,
        fone: telefone(s)?,
        email: s.texto("Email"),
        reg_trib: RegTrib {
            op_simp_nac: s.exigir("opSimpNac", s.codigo("opSimpNac", &["1", "2", "3"])?)?,
            reg_ap_trib_sn: texto(s, &["RegimeApuracaoSN", "regApTribSN"])?,
            reg_esp_trib: exige_texto(s, &["Regime", "regEspTrib"])?,
        },
    })
}

fn pessoa(s: &Secao) -> Result<Pessoa, IniError> {
    Ok(Pessoa {
        doc: ler_documento(s)?,
        x_nome: nome(s)?,
        end: ler_endereco(s)?,
        fone: telefone(s)?,
        email: s.texto("Email"),
    })
}

fn ler_pessoa(doc: &Documento, secao: &str) -> Result<Option<Pessoa>, IniError> {
    let secao = doc.secao(secao).filter(|s| !s.vazia());
    secao.map(pessoa).transpose()
}

fn ler_destinatario(doc: &Documento) -> Result<Option<Destinatario>, IniError> {
    let Some(s) = doc.secao("Destinatario").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    Ok(Some(Destinatario {
        doc: ler_documento(s)?,
        x_nome: exige_texto(s, &["RazaoSocial", "xNome"])?,
        end: ler_endereco(s)?,
        fone: telefone(s)?,
        email: s.texto("Email"),
    }))
}

fn ler_servico(doc: &Documento) -> Result<Servico, IniError> {
    let s = doc.exige_secao("Servico")?;
    let item = forma(s, &["ItemListaServico", "cTribNac"])?;
    let c_trib_nac = s.ler(item, |v| {
        let codigo = sem_mascara(v);
        if codigo.len() == 6 && codigo.bytes().all(|b| b.is_ascii_digit()) {
            Ok(codigo)
        } else {
            Err("o código de tributação nacional tem 6 dígitos (item, subitem e desdobro)")
        }
    })?;
    Ok(Servico {
        c_loc_prestacao: texto(s, &["CodigoMunicipio", "cLocPrestacao"])?,
        c_pais_prestacao: texto(s, &["CodigoPais", "cPaisPrestacao"])?,
        c_trib_nac: s.exigir(item, c_trib_nac)?,
        c_trib_mun: texto(s, &["CodigoTributacaoMunicipio", "cTribMun"])?,
        c_nbs: compacto(s, &["CodigoNBS", "cNBS"])?,
        c_int_contrib: texto(s, &["CodigoInterContr", "cIntContrib"])?,
        x_desc_serv: exige_texto(s, &["Discriminacao", "xDescServ"])?,
        com_ext: ler_comercio_exterior(doc)?,
        obra: ler_obra(doc)?,
        atv_evento: ler_atividade(doc)?,
        info_compl: ler_informacoes(doc)?,
    })
}

fn ler_comercio_exterior(doc: &Documento) -> Result<Option<ComercioExterior>, IniError> {
    let Some(s) = doc.secao("ComercioExterior").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    Ok(Some(ComercioExterior {
        md_prestacao: s.exige_texto("mdPrestacao")?,
        vinc_prest: s.exige_texto("vincPrest")?,
        tp_moeda: s.exige_texto("tpMoeda")?,
        n_fatura: s.texto("nFatura"),
        v_fatura: valor(s, &["vFatura"])?,
        mec_af_comex_p: s.exige_texto("mecAFComexP")?,
        mec_af_comex_t: s.exige_texto("mecAFComexT")?,
        mov_temp_bens: s.exige_texto("movTempBens")?,
        n_duimp: s.texto("nDUIMP"),
        n_due: s.texto("nDUE"),
        mdic: s.exige_texto("mdic")?,
        n_cont_cambio: s.texto("nContCambio"),
    }))
}

/// Endereço da obra ou do evento: CEP no Brasil, ou código postal, cidade e estado fora.
fn ler_endereco_de_local(s: &Secao) -> Result<Option<EnderecoObraEvento>, IniError> {
    let logradouro = forma(s, &["Endereco", "xLgr"])?;
    let numero = forma(s, &["Numero", "nro"])?;
    let complemento = forma(s, &["Complemento", "xCpl"])?;
    let bairro = forma(s, &["Bairro", "xBairro"])?;
    let exterior = ["cEndPost", "xCidade", "xEstProvReg"];
    let informada = |c: &&str| s.chave(c).is_some();
    let partes = [logradouro, numero, complemento, bairro, "CEP"];
    let e_exterior = exterior.iter().any(informada);
    if !e_exterior && !partes.iter().any(informada) {
        return Ok(None);
    }
    let cep = s.compacto("CEP");
    if e_exterior == cep.is_some() {
        return Err(s.erro("informe o CEP ou o endereço do exterior"));
    }
    let end_ext = e_exterior
        .then(|| {
            Ok::<_, IniError>(EnderecoExteriorSimples {
                c_end_post: s.exige_texto("cEndPost")?,
                x_cidade: s.exige_texto("xCidade")?,
                x_est_prov_reg: s.exige_texto("xEstProvReg")?,
            })
        })
        .transpose()?;
    Ok(Some(EnderecoObraEvento {
        cep,
        end_ext,
        x_lgr: s.exige_texto(logradouro)?,
        nro: s.exige_texto(numero)?,
        x_cpl: s.texto(complemento),
        x_bairro: s.exige_texto(bairro)?,
    }))
}

fn ler_obra(doc: &Documento) -> Result<Option<Obra>, IniError> {
    let Some(s) = doc.secao("ConstrucaoCivil").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    Ok(Some(Obra {
        insc_imob_fisc: s.texto("inscImobFisc"),
        c_obra: texto(s, &["CodigoObra", "cObra"])?,
        c_cib: s.texto("cCIB"),
        end: ler_endereco_de_local(s)?,
    }))
}

fn ler_atividade(doc: &Documento) -> Result<Option<AtividadeEvento>, IniError> {
    let Some(s) = doc.secao("Evento").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    Ok(Some(AtividadeEvento {
        x_nome: s.exige_texto("xNome")?,
        dt_ini: s.exige_data("dtIni")?,
        dt_fim: s.exige_data("dtFim")?,
        c_mun: texto(s, &["CodigoMunicipio", "cMun"])?,
        id_atv_evt: s.texto("idAtvEvt"),
        end: ler_endereco_de_local(s)?,
    }))
}

fn ler_informacoes(doc: &Documento) -> Result<Option<InfoComplementar>, IniError> {
    let itens = doc
        .indexadas("gItemPed", &[])?
        .into_iter()
        .map(|(_, s)| s.exige_texto("xItemPed"))
        .collect::<Result<Vec<_>, _>>()?;
    let s = doc
        .secao("InformacoesComplementares")
        .filter(|s| !s.vazia());
    if s.is_none() && itens.is_empty() {
        return Ok(None);
    }
    let texto = |chave| s.and_then(|s| s.texto(chave));
    Ok(Some(InfoComplementar {
        id_doc_tec: texto("idDocTec"),
        doc_ref: texto("docRef"),
        x_ped: texto("xPed"),
        g_item_ped: itens,
        x_inf_comp: texto("xInfComp"),
    }))
}

fn ler_valores(doc: &Documento) -> Result<Valores, IniError> {
    let s = doc.exige_secao("Valores")?;
    let nao_zero = |v: Option<String>| v.filter(|v| v != "0.00");
    let descontos = Descontos {
        v_desc_incond: nao_zero(valor(s, &["DescontoIncondicionado", "vDescIncond"])?),
        v_desc_cond: nao_zero(valor(s, &["DescontoCondicionado", "vDescCond"])?),
    };
    let tem_desconto = descontos.v_desc_incond.is_some() || descontos.v_desc_cond.is_some();
    Ok(Valores {
        v_receb: valor(s, &["ValorRecebido", "vReceb"])?,
        v_serv: exige_valor(s, &["ValorServicos", "vServ"])?,
        v_desc_cond_incond: tem_desconto.then_some(descontos),
        v_ajuste_bc: ler_ajuste(doc, s)?,
        trib: Some(ler_tributacao(doc)?),
    })
}

fn ler_ajuste(doc: &Documento, s: &Secao) -> Result<Option<AjusteBc>, IniError> {
    let mut documentos = Vec::new();
    for (n, d) in doc.indexadas("DocumentosDeducoes", &[])? {
        documentos.push(ler_documento_do_ajuste(doc, d, n)?);
    }
    let ajuste = AjusteBc {
        p_ajuste_bc_issqn: valor(s, &["pAjusteBCISSQN"])?,
        v_ajuste_bc_issqn: valor(s, &["vAjusteBCISSQN"])?,
        documentos,
        // Único valor do leiaute que pode ser negativo.
        v_ajuste_bc_ibscbs_com_ext: s.ler("vAjusteBCIBSCBSComExt", |v| decimal(v, 2, 2))?,
    };
    let informado = ajuste.p_ajuste_bc_issqn.is_some()
        || ajuste.v_ajuste_bc_issqn.is_some()
        || !ajuste.documentos.is_empty()
        || ajuste.v_ajuste_bc_ibscbs_com_ext.is_some();
    Ok(informado.then_some(ajuste))
}

fn ler_documento_do_ajuste(doc: &Documento, s: &Secao, n: u32) -> Result<DocAjusteBc, IniError> {
    let alguma = |chaves: &[&str]| chaves.iter().any(|c| s.chave(c).is_some());
    let dfe_nacional = alguma(&["tipoChaveDFe", "xTipoChaveDFe", "chaveDFe"])
        .then(|| {
            Ok::<_, IniError>(DocDfeNacional {
                tipo_chave_dfe: s.exige_texto("tipoChaveDFe")?,
                x_tipo_chave_dfe: s.texto("xTipoChaveDFe"),
                chave_dfe: s.exige_texto("chaveDFe")?,
            })
        })
        .transpose()?;
    let doc_fiscal_outro = alguma(&["cMunDocFiscal", "nDocFiscal", "xDocFiscal"])
        .then(|| {
            Ok::<_, IniError>(DocFiscalOutro {
                c_mun_doc_fiscal: s.exige_texto("cMunDocFiscal")?,
                n_doc_fiscal: s.exige_texto("nDocFiscal")?,
                x_doc_fiscal: s.exige_texto("xDocFiscal")?,
            })
        })
        .transpose()?;
    let doc_outro = alguma(&["nDoc", "xDoc"])
        .then(|| {
            Ok::<_, IniError>(DocOutro {
                n_doc: s.exige_texto("nDoc")?,
                x_doc: s.exige_texto("xDoc")?,
            })
        })
        .transpose()?;
    Ok(DocAjusteBc {
        tp_ajuste_bc: s.exige_texto("tpAjusteBC")?,
        x_tp_ajuste_bc: s.texto("xTpAjusteBC"),
        v_tot_doc: exige_valor(s, &["vTotDoc"])?,
        v_ajuste_aplic: exige_valor(s, &["vAjusteAplic"])?,
        dt_emi_doc: s.data("dtEmiDoc")?,
        dt_comp_doc: s.data("dtCompDoc")?,
        dfe_nacional,
        doc_fiscal_outro,
        doc_outro,
        fornec: doc
            .do_indice("fornec", &[n])?
            .filter(|s| !s.vazia())
            .map(pessoa)
            .transpose()?,
    })
}

fn ler_tributacao(doc: &Documento) -> Result<Tributacao, IniError> {
    let m = doc.exige_secao("tribMun")?;
    let tem = |chaves: &[&str]| chaves.iter().any(|c| m.chave(c).is_some());
    let exig_susp = tem(&["tpSusp", "nProcesso"])
        .then(|| {
            Ok::<_, IniError>(ExigibilidadeSuspensa {
                tp_susp: m.exige_texto("tpSusp")?,
                n_processo: m.exige_texto("nProcesso")?,
            })
        })
        .transpose()?;
    let bm = tem(&["nBM", "vRedBCBM", "pRedBCBM"])
        .then(|| {
            Ok::<_, IniError>(BeneficioMunicipal {
                n_bm: m.exige_texto("nBM")?,
                v_red_bc_bm: valor(m, &["vRedBCBM"])?,
                p_red_bc_bm: valor(m, &["pRedBCBM"])?,
            })
        })
        .transpose()?;
    let trib_mun = TribMun {
        trib_issqn: m.exigir("tribISSQN", m.codigo("tribISSQN", &["1", "2", "3", "4"])?)?,
        c_pais_result: m.texto("cPaisResult"),
        tp_imunidade: m.texto("tpImunidade"),
        exig_susp,
        bm,
        tp_ret_issqn: m.exigir("tpRetISSQN", m.codigo("tpRetISSQN", &["1", "2", "3"])?)?,
        p_aliq: valor(m, &["pAliq"])?,
    };
    Ok(Tributacao {
        trib_mun,
        trib_fed: ler_tributacao_federal(doc)?,
        ind_tot_trib: "0".to_owned(),
        tot_trib: Some(ler_total_dos_tributos(doc.exige_secao("totTrib")?)?),
    })
}

fn ler_tributacao_federal(doc: &Documento) -> Result<Option<TribFed>, IniError> {
    let Some(s) = doc.secao("tribFederal").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    let contribuicoes = [
        "CST",
        "vBCPisCofins",
        "pAliqPis",
        "pAliqCofins",
        "vPis",
        "vCofins",
        "tpRetPisCofins",
    ];
    let piscofins = contribuicoes
        .iter()
        .any(|c| s.chave(c).is_some())
        .then(|| {
            Ok::<_, IniError>(PisCofins {
                cst: s.exige_texto("CST")?,
                v_bc: valor(s, &["vBCPisCofins"])?,
                p_aliq_pis: valor(s, &["pAliqPis"])?,
                p_aliq_cofins: valor(s, &["pAliqCofins"])?,
                v_pis: valor(s, &["vPis"])?,
                v_cofins: valor(s, &["vCofins"])?,
                tp_ret: s.texto("tpRetPisCofins"),
            })
        })
        .transpose()?;
    Ok(Some(TribFed {
        piscofins,
        v_ret_cp: valor(s, &["vRetCP"])?,
        v_ret_irrf: valor(s, &["vRetIRRF"])?,
        v_ret_csll: valor(s, &["vRetCSLL"])?,
    }))
}

/// Os quatro modos do `totTrib` são excludentes no leiaute.
fn ler_total_dos_tributos(s: &Secao) -> Result<TotTrib, IniError> {
    let tem = |chaves: &[&str]| chaves.iter().any(|c| s.chave(c).is_some());
    let modos = [
        tem(&["vTotTribFed", "vTotTribEst", "vTotTribMun"]),
        tem(&["pTotTribFed", "pTotTribEst", "pTotTribMun"]),
        tem(&["indTotTrib"]),
        tem(&["pTotTribSN"]),
    ];
    match modos {
        [true, false, false, false] => Ok(TotTrib::Valores {
            v_tot_trib_fed: exige_valor(s, &["vTotTribFed"])?,
            v_tot_trib_est: exige_valor(s, &["vTotTribEst"])?,
            v_tot_trib_mun: exige_valor(s, &["vTotTribMun"])?,
        }),
        [false, true, false, false] => Ok(TotTrib::Percentuais {
            p_tot_trib_fed: exige_valor(s, &["pTotTribFed"])?,
            p_tot_trib_est: exige_valor(s, &["pTotTribEst"])?,
            p_tot_trib_mun: exige_valor(s, &["pTotTribMun"])?,
        }),
        [false, false, true, false] => {
            let indicador = s.exigir("indTotTrib", s.codigo("indTotTrib", &["0"])?)?;
            Ok(TotTrib::Indicador(indicador))
        }
        [false, false, false, true] => {
            Ok(TotTrib::SimplesNacional(exige_valor(s, &["pTotTribSN"])?))
        }
        _ => Err(s.erro("informe um só modo: valores, percentuais, indTotTrib ou pTotTribSN")),
    }
}

fn ler_ibscbs(doc: &Documento) -> Result<Option<Ibscbs>, IniError> {
    let dps = doc.secao("IBSCBSDPS").filter(|s| !s.vazia());
    let Some(g) = doc.secao("gIBSCBS").filter(|s| !s.vazia()) else {
        // Sem o grupo, só finNFSe e indDest têm lugar na DPS.
        return Ok(None);
    };
    let texto = |chave| dps.and_then(|s| s.texto(chave));
    let regular = doc.secao("gTribRegular").filter(|s| !s.vazia());
    let diferimento = doc.secao("gDif").filter(|s| !s.vazia());
    let taxa = |chave: &str| -> Result<Option<String>, IniError> {
        let secao = diferimento;
        secao.map(|s| s.exige_decimal(chave, 2, 2)).transpose()
    };
    let situacao = IbscbsSituacao {
        c_cred_pres: g.texto("cCredPres"),
        cst_reg: regular.map(|s| s.exige_texto("CSTReg")).transpose()?,
        c_class_trib_reg: regular
            .map(|s| s.exige_texto("cClassTribReg"))
            .transpose()?,
        p_dif_uf: taxa("pDifUF")?,
        p_dif_mun: taxa("pDifMun")?,
        p_dif_cbs: taxa("pDifCBS")?,
    };
    let tem_situacao = situacao.c_cred_pres.is_some() || regular.is_some() || diferimento.is_some();
    Ok(Some(Ibscbs {
        ind_final: texto("indFinal"),
        c_ind_op: texto("cIndOp"),
        tp_oper: texto("tpOper"),
        g_ref_nfse: doc
            .indexadas("gRefNFSe", &[])?
            .into_iter()
            .map(|(_, s)| s.exigir("refNFSe", s.compacto("refNFSe")))
            .collect::<Result<_, _>>()?,
        tp_ente_gov: texto("tpEnteGov"),
        imovel: ler_imovel(doc)?,
        cst: g.exige_texto("CST")?,
        c_class_trib: g.exige_texto("cClassTrib")?,
        g_ibscbs: tem_situacao.then_some(situacao),
    }))
}

fn ler_imovel(doc: &Documento) -> Result<Option<ImovelIbscbs>, IniError> {
    let Some(s) = doc.secao("Imovel").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    let locacao = [
        "pCopropriedade",
        "vTotOper",
        "vDescIncondTot",
        "vDescCondTot",
        "dVencOrig",
    ];
    let g_locacao = locacao
        .iter()
        .any(|c| s.chave(c).is_some())
        .then(|| {
            Ok::<_, IniError>(LocacaoImovelIbscbs {
                p_copropriedade: exige_valor(s, &["pCopropriedade"])?,
                v_tot_oper: exige_valor(s, &["vTotOper"])?,
                v_desc_incond_tot: valor(s, &["vDescIncondTot"])?,
                v_desc_cond_tot: valor(s, &["vDescCondTot"])?,
                d_venc_orig: s.data("dVencOrig")?,
            })
        })
        .transpose()?;
    let mut unidades = Vec::new();
    for (_, u) in doc.indexadas("gUnidImob", &[])? {
        let c_cib = u.texto("cCIB");
        let end = if c_cib.is_some() {
            None
        } else {
            Some(EnderecoImovelIbscbs {
                cep: u.exigir("CEP", u.compacto("CEP"))?,
                x_lgr: exige_texto(u, &["Endereco", "xLgr"])?,
                nro: exige_texto(u, &["Numero", "nro"])?,
                x_cpl: texto(u, &["Complemento", "xCpl"])?,
                x_bairro: texto(u, &["Bairro", "xBairro"])?,
            })
        };
        unidades.push(UnidadeImobiliariaIbscbs {
            insc_imob_fisc: u.texto("inscImobFisc"),
            c_cib,
            end,
        });
    }
    Ok(Some(ImovelIbscbs {
        c_mun: exige_texto(s, &["CodigoMunicipio", "cMun"])?,
        g_locacao,
        g_unid_imob: unidades,
    }))
}

pub(super) fn ler_cancelamento(s: &Secao) -> Result<PedidoEvento, IniError> {
    let ch_nfse = s.ler("ChaveNFSe", |v| {
        let chave = sem_mascara(v);
        if chave.len() == 50 && chave.bytes().all(|b| b.is_ascii_digit()) {
            Ok(chave)
        } else {
            Err("a chave da NFS-e nacional tem 50 dígitos")
        }
    })?;
    let ch_nfse = s.exigir("ChaveNFSe", ch_nfse)?;
    let uf = fiscal_core::state_codes::get_state_by_code(&ch_nfse[..2])
        .map_err(|_| s.erro_em("ChaveNFSe", "a chave não começa com código de município"))?;
    let pedido = PedidoEvento {
        tp_amb: s.exigir("tpAmb", s.codigo("tpAmb", &["1", "2"])?)?,
        ver_aplic: s.exige_texto("verAplic")?,
        dh_evento: s.exige_data_hora("dhEvento", fuso_da_uf(uf))?,
        autor: ler_documento(s)?,
        ch_nfse,
        detalhe: DetalheEvento::Cancelamento {
            c_motivo: s.exigir(
                "CodCancelamento",
                s.codigo("CodCancelamento", &["1", "2", "9"])?,
            )?,
            x_motivo: s.exige_texto("MotCancelamento")?,
        },
    };
    build_evento_xml(&pedido).map_err(|e| {
        let chave = if e.field.contains("x_motivo") {
            "MotCancelamento"
        } else {
            "ChaveNFSe"
        };
        s.erro_em(chave, format!("o montador oficial recusou: {e}"))
    })?;
    Ok(pedido)
}
