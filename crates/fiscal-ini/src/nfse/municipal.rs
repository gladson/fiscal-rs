//! RPS municipal: [`EmitInput`] e [`CancelInput`].

use fiscal_nfse_mun::{
    CancelInput, ConstrucaoCivil, EmitInput, Emitente, Endereco, IbsCbsMunicipal, Intermediario,
    Rps, Servico, Tomador,
};

use super::{compacto, cpf_cnpj, exige_texto, forma, texto};
use crate::IniError;
use crate::parser::{Documento, Secao, fuso_da_uf};

/// Lê o INI de um RPS municipal.
///
/// O provedor sai do município do prestador (`CodigoMunicipio`); veja o registro do
/// `fiscalbr-nfse-mun`.
///
/// # Errors
///
/// Devolve [`IniError`] para erro de sintaxe, seção ou chave não reconhecida e valor inválido
/// ou ausente.
pub fn parse_nfse_municipal_ini(texto: &str) -> Result<EmitInput, IniError> {
    let doc = Documento::ler(texto)?;
    let dados = ler(&doc)?;
    doc.conferir_uso()?;
    Ok(dados)
}

fn ler(doc: &Documento) -> Result<EmitInput, IniError> {
    let ide = doc.exige_secao("IdentificacaoRps")?;
    let p = doc.exige_secao("Prestador")?;
    let uf = p.exige_texto("UF")?;
    let c_mun = municipio(p)?;
    let emissao = ide.exige_data_hora("DataEmissao", fuso_da_uf(&uf))?;
    let emitente = Emitente {
        cnpj: p.exigir("CNPJ", p.cnpj(forma(p, &["CNPJ", "CNPJCPF"])?)?)?,
        im: compacto(p, &["InscricaoMunicipal", "IM"])?,
        razao_social: exige_texto(p, &["RazaoSocial", "xNome"])?,
        c_mun: p.exigir("CodigoMunicipio", c_mun)?,
        endereco: ler_endereco(p)?,
        uf,
        optante_simples: sim_ou_nao(ide, "OptanteSN")?,
    };
    let rps = Rps {
        numero: ide.exigir("Numero", ide.inteiro("Numero")?)?,
        serie: ide.exige_texto("Serie")?,
        tipo: ide
            .codigo("Tipo", &["1", "2", "3"])?
            .map_or(1, |t| t.as_bytes()[0] - b'0'),
        data_emissao: emissao.format_seconds(),
        competencia: ide.data("Competencia")?,
        tomador: ler_tomador(doc)?,
        servico: ler_servico(doc)?,
        natureza_operacao: ide.texto("NaturezaOperacao"),
        regime_especial_tributacao: texto(p, &["Regime", "RegimeEspecialTributacao"])?,
        incentivador_cultural: sim_ou_nao(ide, "IncentivadorCultural")?,
        intermediario: ler_intermediario(doc)?,
        outras_informacoes: ide.texto("OutrasInformacoes"),
    };
    Ok(EmitInput { emitente, rps })
}

/// `1` é sim. `2`, usado pela ABRASF, e `0` são não.
fn sim_ou_nao(s: &Secao, chave: &str) -> Result<bool, IniError> {
    s.ler(chave, |v| match v {
        "1" | "S" | "s" => Ok(true),
        "0" | "2" | "N" | "n" => Ok(false),
        _ => Err("valor deve ser 1 (sim) ou 2 (não)"),
    })
    .map(Option::unwrap_or_default)
}

fn municipio(s: &Secao) -> Result<Option<String>, IniError> {
    let nome = forma(s, &["CodigoMunicipio", "cMun"])?;
    codigo_ibge(s, nome)
}

fn codigo_ibge(s: &Secao, nome: &str) -> Result<Option<String>, IniError> {
    s.ler(nome, |v| {
        if v.len() == 7 && v.bytes().all(|b| b.is_ascii_digit()) {
            Ok(v.to_owned())
        } else {
            Err("código IBGE do município deve ter 7 dígitos")
        }
    })
}

/// O endereço é opcional, mas não pode vir pela metade.
fn ler_endereco(s: &Secao) -> Result<Option<Endereco>, IniError> {
    let logradouro = forma(s, &["Endereco", "xLgr"])?;
    let numero = forma(s, &["Numero", "nro"])?;
    let complemento = forma(s, &["Complemento", "xCpl"])?;
    let bairro = forma(s, &["Bairro", "xBairro"])?;
    let partes = [logradouro, numero, complemento, bairro, "CEP"];
    if partes.iter().all(|c| s.chave(c).is_none()) {
        return Ok(None);
    }
    Ok(Some(Endereco {
        logradouro: s.exige_texto(logradouro)?,
        numero: s.exige_texto(numero)?,
        complemento: s.texto(complemento),
        bairro: s.exige_texto(bairro)?,
        c_mun: s.exigir("CodigoMunicipio", municipio(s)?)?,
        uf: s.exige_texto("UF")?,
        cep: s.exigir("CEP", s.compacto("CEP"))?,
    }))
}

fn ler_tomador(doc: &Documento) -> Result<Tomador, IniError> {
    let Some(s) = doc.secao("Tomador") else {
        return Ok(Tomador::default());
    };
    Ok(Tomador {
        doc: cpf_cnpj(s)?,
        razao_social: texto(s, &["RazaoSocial", "xNome"])?,
        email: s.texto("Email"),
        endereco: ler_endereco(s)?,
        im: compacto(s, &["InscricaoMunicipal", "IM"])?,
    })
}

fn ler_intermediario(doc: &Documento) -> Result<Option<Intermediario>, IniError> {
    let Some(s) = doc.secao("Intermediario").filter(|s| !s.vazia()) else {
        return Ok(None);
    };
    Ok(Some(Intermediario {
        doc: s.exigir("CNPJCPF", cpf_cnpj(s)?)?,
        razao_social: texto(s, &["RazaoSocial", "xNome"])?,
        im: compacto(s, &["InscricaoMunicipal", "IM"])?,
        c_mun: municipio(s)?,
        iss_retido: sim_ou_nao(s, "ISSRetido")?,
    }))
}

fn ler_servico(doc: &Documento) -> Result<Servico, IniError> {
    let s = doc.exige_secao("Servico")?;
    let v = doc.exige_secao("Valores")?;
    let centavos = |chave| Ok::<_, IniError>(v.centavos(chave)?.map_or(0, |c| c.0));
    let ibscbs = ler_ibscbs(doc)?;
    let construcao_civil = doc
        .secao("ConstrucaoCivil")
        .filter(|s| !s.vazia())
        .map(|s| {
            Ok::<_, IniError>(ConstrucaoCivil {
                codigo_obra: texto(s, &["CodigoObra", "cObra"])?,
                art: s.texto("Art"),
                cib: s.texto("cCIB"),
            })
        })
        .transpose()?;
    Ok(Servico {
        valor_centavos: v.exige_centavos("ValorServicos")?.0,
        valor_deducoes_centavos: centavos("ValorDeducoes")?,
        aliquota_iss: v.ler("Aliquota", |a| {
            let casas = crate::parser::decimal(a, 2, 2)?;
            match crate::parser::escalado(a, 2)? {
                0..=10_000 => Ok(casas),
                _ => Err("alíquota deve ser um percentual de 0 a 100".to_owned()),
            }
        })?,
        iss_retido: sim_ou_nao(v, "ISSRetido")?,
        item_lista_servico: exige_texto(s, &["ItemListaServico", "cTribNac"])?,
        cod_tributacao_municipio: texto(s, &["CodigoTributacaoMunicipio", "cTribMun"])?,
        cnae: s.compacto("CodigoCnae"),
        discriminacao: exige_texto(s, &["Discriminacao", "xDescServ"])?,
        c_mun_prestacao: municipio(s)?,
        valor_pis_centavos: centavos("ValorPis")?,
        valor_cofins_centavos: centavos("ValorCofins")?,
        valor_inss_centavos: centavos("ValorInss")?,
        valor_ir_centavos: centavos("ValorIr")?,
        valor_csll_centavos: centavos("ValorCsll")?,
        outras_retencoes_centavos: centavos("OutrasRetencoes")?,
        desconto_incondicionado_centavos: centavos("DescontoIncondicionado")?,
        desconto_condicionado_centavos: centavos("DescontoCondicionado")?,
        exigibilidade_iss: s
            .codigo("ExigibilidadeISS", &["1", "2", "3", "4", "5", "6", "7"])?
            .map(|e| e.as_bytes()[0] - b'0'),
        responsavel_retencao: s
            .codigo("ResponsavelRetencao", &["1", "2"])?
            .map(|r| r.as_bytes()[0] - b'0'),
        municipio_incidencia: codigo_ibge(s, "MunicipioIncidencia")?,
        numero_processo: s.texto("NumeroProcesso"),
        construcao_civil,
        nbs: compacto(s, &["CodigoNBS", "cNBS"])?,
        // O lote de São Paulo lê estes dois do serviço; a ABRASF, do grupo IBSCBS.
        c_class_trib: ibscbs.as_ref().and_then(|g| g.c_class_trib.clone()),
        c_ind_op: ibscbs.as_ref().and_then(|g| g.c_ind_op.clone()),
        ibscbs,
    })
}

fn ler_ibscbs(doc: &Documento) -> Result<Option<IbsCbsMunicipal>, IniError> {
    let dps = doc.secao("IBSCBSDPS").filter(|s| !s.vazia());
    let grupo = doc.secao("gIBSCBS").filter(|s| !s.vazia());
    if dps.is_none() && grupo.is_none() {
        return Ok(None);
    }
    let da_dps = |chave| dps.and_then(|s| s.texto(chave));
    let do_grupo = |chave| grupo.and_then(|s| s.texto(chave));
    Ok(Some(IbsCbsMunicipal {
        fin_nfse: da_dps("finNFSe"),
        ind_final: da_dps("indFinal"),
        c_ind_op: da_dps("cIndOp"),
        ind_dest: da_dps("indDest"),
        cst: do_grupo("CST"),
        c_class_trib: do_grupo("cClassTrib"),
    }))
}

pub(super) fn ler_cancelamento(s: &Secao) -> Result<(CancelInput, Option<String>), IniError> {
    let dados = CancelInput {
        numero_nfse: s.exige_texto("NumeroNFSe")?,
        codigo_verificacao: s.texto("CodVerificacao"),
        motivo: s.exige_texto("MotCancelamento")?,
        codigo_motivo: s.texto("CodCancelamento"),
    };
    Ok((dados, codigo_ibge(s, "CodMunicipio")?))
}
