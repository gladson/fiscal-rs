//! Parser estruturado de retornos XML (`<NFSe>` e `<evento>`) da NFS-e Nacional.
//!
//! Extrai os campos fiscais principais sem usar ponto flutuante (valores e
//! alíquotas permanecem como decimais lexicais), servindo tanto para consulta
//! estruturada (Rust / N-API) quanto para geração de DANFSE offline.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};

/// Erro ao ler XML de `<NFSe>` ou `<evento>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Descrição do problema encontrado.
    pub mensagem: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "falha ao interpretar XML da NFS-e Nacional: {}",
            self.mensagem
        )
    }
}

impl std::error::Error for ParseError {}

/// Resultado do parser.
pub type Result<T> = std::result::Result<T, ParseError>;

/// Dados extraídos de uma `<NFSe>` (leiaute 1.01 ou 1.02).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NfseParseada {
    /// Versão informada no atributo `versao` de `<NFSe>`.
    pub versao: Option<String>,
    /// Atributo `Id` de `<infNFSe>` (normalmente `NFS` + 50 dígitos).
    pub id: String,
    /// Chave de acesso da NFS-e (50 posições, sem o prefixo `NFS`).
    pub chave: String,
    /// Número da NFS-e (`nNFSe`).
    pub numero: String,
    /// Número sequencial do DF-e (`nDFSe`).
    pub n_dfse: Option<String>,
    /// Código de status da geração (`cStat`).
    pub c_stat: Option<String>,
    /// Data e hora de processamento (`dhProc`).
    pub dh_proc: Option<String>,
    /// Município emissor (`xLocEmi`).
    pub x_loc_emi: Option<String>,
    /// Local da prestação (`xLocPrestacao`).
    pub x_loc_prestacao: Option<String>,
    /// Código IBGE do município de incidência (`cLocIncid`).
    pub c_loc_incid: Option<String>,
    /// Nome do município de incidência (`xLocIncid`).
    pub x_loc_incid: Option<String>,
    /// Descrição do código de tributação nacional (`xTribNac`).
    pub x_trib_nac: Option<String>,
    /// Descrição do código de tributação municipal (`xTribMun`).
    pub x_trib_mun: Option<String>,
    /// Descrição do código NBS (`xNBS`).
    pub x_nbs: Option<String>,
    /// Versão do aplicativo gerador (`verAplic`).
    pub ver_aplic: Option<String>,
    /// Ambiente gerador (`ambGer`).
    pub amb_ger: Option<String>,
    /// Tipo de emissão (`tpEmis`).
    pub tp_emis: Option<String>,
    /// Outras informações (`xOutInf`).
    pub x_out_inf: Option<String>,
    /// Emitente/prestador (`infNFSe/emit`).
    pub emitente: Option<EmitenteParseado>,
    /// Valores calculados do ISSQN (`infNFSe/valores`).
    pub valores: ValoresNfseParseados,
    /// Valores calculados de IBS e CBS (`infNFSe/IBSCBS`).
    pub ibscbs: Option<IbscbsNfseParseado>,
    /// Resumo da DPS embutida (`infNFSe/DPS/infDPS`).
    pub dps: Option<ResumoDpsParseado>,
}

/// Dados do emitente extraídos de `<infNFSe><emit>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmitenteParseado {
    /// CNPJ ou CPF do emitente.
    pub doc: Option<String>,
    /// Inscrição municipal.
    pub im: Option<String>,
    /// Nome ou razão social (`xNome`).
    pub x_nome: Option<String>,
    /// Nome fantasia (`xFant`).
    pub x_fant: Option<String>,
    /// Logradouro (`enderNac/xLgr`).
    pub x_lgr: Option<String>,
    /// Número (`enderNac/nro`).
    pub nro: Option<String>,
    /// Complemento (`enderNac/xCpl`).
    pub x_cpl: Option<String>,
    /// Bairro (`enderNac/xBairro`).
    pub x_bairro: Option<String>,
    /// Código IBGE do município (`enderNac/cMun`).
    pub c_mun: Option<String>,
    /// UF (`enderNac/UF`).
    pub uf: Option<String>,
    /// CEP (`enderNac/CEP`).
    pub cep: Option<String>,
    /// Telefone (`fone`).
    pub fone: Option<String>,
    /// E-mail (`email`).
    pub email: Option<String>,
}

/// Valores calculados pela Sefin Nacional (`infNFSe/valores`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValoresNfseParseados {
    /// Ajuste de base de cálculo do ISSQN (`vCalcAjusteBCISSQN` ou `vCalcDR`).
    pub v_calc_ajuste_bc_issqn: Option<String>,
    /// Tipo de benefício municipal (`tpBM`).
    pub tp_bm: Option<String>,
    /// Valor calculado do benefício municipal (`vCalcBM`).
    pub v_calc_bm: Option<String>,
    /// Base de cálculo do ISSQN (`vBC`).
    pub v_bc: Option<String>,
    /// Alíquota aplicada do ISSQN (`pAliqAplic`).
    pub p_aliq_aplic: Option<String>,
    /// Valor do ISSQN calculado (`vISSQN`).
    pub v_issqn: Option<String>,
    /// Valor total de retenções (`vTotalRet`).
    pub v_total_ret: Option<String>,
    /// Valor líquido da NFS-e (`vLiq`).
    pub v_liq: Option<String>,
}

/// Valores calculados de IBS e CBS (`infNFSe/IBSCBS`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IbscbsNfseParseado {
    /// Código IBGE da localidade de incidência (`cLocalidadeIncid`).
    pub c_localidade_incid: Option<String>,
    /// Nome da localidade de incidência (`xLocalidadeIncid`).
    pub x_localidade_incid: Option<String>,
    /// Percentual redutor (`pRedutor`).
    pub p_redutor: Option<String>,
    /// Base de cálculo de IBS/CBS (`valores/vBC`).
    pub v_bc: Option<String>,
    /// Alíquota efetiva do IBS estadual (`valores/uf/pAliqEfetUF`).
    pub p_aliq_efet_uf: Option<String>,
    /// Alíquota efetiva do IBS municipal (`valores/mun/pAliqEfetMun`).
    pub p_aliq_efet_mun: Option<String>,
    /// Alíquota efetiva da CBS (`valores/fed/pAliqEfetCBS`).
    pub p_aliq_efet_cbs: Option<String>,
    /// Totais calculados em `totCIBS`.
    pub tot_cibs: Option<TotCibsParseado>,
}

/// Totais consolidados de IBS e CBS (`infNFSe/IBSCBS/totCIBS`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotCibsParseado {
    /// Valor total da nota fiscal (`vTotNF`).
    pub v_tot_nf: Option<String>,
    /// Valor total do IBS (`gIBS/vIBSTot`).
    pub v_ibs_tot: Option<String>,
    /// Valor do IBS estadual (`gIBS/gIBSUFTot/vIBSUF`).
    pub v_ibs_uf: Option<String>,
    /// Valor do IBS municipal (`gIBS/gIBSMunTot/vIBSMun`).
    pub v_ibs_mun: Option<String>,
    /// Valor da CBS (`gCBS/vCBS`).
    pub v_cbs: Option<String>,
}

/// Resumo da DPS embutida na `<NFSe>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumoDpsParseado {
    /// Atributo `Id` de `<infDPS>`.
    pub id: Option<String>,
    /// Ambiente (`tpAmb`).
    pub tp_amb: Option<String>,
    /// Data e hora de emissão (`dhEmi`).
    pub dh_emi: Option<String>,
    /// Série da DPS (`serie`).
    pub serie: Option<String>,
    /// Número da DPS (`nDPS`).
    pub n_dps: Option<String>,
    /// Data de competência (`dCompet`).
    pub d_compet: Option<String>,
    /// Município emissor (`cLocEmi`).
    pub c_loc_emi: Option<String>,
    /// Documento (CNPJ/CPF/NIF) do prestador.
    pub prestador_doc: Option<String>,
    /// Nome ou razão social do prestador.
    pub prestador_nome: Option<String>,
    /// Documento (CNPJ/CPF/NIF) do tomador.
    pub tomador_doc: Option<String>,
    /// Nome ou razão social do tomador.
    pub tomador_nome: Option<String>,
    /// Código de tributação nacional (`cTribNac`).
    pub c_trib_nac: Option<String>,
    /// Descrição do serviço (`xDescServ`).
    pub x_desc_serv: Option<String>,
    /// Valor do serviço (`vServ`).
    pub v_serv: Option<String>,
    /// Alíquota declarada (`pAliq`).
    pub p_aliq: Option<String>,
}

/// Dados extraídos de um `<evento>` de retorno (contribuinte ou município).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventoParseado {
    /// Versão informada em `<evento versao="...">`.
    pub versao: Option<String>,
    /// Atributo `Id` de `<infEvento>` (normalmente `EVT` + chave + código + sequência).
    pub id: String,
    /// Versão do aplicativo processador (`infEvento/verAplic`).
    pub ver_aplic: Option<String>,
    /// Ambiente gerador do evento (`infEvento/ambGer`).
    pub amb_ger: Option<String>,
    /// Número sequencial do evento (`infEvento/nSeqEvento`).
    pub n_seq_evento: Option<u32>,
    /// Data e hora de processamento (`infEvento/dhProc`).
    pub dh_proc: Option<String>,
    /// Número do DF-e do evento (`infEvento/nDFSe`).
    pub n_dfse: Option<String>,
    /// Ambiente do pedido (`infPedReg/tpAmb`).
    pub tp_amb: Option<String>,
    /// Data e hora do pedido (`infPedReg/dhEvento`).
    pub dh_evento: Option<String>,
    /// CNPJ ou CPF do autor (`CNPJAutor` / `CPFAutor`).
    pub autor_doc: Option<String>,
    /// Chave de acesso da NFS-e afetada (`chNFSe`).
    pub ch_nfse: Option<String>,
    /// Código de 6 dígitos do evento (ex.: `101101`, `105102`, `105104`, `305101`).
    pub codigo_evento: Option<String>,
    /// Descrição oficial do evento (`xDesc`).
    pub x_desc: Option<String>,
    /// Código do motivo (`cMotivo`), quando presente.
    pub c_motivo: Option<String>,
    /// Descrição do motivo (`xMotivo`), quando presente.
    pub x_motivo: Option<String>,
    /// Chave da NFS-e substituta (`chSubstituta`, evento `105102`).
    pub ch_substituta: Option<String>,
    /// CPF do agente tributário municipal (`CPFAgTrib`, eventos municipais).
    pub cpf_ag_trib: Option<String>,
    /// Número do processo administrativo (`nProcAdm`, eventos municipais).
    pub n_proc_adm: Option<String>,
    /// Descrição do processo administrativo (`xProcAdm`, evento `305101`).
    pub x_proc_adm: Option<String>,
    /// Identificador de evento referenciado (`idEvManifRej` ou `idBloqOfic`).
    pub id_evento_ref: Option<String>,
    /// Código de evento referenciado (`codEvento`, evento `305102`).
    pub cod_evento_ref: Option<String>,
}

/// Faz o parsing estruturado de um XML `<NFSe>` da NFS-e Nacional (1.01 ou 1.02).
pub fn parse_nfse_xml(xml: &str) -> Result<NfseParseada> {
    let mut reader = Reader::from_str(xml);
    let mut texto = String::new();

    let mut path: Vec<String> = Vec::new();
    let mut nfse = NfseParseada::default();
    let mut viu_inf_nfse = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                texto.clear();
                let name = local_name(e.name().as_ref());
                path.push(name.clone());
                handle_nfse_start(&path, e, &mut nfse, &mut viu_inf_nfse);
            }
            Ok(Event::Empty(ref e)) => {
                let name = local_name(e.name().as_ref());
                path.push(name);
                handle_nfse_start(&path, e, &mut nfse, &mut viu_inf_nfse);
                path.pop();
            }
            Ok(Event::End(_)) => {
                let value = texto.trim();
                if !value.is_empty() {
                    handle_nfse_text(&path, value, &mut nfse);
                }
                texto.clear();
                path.pop();
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(ParseError {
                    mensagem: format!("XML mal-formado: {err}"),
                });
            }
            Ok(evento) => acumular_texto(&evento, &mut texto)?,
        }
        buf.clear();
    }

    if !path.is_empty() {
        return Err(ParseError {
            mensagem: "XML truncado ou com tags não fechadas".into(),
        });
    }

    if !viu_inf_nfse {
        return Err(ParseError {
            mensagem: "elemento <infNFSe> não encontrado no XML".into(),
        });
    }

    Ok(nfse)
}

/// Faz o parsing estruturado de um XML `<evento>` de retorno da NFS-e Nacional.
///
/// Suporta eventos do contribuinte (`101101`, `101103`, `202201`..`204207`) e
/// eventos municipais/oficiais (`105102`, `105104`, `105105`, `205204`, `205208`,
/// `305101`..`305103`).
pub fn parse_evento_xml(xml: &str) -> Result<EventoParseado> {
    let mut reader = Reader::from_str(xml);
    let mut texto = String::new();

    let mut path: Vec<String> = Vec::new();
    let mut evento = EventoParseado::default();
    let mut viu_inf_evento = false;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                texto.clear();
                let name = local_name(e.name().as_ref());
                path.push(name);
                handle_evento_start(&path, e, &mut evento, &mut viu_inf_evento);
            }
            Ok(Event::Empty(ref e)) => {
                let name = local_name(e.name().as_ref());
                path.push(name);
                handle_evento_start(&path, e, &mut evento, &mut viu_inf_evento);
                path.pop();
            }
            Ok(Event::End(_)) => {
                let value = texto.trim();
                if !value.is_empty() {
                    handle_evento_text(&path, value, &mut evento);
                }
                texto.clear();
                path.pop();
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(ParseError {
                    mensagem: format!("XML mal-formado: {err}"),
                });
            }
            Ok(evento) => acumular_texto(&evento, &mut texto)?,
        }
        buf.clear();
    }

    if !path.is_empty() {
        return Err(ParseError {
            mensagem: "XML truncado ou com tags não fechadas".into(),
        });
    }

    if !viu_inf_evento {
        return Err(ParseError {
            mensagem: "elemento <infEvento> não encontrado no XML".into(),
        });
    }

    Ok(evento)
}

fn handle_nfse_start(
    path: &[String],
    e: &BytesStart<'_>,
    nfse: &mut NfseParseada,
    viu_inf_nfse: &mut bool,
) {
    match path_slice(path).as_slice() {
        ["NFSe"] => {
            nfse.versao = attr_val(e, "versao");
        }
        ["NFSe", "infNFSe"] => {
            *viu_inf_nfse = true;
            if let Some(id) = attr_val(e, "Id") {
                nfse.chave = id.strip_prefix("NFS").unwrap_or(&id).to_owned();
                nfse.id = id;
            }
        }
        ["NFSe", "infNFSe", "emit"] => {
            nfse.emitente.get_or_insert_with(EmitenteParseado::default);
        }
        ["NFSe", "infNFSe", "IBSCBS"] => {
            nfse.ibscbs.get_or_insert_with(IbscbsNfseParseado::default);
        }
        ["NFSe", "infNFSe", "IBSCBS", "totCIBS"] => {
            let ibs = nfse.ibscbs.get_or_insert_with(IbscbsNfseParseado::default);
            ibs.tot_cibs.get_or_insert_with(TotCibsParseado::default);
        }
        ["NFSe", "infNFSe", "DPS", "infDPS"] => {
            let dps = nfse.dps.get_or_insert_with(ResumoDpsParseado::default);
            dps.id = attr_val(e, "Id");
        }
        _ => {}
    }
}

fn handle_nfse_text(path: &[String], value: &str, nfse: &mut NfseParseada) {
    match path_slice(path).as_slice() {
        ["NFSe", "infNFSe", "nNFSe"] => nfse.numero = value.to_owned(),
        ["NFSe", "infNFSe", "nDFSe"] => nfse.n_dfse = Some(value.to_owned()),
        ["NFSe", "infNFSe", "cStat"] => nfse.c_stat = Some(value.to_owned()),
        ["NFSe", "infNFSe", "dhProc"] => nfse.dh_proc = Some(value.to_owned()),
        ["NFSe", "infNFSe", "xLocEmi"] => nfse.x_loc_emi = Some(value.to_owned()),
        ["NFSe", "infNFSe", "xLocPrestacao"] => nfse.x_loc_prestacao = Some(value.to_owned()),
        ["NFSe", "infNFSe", "cLocIncid"] => nfse.c_loc_incid = Some(value.to_owned()),
        ["NFSe", "infNFSe", "xLocIncid"] => nfse.x_loc_incid = Some(value.to_owned()),
        ["NFSe", "infNFSe", "xTribNac"] => nfse.x_trib_nac = Some(value.to_owned()),
        ["NFSe", "infNFSe", "xTribMun"] => nfse.x_trib_mun = Some(value.to_owned()),
        ["NFSe", "infNFSe", "xNBS"] => nfse.x_nbs = Some(value.to_owned()),
        ["NFSe", "infNFSe", "verAplic"] => nfse.ver_aplic = Some(value.to_owned()),
        ["NFSe", "infNFSe", "ambGer"] => nfse.amb_ger = Some(value.to_owned()),
        ["NFSe", "infNFSe", "tpEmis"] => nfse.tp_emis = Some(value.to_owned()),
        ["NFSe", "infNFSe", "xOutInf"] => nfse.x_out_inf = Some(value.to_owned()),

        // Emitente
        ["NFSe", "infNFSe", "emit", tag] => {
            let emit = nfse.emitente.get_or_insert_with(EmitenteParseado::default);
            match *tag {
                "CNPJ" | "CPF" => emit.doc = Some(value.to_owned()),
                "IM" => emit.im = Some(value.to_owned()),
                "xNome" => emit.x_nome = Some(value.to_owned()),
                "xFant" => emit.x_fant = Some(value.to_owned()),
                "fone" => emit.fone = Some(value.to_owned()),
                "email" => emit.email = Some(value.to_owned()),
                _ => {}
            }
        }
        ["NFSe", "infNFSe", "emit", "enderNac", tag] => {
            let emit = nfse.emitente.get_or_insert_with(EmitenteParseado::default);
            match *tag {
                "xLgr" => emit.x_lgr = Some(value.to_owned()),
                "nro" => emit.nro = Some(value.to_owned()),
                "xCpl" => emit.x_cpl = Some(value.to_owned()),
                "xBairro" => emit.x_bairro = Some(value.to_owned()),
                "cMun" => emit.c_mun = Some(value.to_owned()),
                "UF" => emit.uf = Some(value.to_owned()),
                "CEP" => emit.cep = Some(value.to_owned()),
                _ => {}
            }
        }

        // Valores ISSQN
        ["NFSe", "infNFSe", "valores", tag] => match *tag {
            "vCalcAjusteBCISSQN" | "vCalcDR" => {
                nfse.valores.v_calc_ajuste_bc_issqn = Some(value.to_owned());
            }
            "tpBM" => nfse.valores.tp_bm = Some(value.to_owned()),
            "vCalcBM" => nfse.valores.v_calc_bm = Some(value.to_owned()),
            "vBC" => nfse.valores.v_bc = Some(value.to_owned()),
            "pAliqAplic" => nfse.valores.p_aliq_aplic = Some(value.to_owned()),
            "vISSQN" => nfse.valores.v_issqn = Some(value.to_owned()),
            "vTotalRet" => nfse.valores.v_total_ret = Some(value.to_owned()),
            "vLiq" => nfse.valores.v_liq = Some(value.to_owned()),
            _ => {}
        },

        // IBSCBS calculado
        ["NFSe", "infNFSe", "IBSCBS", tag] => {
            let ibs = nfse.ibscbs.get_or_insert_with(IbscbsNfseParseado::default);
            match *tag {
                "cLocalidadeIncid" => ibs.c_localidade_incid = Some(value.to_owned()),
                "xLocalidadeIncid" => ibs.x_localidade_incid = Some(value.to_owned()),
                "pRedutor" => ibs.p_redutor = Some(value.to_owned()),
                _ => {}
            }
        }
        ["NFSe", "infNFSe", "IBSCBS", "valores", "vBC"] => {
            let ibs = nfse.ibscbs.get_or_insert_with(IbscbsNfseParseado::default);
            ibs.v_bc = Some(value.to_owned());
        }
        ["NFSe", "infNFSe", "IBSCBS", "valores", "uf", "pAliqEfetUF"] => {
            let ibs = nfse.ibscbs.get_or_insert_with(IbscbsNfseParseado::default);
            ibs.p_aliq_efet_uf = Some(value.to_owned());
        }
        [
            "NFSe",
            "infNFSe",
            "IBSCBS",
            "valores",
            "mun",
            "pAliqEfetMun",
        ] => {
            let ibs = nfse.ibscbs.get_or_insert_with(IbscbsNfseParseado::default);
            ibs.p_aliq_efet_mun = Some(value.to_owned());
        }
        [
            "NFSe",
            "infNFSe",
            "IBSCBS",
            "valores",
            "fed",
            "pAliqEfetCBS",
        ] => {
            let ibs = nfse.ibscbs.get_or_insert_with(IbscbsNfseParseado::default);
            ibs.p_aliq_efet_cbs = Some(value.to_owned());
        }
        ["NFSe", "infNFSe", "IBSCBS", "totCIBS", "vTotNF"] => {
            let tot = nfse
                .ibscbs
                .get_or_insert_with(IbscbsNfseParseado::default)
                .tot_cibs
                .get_or_insert_with(TotCibsParseado::default);
            tot.v_tot_nf = Some(value.to_owned());
        }
        ["NFSe", "infNFSe", "IBSCBS", "totCIBS", "gIBS", "vIBSTot"] => {
            let tot = nfse
                .ibscbs
                .get_or_insert_with(IbscbsNfseParseado::default)
                .tot_cibs
                .get_or_insert_with(TotCibsParseado::default);
            tot.v_ibs_tot = Some(value.to_owned());
        }
        [
            "NFSe",
            "infNFSe",
            "IBSCBS",
            "totCIBS",
            "gIBS",
            "gIBSUFTot",
            "vIBSUF",
        ] => {
            let tot = nfse
                .ibscbs
                .get_or_insert_with(IbscbsNfseParseado::default)
                .tot_cibs
                .get_or_insert_with(TotCibsParseado::default);
            tot.v_ibs_uf = Some(value.to_owned());
        }
        [
            "NFSe",
            "infNFSe",
            "IBSCBS",
            "totCIBS",
            "gIBS",
            "gIBSMunTot",
            "vIBSMun",
        ] => {
            let tot = nfse
                .ibscbs
                .get_or_insert_with(IbscbsNfseParseado::default)
                .tot_cibs
                .get_or_insert_with(TotCibsParseado::default);
            tot.v_ibs_mun = Some(value.to_owned());
        }
        ["NFSe", "infNFSe", "IBSCBS", "totCIBS", "gCBS", "vCBS"] => {
            let tot = nfse
                .ibscbs
                .get_or_insert_with(IbscbsNfseParseado::default)
                .tot_cibs
                .get_or_insert_with(TotCibsParseado::default);
            tot.v_cbs = Some(value.to_owned());
        }

        // DPS embutida
        ["NFSe", "infNFSe", "DPS", "infDPS", tag] => {
            let dps = nfse.dps.get_or_insert_with(ResumoDpsParseado::default);
            match *tag {
                "tpAmb" => dps.tp_amb = Some(value.to_owned()),
                "dhEmi" => dps.dh_emi = Some(value.to_owned()),
                "serie" => dps.serie = Some(value.to_owned()),
                "nDPS" => dps.n_dps = Some(value.to_owned()),
                "dCompet" => dps.d_compet = Some(value.to_owned()),
                "cLocEmi" => dps.c_loc_emi = Some(value.to_owned()),
                _ => {}
            }
        }
        ["NFSe", "infNFSe", "DPS", "infDPS", "prest", tag] => {
            let dps = nfse.dps.get_or_insert_with(ResumoDpsParseado::default);
            match *tag {
                "CNPJ" | "CPF" | "NIF" => dps.prestador_doc = Some(value.to_owned()),
                "xNome" => dps.prestador_nome = Some(value.to_owned()),
                _ => {}
            }
        }
        ["NFSe", "infNFSe", "DPS", "infDPS", "toma", tag] => {
            let dps = nfse.dps.get_or_insert_with(ResumoDpsParseado::default);
            match *tag {
                "CNPJ" | "CPF" | "NIF" => dps.tomador_doc = Some(value.to_owned()),
                "xNome" => dps.tomador_nome = Some(value.to_owned()),
                _ => {}
            }
        }
        ["NFSe", "infNFSe", "DPS", "infDPS", "serv", "cServ", tag] => {
            let dps = nfse.dps.get_or_insert_with(ResumoDpsParseado::default);
            match *tag {
                "cTribNac" => dps.c_trib_nac = Some(value.to_owned()),
                "xDescServ" => dps.x_desc_serv = Some(value.to_owned()),
                _ => {}
            }
        }
        [
            "NFSe",
            "infNFSe",
            "DPS",
            "infDPS",
            "valores",
            "vServPrest",
            "vServ",
        ] => {
            let dps = nfse.dps.get_or_insert_with(ResumoDpsParseado::default);
            dps.v_serv = Some(value.to_owned());
        }
        [
            "NFSe",
            "infNFSe",
            "DPS",
            "infDPS",
            "valores",
            "trib",
            "tribMun",
            "pAliq",
        ] => {
            let dps = nfse.dps.get_or_insert_with(ResumoDpsParseado::default);
            dps.p_aliq = Some(value.to_owned());
        }
        _ => {}
    }
}

fn handle_evento_start(
    path: &[String],
    e: &BytesStart<'_>,
    evento: &mut EventoParseado,
    viu_inf_evento: &mut bool,
) {
    match path_slice(path).as_slice() {
        ["evento"] => {
            evento.versao = attr_val(e, "versao");
        }
        ["evento", "infEvento"] => {
            *viu_inf_evento = true;
            if let Some(id) = attr_val(e, "Id") {
                evento.id = id;
            }
        }
        ["evento", "infEvento", "pedRegEvento", "infPedReg", detalhe] => {
            if let Some(codigo) = detalhe.strip_prefix('e')
                && codigo.len() == 6
                && codigo.bytes().all(|b| b.is_ascii_digit())
            {
                evento.codigo_evento = Some(codigo.to_owned());
            }
        }
        _ => {}
    }
}

fn handle_evento_text(path: &[String], value: &str, evento: &mut EventoParseado) {
    match path_slice(path).as_slice() {
        ["evento", "infEvento", tag] => match *tag {
            "verAplic" => evento.ver_aplic = Some(value.to_owned()),
            "ambGer" => evento.amb_ger = Some(value.to_owned()),
            "nSeqEvento" => evento.n_seq_evento = value.parse().ok(),
            "dhProc" => evento.dh_proc = Some(value.to_owned()),
            "nDFSe" => evento.n_dfse = Some(value.to_owned()),
            _ => {}
        },
        ["evento", "infEvento", "pedRegEvento", "infPedReg", tag] => match *tag {
            "tpAmb" => evento.tp_amb = Some(value.to_owned()),
            "dhEvento" => evento.dh_evento = Some(value.to_owned()),
            "CNPJAutor" | "CPFAutor" => evento.autor_doc = Some(value.to_owned()),
            "chNFSe" => evento.ch_nfse = Some(value.to_owned()),
            _ => {}
        },
        [
            "evento",
            "infEvento",
            "pedRegEvento",
            "infPedReg",
            detalhe,
            tag,
        ] if detalhe.starts_with('e') && detalhe.len() == 7 => match *tag {
            "xDesc" => evento.x_desc = Some(value.to_owned()),
            "cMotivo" => evento.c_motivo = Some(value.to_owned()),
            "xMotivo" => evento.x_motivo = Some(value.to_owned()),
            "chSubstituta" => evento.ch_substituta = Some(value.to_owned()),
            "CPFAgTrib" => evento.cpf_ag_trib = Some(value.to_owned()),
            "nProcAdm" => evento.n_proc_adm = Some(value.to_owned()),
            "xProcAdm" => evento.x_proc_adm = Some(value.to_owned()),
            "idEvManifRej" | "idBloqOfic" => evento.id_evento_ref = Some(value.to_owned()),
            "codEvento" => evento.cod_evento_ref = Some(value.to_owned()),
            _ => {}
        },
        _ => {}
    }
}

/// Junta os pedaços de um texto: o leitor entrega cada entidade, como `&amp;`, à parte.
fn acumular_texto(evento: &Event<'_>, texto: &mut String) -> Result<()> {
    let invalido = |detalhe: String| ParseError {
        mensagem: format!("texto XML inválido: {detalhe}"),
    };
    match evento {
        Event::Text(e) => texto.push_str(&e.decode().map_err(|e| invalido(e.to_string()))?),
        Event::CData(e) => texto.push_str(&e.decode().map_err(|e| invalido(e.to_string()))?),
        Event::GeneralRef(e) => {
            if let Some(c) = e.resolve_char_ref().map_err(|e| invalido(e.to_string()))? {
                texto.push(c);
                return Ok(());
            }
            let nome = e.decode().map_err(|e| invalido(e.to_string()))?;
            let valor = quick_xml::escape::resolve_predefined_entity(&nome)
                .ok_or_else(|| invalido(format!("entidade desconhecida &{nome};")))?;
            texto.push_str(valor);
        }
        _ => {}
    }
    Ok(())
}

fn local_name(raw: &[u8]) -> String {
    let s = std::str::from_utf8(raw).unwrap_or_default();
    match s.rsplit_once(':') {
        Some((_, local)) => local.to_owned(),
        None => s.to_owned(),
    }
}

fn path_slice(path: &[String]) -> Vec<&str> {
    path.iter().map(String::as_str).collect()
}

fn attr_val(e: &BytesStart<'_>, target: &str) -> Option<String> {
    e.attributes().flatten().find_map(|a| {
        let key = local_name(a.key.as_ref());
        if key == target {
            std::str::from_utf8(a.value.as_ref())
                .ok()
                .map(str::to_owned)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_nfse_extrai_campos_principais_ibscbs_e_dps() {
        let xml = r#"<NFSe xmlns="http://www.sped.fazenda.gov.br/nfse" versao="1.02">
          <infNFSe Id="NFS35503082212345678000190000000000000126121234567890">
            <xLocEmi>São Paulo</xLocEmi>
            <xLocPrestacao>São Paulo</xLocPrestacao>
            <nNFSe>42</nNFSe>
            <cLocIncid>3550308</cLocIncid>
            <xLocIncid>São Paulo</xLocIncid>
            <xTribNac>Análise e desenvolvimento de sistemas</xTribNac>
            <verAplic>sefin-1.02</verAplic>
            <ambGer>2</ambGer>
            <tpEmis>1</tpEmis>
            <cStat>100</cStat>
            <dhProc>2026-12-20T10:00:05-03:00</dhProc>
            <nDFSe>9001</nDFSe>
            <emit>
              <CNPJ>12345678000190</CNPJ>
              <IM>12345678</IM>
              <xNome>EMPRESA PRESTADORA LTDA</xNome>
              <enderNac>
                <xLgr>Av. Paulista</xLgr>
                <nro>1000</nro>
                <xBairro>Bela Vista</xBairro>
                <cMun>3550308</cMun>
                <UF>SP</UF>
                <CEP>01310100</CEP>
              </enderNac>
              <email>contato@exemplo.com.br</email>
            </emit>
            <valores>
              <vBC>1000.00</vBC>
              <pAliqAplic>5.00</pAliqAplic>
              <vISSQN>50.00</vISSQN>
              <vTotalRet>0.00</vTotalRet>
              <vLiq>1000.00</vLiq>
            </valores>
            <IBSCBS>
              <cLocalidadeIncid>3550308</cLocalidadeIncid>
              <xLocalidadeIncid>São Paulo</xLocalidadeIncid>
              <valores>
                <vBC>950.00</vBC>
                <uf><pIBSUF>0.10</pIBSUF><pAliqEfetUF>0.10</pAliqEfetUF></uf>
                <mun><pIBSMun>0.00</pIBSMun><pAliqEfetMun>0.00</pAliqEfetMun></mun>
                <fed><pCBS>0.90</pCBS><pAliqEfetCBS>0.90</pAliqEfetCBS></fed>
              </valores>
              <totCIBS>
                <vTotNF>1000.00</vTotNF>
                <gIBS>
                  <vIBSTot>0.95</vIBSTot>
                  <gIBSUFTot><vIBSUF>0.95</vIBSUF></gIBSUFTot>
                  <gIBSMunTot><vIBSMun>0.00</vIBSMun></gIBSMunTot>
                </gIBS>
                <gCBS><vCBS>8.55</vCBS></gCBS>
              </totCIBS>
            </IBSCBS>
            <DPS versao="1.02">
              <infDPS Id="DPS355030821234567800019000001000000000000001">
                <tpAmb>2</tpAmb>
                <dhEmi>2026-12-20T10:00:00-03:00</dhEmi>
                <serie>1</serie>
                <nDPS>1</nDPS>
                <dCompet>2026-12-20</dCompet>
                <cLocEmi>3550308</cLocEmi>
                <prest><CNPJ>12345678000190</CNPJ><xNome>EMPRESA PRESTADORA LTDA</xNome></prest>
                <toma><CPF>12345678909</CPF><xNome>CLIENTE FINAL</xNome></toma>
                <serv><cServ><cTribNac>010101</cTribNac><xDescServ>Consultoria técnica</xDescServ></cServ></serv>
                <valores><vServPrest><vServ>1000.00</vServ></vServPrest><trib><tribMun><pAliq>5.00</pAliq></tribMun></trib></valores>
              </infDPS>
            </DPS>
          </infNFSe>
        </NFSe>"#;

        let parsed = parse_nfse_xml(xml).unwrap();
        assert_eq!(parsed.versao.as_deref(), Some("1.02"));
        assert_eq!(
            parsed.chave,
            "35503082212345678000190000000000000126121234567890"
        );
        assert_eq!(parsed.numero, "42");
        assert_eq!(parsed.c_stat.as_deref(), Some("100"));
        assert_eq!(parsed.valores.v_issqn.as_deref(), Some("50.00"));
        assert_eq!(parsed.valores.v_liq.as_deref(), Some("1000.00"));
        let emit = parsed.emitente.as_ref().unwrap();
        assert_eq!(emit.doc.as_deref(), Some("12345678000190"));
        assert_eq!(emit.uf.as_deref(), Some("SP"));
        let ibs = parsed.ibscbs.as_ref().unwrap();
        assert_eq!(ibs.v_bc.as_deref(), Some("950.00"));
        let tot = ibs.tot_cibs.as_ref().unwrap();
        assert_eq!(tot.v_ibs_tot.as_deref(), Some("0.95"));
        assert_eq!(tot.v_cbs.as_deref(), Some("8.55"));
        let dps = parsed.dps.as_ref().unwrap();
        assert_eq!(dps.tomador_nome.as_deref(), Some("CLIENTE FINAL"));
        assert_eq!(dps.v_serv.as_deref(), Some("1000.00"));
    }

    #[test]
    fn parse_evento_contribuinte_e_municipal() {
        let cancelamento = r#"<evento xmlns="http://www.sped.fazenda.gov.br/nfse" versao="1.02">
          <infEvento Id="EVT35503082212345678000190000000000000126121234567890101101001">
            <verAplic>sefin-1.02</verAplic>
            <ambGer>2</ambGer>
            <nSeqEvento>1</nSeqEvento>
            <dhProc>2026-12-21T11:00:05-03:00</dhProc>
            <nDFSe>9002</nDFSe>
            <pedRegEvento versao="1.02">
              <infPedReg Id="PRE35503082212345678000190000000000000126121234567890101101">
                <tpAmb>2</tpAmb>
                <dhEvento>2026-12-21T11:00:00-03:00</dhEvento>
                <CNPJAutor>12345678000190</CNPJAutor>
                <chNFSe>35503082212345678000190000000000000126121234567890</chNFSe>
                <e101101>
                  <xDesc>Cancelamento de NFS-e</xDesc>
                  <cMotivo>2</cMotivo>
                  <xMotivo>Serviço não prestado</xMotivo>
                </e101101>
              </infPedReg>
            </pedRegEvento>
          </infEvento>
        </evento>"#;

        let ev = parse_evento_xml(cancelamento).unwrap();
        assert_eq!(ev.codigo_evento.as_deref(), Some("101101"));
        assert_eq!(ev.n_seq_evento, Some(1));
        assert_eq!(ev.c_motivo.as_deref(), Some("2"));
        assert_eq!(ev.x_motivo.as_deref(), Some("Serviço não prestado"));

        let municipal = r#"<evento xmlns="http://www.sped.fazenda.gov.br/nfse" versao="1.02">
          <infEvento Id="EVT35503082212345678000190000000000000126121234567890105104001">
            <verAplic>sefin-1.02</verAplic>
            <ambGer>2</ambGer>
            <nSeqEvento>1</nSeqEvento>
            <dhProc>2026-12-22T09:00:00-03:00</dhProc>
            <nDFSe>9003</nDFSe>
            <pedRegEvento versao="1.02">
              <infPedReg Id="PRE35503082212345678000190000000000000126121234567890105104">
                <tpAmb>2</tpAmb>
                <dhEvento>2026-12-22T08:59:00-03:00</dhEvento>
                <CPFAutor>12345678909</CPFAutor>
                <chNFSe>35503082212345678000190000000000000126121234567890</chNFSe>
                <e105104>
                  <xDesc>Cancelamento de NFS-e Deferido por Análise Fiscal</xDesc>
                  <CPFAgTrib>98765432100</CPFAgTrib>
                  <nProcAdm>PROC-2026-001</nProcAdm>
                  <cMotivo>1</cMotivo>
                  <xMotivo>Deferido após análise da fiscalização municipal</xMotivo>
                </e105104>
              </infPedReg>
            </pedRegEvento>
          </infEvento>
        </evento>"#;

        let ev_mun = parse_evento_xml(municipal).unwrap();
        assert_eq!(ev_mun.codigo_evento.as_deref(), Some("105104"));
        assert_eq!(ev_mun.cpf_ag_trib.as_deref(), Some("98765432100"));
        assert_eq!(ev_mun.n_proc_adm.as_deref(), Some("PROC-2026-001"));
    }

    #[test]
    fn texto_com_entidade_e_cdata_sai_inteiro() {
        let xml = "<NFSe><infNFSe Id=\"NFS1\"><xTribNac>Pesquisa &amp; desenvolvimento</xTribNac>\
            <emit><xNome>Silva &#38; Filhos <![CDATA[<ME>]]></xNome></emit></infNFSe></NFSe>";
        let nfse = parse_nfse_xml(xml).unwrap();
        assert_eq!(
            nfse.x_trib_nac.as_deref(),
            Some("Pesquisa & desenvolvimento")
        );
        let emitente = nfse.emitente.unwrap();
        assert_eq!(emitente.x_nome.as_deref(), Some("Silva & Filhos <ME>"));

        let xml = "<evento><infEvento Id=\"EVT1\"><pedRegEvento><infPedReg><e101101>\
            <xMotivo>Erro &lt;grave&gt; no valor</xMotivo></e101101></infPedReg></pedRegEvento>\
            </infEvento></evento>";
        let evento = parse_evento_xml(xml).unwrap();
        assert_eq!(evento.x_motivo.as_deref(), Some("Erro <grave> no valor"));
        assert!(parse_nfse_xml("<NFSe><infNFSe><nNFSe>&x;</nNFSe></infNFSe></NFSe>").is_err());
    }

    #[test]
    fn parse_rejeita_xml_sem_elemento_esperado() {
        assert!(parse_nfse_xml("<outro/>").is_err());
        assert!(parse_evento_xml("<outro/>").is_err());
        assert!(parse_nfse_xml("<NFSe><infNFSe>").is_err());
    }
}
