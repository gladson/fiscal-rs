use fiscal_core::FiscalDateTime;
use fiscal_core::newtypes::{Cents, Rate};
use fiscal_core::xml_utils::escape_xml_text;

use crate::chave::ChaveAcesso;
use crate::error::{Result, ViaError};
use crate::nota::{ExploracaoVia, IbsCbs, NfseVia, PisCofins, Quilometro, Servico, Valores};

const NAMESPACE: &str = "http://www.sped.fazenda.gov.br/nfsevia";
const VERSAO: &str = "1.01";
const C_TRIB_NAC: &str = "220101";
const C_NBS: &str = "106042100";
const CST_IBSCBS: &str = "000";
const C_CLASS_TRIB: &str = "000002";
const C_IND_OP: &str = "080101";

/// Gera o XML da nota, sem assinatura, na ordem do XSD 1.01.
///
/// Confere o formato de cada campo e se a chave pertence à nota. Não calcula
/// nem confere os valores dos tributos.
pub fn build_nfse_via_xml(nota: &NfseVia, chave: &ChaveAcesso) -> Result<String> {
    conferir_chave(nota, chave)?;
    documento("NFSeVia", "infNFSeVia", &chave.id_nfse_via(), |x| {
        x.campo("tpAmb", nota.tp_amb.codigo());
        x.texto("verAplic", &nota.ver_aplic, 1, 20)?;
        x.campo("cStat", nota.c_stat.codigo());
        x.data("dhEmi", nota.dh_emi)?;
        x.data("dhCompet", nota.dh_compet)?;
        if let Some(s) = &nota.subst {
            x.grupo("subst", |x| {
                x.campo("chSubstda", s.ch_substda.as_str());
                x.campo("cMotivo", s.c_motivo.codigo());
                x.opcional(&s.x_motivo, |x, v| x.texto("xMotivo", v, 15, 255))
            })?;
        }
        x.grupo("fornec", |x| {
            x.campo("CNPJ", nota.fornec.cnpj.as_str());
            x.opcional(&nota.fornec.x_nome, |x, v| x.texto("xNome", v, 1, 150))?;
            x.sete_digitos("cMun", &nota.fornec.c_mun)
        })?;
        x.grupo("serv", |x| servico(x, &nota.serv))?;
        x.grupo("valores", |x| valores(x, &nota.valores))
    })
}

/// A chave precisa ter sido gerada a partir dos campos desta nota.
fn conferir_chave(nota: &NfseVia, chave: &ChaveAcesso) -> Result<()> {
    let digito = |s: &str| s.bytes().fold(0, |n, c| n * 10 + u32::from(c - b'0'));
    let amb_ger = chave.amb_ger().as_bytes()[0] - b'0';
    let esperada = nota
        .componentes_chave(amb_ger, digito(chave.codigo_numerico()))?
        .gerar()?;
    if esperada != *chave {
        return Err(ViaError::entrada(
            "chave de acesso",
            "não corresponde ao trecho, CNPJ, número, série ou mês de emissão da nota",
        ));
    }
    Ok(())
}

fn servico(x: &mut Escritor, s: &Servico) -> Result<()> {
    x.sete_digitos("cLocOper", &s.c_loc_oper)?;
    x.texto("xLocOper", &s.x_loc_oper, 1, 150)?;
    x.sete_digitos("cPracaEmi", &s.c_praca_emi)?;
    x.texto("xPracaEmi", &s.x_praca_emi, 1, 150)?;
    x.quilometro("kmPracaEmi", s.km_praca_emi)?;
    x.sete_digitos("cLocEmi", &s.c_loc_emi)?;
    x.texto("xLocEmi", &s.x_loc_emi, 1, 150)?;
    x.campo("nNFSeVia", &format!("{:013}", s.n_nfse_via));
    x.campo("serie", &s.serie);
    x.campo("cTribNac", C_TRIB_NAC);
    x.campo("cNBS", C_NBS);
    x.grupo("explVia", |x| exploracao(x, &s.expl_via))
}

fn exploracao(x: &mut Escritor, e: &ExploracaoVia) -> Result<()> {
    x.campo("categVeic", e.categ_veic.codigo());
    if e.sentido > 359 {
        return Err(ViaError::entrada("sentido", "esperado de 0 a 359"));
    }
    x.campo("sentido", &e.sentido.to_string());
    x.texto("placa", &e.placa, 1, 10)?;
    let maiusculas = |c: u8| c.is_ascii_digit() || c.is_ascii_uppercase();
    x.codigo("codAcessoPed", &e.cod_acesso_ped, 17, maiusculas)?;
    x.campo("modPassagem", e.mod_passagem.codigo());
    x.codigo("codContrato", &e.cod_contrato, 4, |c| {
        c.is_ascii_alphanumeric()
    })?;
    x.opcional(&e.x_inf_comp, |x, v| x.texto_livre("xInfComp", v, 2000))
}

fn valores(x: &mut Escritor, v: &Valores) -> Result<()> {
    x.dinheiro("vServ", v.v_serv)?;
    x.campo("modPagamento", v.mod_pagamento.codigo());
    if v.v_desc_incond.is_some() || v.v_desc_cond.is_some() {
        x.grupo("vDescCondIncond", |x| {
            x.opcional(&v.v_desc_incond, |x, v| x.dinheiro("vDescIncond", *v))?;
            x.opcional(&v.v_desc_cond, |x, v| x.dinheiro("vDescCond", *v))
        })?;
    }
    x.grupo("trib", |x| {
        x.grupo("issqn", |x| {
            x.dinheiro("vBC", v.issqn.v_bc)?;
            x.aliquota("pAliq", v.issqn.p_aliq)?;
            x.dinheiro("vISSQN", v.issqn.v_issqn)
        })?;
        x.opcional(&v.piscofins, |x, p| {
            x.grupo("tribFed", |x| x.grupo("piscofins", |x| piscofins(x, p)))
        })?;
        x.opcional(&v.ibscbs, |x, i| x.grupo("ibscbs", |x| ibscbs(x, i)))
    })
}

fn piscofins(x: &mut Escritor, p: &PisCofins) -> Result<()> {
    x.campo("CST", p.cst.codigo());
    x.opcional(&p.v_bc_pis_cofins, |x, v| x.dinheiro("vBCPisCofins", *v))?;
    x.opcional(&p.p_aliq_pis, |x, v| x.aliquota("pAliqPis", *v))?;
    x.opcional(&p.p_aliq_cofins, |x, v| x.aliquota("pAliqCofins", *v))?;
    x.opcional(&p.v_pis, |x, v| x.dinheiro("vPis", *v))?;
    x.opcional(&p.v_cofins, |x, v| x.dinheiro("vCofins", *v))
}

fn ibscbs(x: &mut Escritor, i: &IbsCbs) -> Result<()> {
    x.campo("CST", CST_IBSCBS);
    x.campo("cClassTrib", C_CLASS_TRIB);
    x.campo("cIndOp", C_IND_OP);
    x.dinheiro("vBC", i.v_bc)?;
    x.dinheiro("vLiq", i.v_liq)?;
    x.dinheiro("vTotNF", i.v_tot_nf)?;
    x.grupo("gIBS", |x| {
        x.dinheiro("vIBSTot", i.v_ibs_tot)?;
        x.grupo("uf", |x| {
            x.aliquota("pAliqEfetUF", i.p_aliq_efet_uf)?;
            x.dinheiro("vIBSUF", i.v_ibs_uf)
        })?;
        x.grupo("mun", |x| {
            x.aliquota("pAliqEfetMun", i.p_aliq_efet_mun)?;
            x.dinheiro("vIBSMun", i.v_ibs_mun)
        })
    })?;
    x.grupo("gCBS", |x| {
        x.aliquota("pAliq", i.p_aliq_cbs)?;
        x.dinheiro("vCBS", i.v_cbs)
    })
}

/// Monta `<raiz versao><info id>…</info></raiz>`.
pub(crate) fn documento(
    raiz: &str,
    info: &str,
    id: &str,
    conteudo: impl FnOnce(&mut Escritor) -> Result<()>,
) -> Result<String> {
    let mut x = Escritor(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><{raiz} xmlns="{NAMESPACE}" versao="{VERSAO}"><{info} id="{id}">"#
    ));
    conteudo(&mut x)?;
    Ok(format!("{}</{info}></{raiz}>", x.0))
}

/// Escreve os campos já no formato canônico do XML, para que o texto gerado
/// seja o mesmo que a assinatura resume.
pub(crate) struct Escritor(String);

impl Escritor {
    pub(crate) fn campo(&mut self, nome: &str, valor: &str) {
        self.0
            .push_str(&format!("<{nome}>{}</{nome}>", escape_xml_text(valor)));
    }

    pub(crate) fn grupo(
        &mut self,
        nome: &str,
        conteudo: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        self.0.push_str(&format!("<{nome}>"));
        conteudo(self)?;
        self.0.push_str(&format!("</{nome}>"));
        Ok(())
    }

    pub(crate) fn opcional<T>(
        &mut self,
        valor: &Option<T>,
        escrever: impl FnOnce(&mut Self, &T) -> Result<()>,
    ) -> Result<()> {
        valor.as_ref().map_or(Ok(()), |v| escrever(self, v))
    }

    /// Texto do tipo `TSString`: Latin-1, sem espaço no início nem no fim.
    pub(crate) fn texto(
        &mut self,
        nome: &'static str,
        valor: &str,
        minimo: usize,
        maximo: usize,
    ) -> Result<()> {
        if !(minimo..=maximo).contains(&valor.chars().count()) {
            return Err(ViaError::entrada(
                nome,
                format!("esperados de {minimo} a {maximo} caracteres"),
            ));
        }
        if valor.starts_with(' ') || valor.ends_with(' ') {
            return Err(ViaError::entrada(
                nome,
                "não pode começar nem terminar com espaço",
            ));
        }
        if !valor.chars().all(|c| (' '..='ÿ').contains(&c)) {
            return Err(ViaError::entrada(
                nome,
                "há caractere fora do conjunto Latin-1 aceito pelo leiaute",
            ));
        }
        self.campo(nome, valor);
        Ok(())
    }

    /// Texto que aceita quebras de linha.
    fn texto_livre(&mut self, nome: &'static str, valor: &str, maximo: usize) -> Result<()> {
        if !(1..=maximo).contains(&valor.chars().count()) {
            return Err(ViaError::entrada(
                nome,
                format!("esperados de 1 a {maximo} caracteres"),
            ));
        }
        let proibido = |c: char| {
            (c < ' ' && !matches!(c, '\t' | '\n' | '\r')) || matches!(c, '\u{FFFE}' | '\u{FFFF}')
        };
        if valor.chars().any(proibido) {
            return Err(ViaError::entrada(nome, "há caractere não permitido em XML"));
        }
        self.campo(nome, valor);
        Ok(())
    }

    fn codigo(
        &mut self,
        nome: &'static str,
        valor: &str,
        tamanho: usize,
        aceito: impl Fn(u8) -> bool,
    ) -> Result<()> {
        if valor.len() != tamanho || !valor.bytes().all(aceito) {
            return Err(ViaError::entrada(
                nome,
                format!("esperados {tamanho} caracteres no formato do leiaute"),
            ));
        }
        self.campo(nome, valor);
        Ok(())
    }

    fn sete_digitos(&mut self, nome: &'static str, valor: &str) -> Result<()> {
        self.codigo(nome, valor, 7, |c| c.is_ascii_digit())
    }

    /// Data e hora com segundos. O leiaute só aceita anos de 2000 a 2099 e fusos em
    /// horas inteiras, de -11:00 a +12:00.
    pub(crate) fn data(&mut self, nome: &'static str, valor: FiscalDateTime) -> Result<()> {
        // O XSD não aceita a forma `Z` para UTC.
        let texto = valor.format_seconds().replace('Z', "+00:00");
        let fuso = valor.offset().seconds();
        if !(2000..=2099).contains(&valor.year())
            || fuso % 3600 != 0
            || !(-11..=12).contains(&(fuso / 3600))
        {
            return Err(ViaError::entrada(
                nome,
                "esperados ano de 2000 a 2099 e fuso em horas inteiras, de -11:00 a +12:00",
            ));
        }
        self.campo(nome, &texto);
        Ok(())
    }

    fn dinheiro(&mut self, nome: &'static str, valor: Cents) -> Result<()> {
        self.decimal(nome, valor.0, 15, 2)
    }

    fn aliquota(&mut self, nome: &'static str, valor: Rate) -> Result<()> {
        self.decimal(nome, valor.0, 2, 2)
    }

    fn quilometro(&mut self, nome: &'static str, valor: Quilometro) -> Result<()> {
        // Um valor que não cabe em i64 também não cabe no leiaute.
        self.decimal(nome, i64::try_from(valor.0).unwrap_or(-1), 7, 6)
    }

    /// Número decimal escrito a partir de inteiros, sem ponto flutuante.
    fn decimal(&mut self, nome: &'static str, valor: i64, inteiros: u32, casas: u32) -> Result<()> {
        if valor < 0 || valor >= 10_i64.pow(inteiros + casas) {
            return Err(ViaError::entrada(
                nome,
                format!("esperado valor não negativo com até {inteiros} dígitos inteiros"),
            ));
        }
        let escala = 10_i64.pow(casas);
        let largura = casas as usize;
        self.campo(
            nome,
            &format!("{}.{:0largura$}", valor / escala, valor % escala),
        );
        Ok(())
    }
}
