//! Regras do Anexo IV v1.00.05 que dá para conferir sem consultar o Ambiente
//! Nacional.
//!
//! | Onde | Códigos |
//! |------|---------|
//! | [`conferir_nota`] | 1105, 1106, 1112, 1122, 1123, 1125, 1126, 1128, 1129, 1130, 1132, 1147, 1148, 1163 e 1172 |
//! | [`conferir_aliquotas`] | Nenhum: conferência opcional, fora do Anexo IV |
//! | [`conferir_evento`] | 1193 |
//! | [`conferir_substituicao`] | 1142, 1143 e 1170 |
//! | Tipos e geração do XML | 1100, 1107, 1108, 1138, 1168, 1186, 1187 a 1191 |
//!
//! Uma lista vazia não garante a autorização: faltam as regras que dependem do
//! cadastro da concessionária, dos prazos, do certificado e de outros documentos.

use std::fmt;

use fiscal_core::FiscalDateTime;
use fiscal_core::newtypes::Cents;
use fiscal_ibscbs::Tributo;

use crate::calculo::{
    aliquota_aceita, aplicar_aliquota, base_ibscbs, base_issqn, ibs_total, liquido, total_nota,
};
use crate::chave::ChaveAcesso;
use crate::error::Result;
use crate::evento::{DetalheEvento, EventoVia};
use crate::nota::{CategoriaVeiculo, MotivoSubstituicao, NfseVia, Situacao};

/// Regra do Anexo IV que o documento não atende.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Violacao {
    /// Código de erro oficial. `None` quando o leiaute publica a fórmula, mas
    /// nenhum código.
    pub codigo: Option<u16>,
    /// Campo do leiaute.
    pub campo: &'static str,
    /// O que está errado, sem repetir os valores do documento.
    pub mensagem: &'static str,
}

impl fmt::Display for Violacao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.codigo {
            Some(codigo) => write!(f, "{codigo}: {}: {}", self.campo, self.mensagem),
            None => write!(f, "{}: {}", self.campo, self.mensagem),
        }
    }
}

#[derive(Default)]
struct Conferencia(Vec<Violacao>);

impl Conferencia {
    fn exigir(
        &mut self,
        atende: bool,
        codigo: impl Into<Option<u16>>,
        campo: &'static str,
        mensagem: &'static str,
    ) {
        if !atende {
            self.0.push(Violacao {
                codigo: codigo.into(),
                campo,
                mensagem,
            });
        }
    }
}

/// Confere datas, substituição e valores da nota. `agora` é usado para recusar
/// emissão futura.
///
/// **Pendente de confirmação oficial:** os valores são comparados sem
/// tolerância, com meio centavo arredondado para cima.
pub fn conferir_nota(nota: &NfseVia, agora: FiscalDateTime) -> Vec<Violacao> {
    let mut c = Conferencia::default();
    c.exigir(
        nota.dh_emi >= nota.dh_compet,
        1105,
        "dhEmi",
        "a emissão é anterior à competência",
    );
    c.exigir(nota.dh_emi <= agora, 1132, "dhEmi", "a emissão é futura");
    substituicao_na_nota(&mut c, nota);
    c.exigir(
        nota.valores.v_serv.0 != 0 || nota.serv.expl_via.categ_veic == CategoriaVeiculo::Gratuidade,
        1163,
        "vServ",
        "valor zero só é aceito para veículo com gratuidade (categoria 12)",
    );
    valores(&mut c, nota);
    c.0
}

fn substituicao_na_nota(c: &mut Conferencia, nota: &NfseVia) {
    let substituta = nota.c_stat == Situacao::Substituicao;
    let Some(s) = &nota.subst else {
        c.exigir(
            !substituta,
            1148,
            "subst",
            "a nota de substituição precisa identificar a nota substituída",
        );
        return;
    };
    c.exigir(
        substituta,
        1147,
        "subst",
        "só a nota de substituição (cStat 101) pode ter este grupo",
    );
    c.exigir(
        s.ch_substda.cnpj() == nota.fornec.cnpj.as_str()
            && s.ch_substda.trecho() == nota.serv.c_loc_oper,
        1106,
        "chSubstda",
        "a nota substituída precisa ter o mesmo CNPJ e o mesmo trecho",
    );
    c.exigir(
        s.c_motivo != MotivoSubstituicao::Outros || s.x_motivo.is_some(),
        1172,
        "xMotivo",
        "o motivo 99 exige descrição",
    );
}

fn valores(c: &mut Conferencia, nota: &NfseVia) {
    let v = &nota.valores;
    let igual = |informado: Cents, esperado: i128| i128::from(informado.0) == esperado;
    c.exigir(
        igual(v.issqn.v_bc, base_issqn(v)),
        1122,
        "issqn/vBC",
        "deve ser vServ - vDescIncond",
    );
    c.exigir(
        igual(
            v.issqn.v_issqn,
            aplicar_aliquota(v.issqn.v_bc, v.issqn.p_aliq),
        ),
        1112,
        "vISSQN",
        "deve ser vBC x pAliq",
    );
    let Some(i) = &v.ibscbs else { return };
    if let Some(base) = base_ibscbs(v, nota.dh_compet) {
        c.exigir(
            igual(i.v_bc, base),
            1123,
            "ibscbs/vBC",
            "deve ser vServ - vDescIncond - vISSQN e, até 2026, também - vPIS - vCOFINS",
        );
    }
    c.exigir(
        igual(i.v_liq, liquido(v)),
        1125,
        "vLiq",
        "deve ser vServ - vDescIncond - vDescCond - (vISSQN + vPIS + vCOFINS)",
    );
    c.exigir(
        igual(i.v_tot_nf, total_nota(i)),
        1126,
        "vTotNF",
        "deve ser vLiq + vCBS + vIBSTot",
    );
    c.exigir(
        igual(i.v_ibs_tot, ibs_total(i)),
        None,
        "vIBSTot",
        "deve ser vIBSUF + vIBSMun",
    );
    for (informado, aliquota, codigo, campo, mensagem) in [
        (
            i.v_ibs_uf,
            i.p_aliq_efet_uf,
            1128,
            "vIBSUF",
            "deve ser vBC x pAliqEfetUF",
        ),
        (
            i.v_ibs_mun,
            i.p_aliq_efet_mun,
            1129,
            "vIBSMun",
            "deve ser vBC x pAliqEfetMun",
        ),
        (i.v_cbs, i.p_aliq_cbs, 1130, "vCBS", "deve ser vBC x pAliq"),
    ] {
        c.exigir(
            igual(informado, aplicar_aliquota(i.v_bc, aliquota)),
            codigo,
            campo,
            mensagem,
        );
    }
}

/// Confere se as alíquotas do IBS e da CBS são as padrão da data de competência.
///
/// É opcional, e [`conferir_nota`] não a chama: uma alíquota efetiva com redução
/// também aparece aqui como violação. Até 28/02/2027 valem as alíquotas de 2026 e as
/// de 2027; a partir de 01/03/2027, só as de 2027. Uma nota sem o grupo do IBS e da
/// CBS não tem violação.
///
/// # Errors
///
/// [`ViaError::EntradaInvalida`](crate::ViaError::EntradaInvalida) em `dhCompet` se
/// não há alíquota publicada para a data.
pub fn conferir_aliquotas(nota: &NfseVia) -> Result<Vec<Violacao>> {
    let mut c = Conferencia::default();
    let Some(i) = &nota.valores.ibscbs else {
        return Ok(c.0);
    };
    for (tributo, aliquota, campo) in [
        (Tributo::IbsUf, i.p_aliq_efet_uf, "pAliqEfetUF"),
        (Tributo::IbsMun, i.p_aliq_efet_mun, "pAliqEfetMun"),
        (Tributo::Cbs, i.p_aliq_cbs, "gCBS/pAliq"),
    ] {
        c.exigir(
            aliquota_aceita(nota.dh_compet, tributo, aliquota)?,
            None,
            campo,
            "não é a alíquota padrão da data de competência",
        );
    }
    Ok(c.0)
}

/// Confere a data da manifestação do adquirente.
pub fn conferir_evento(evento: &EventoVia) -> Vec<Violacao> {
    let mut c = Conferencia::default();
    let manifestacao = matches!(
        evento.detalhe,
        DetalheEvento::ManifestacaoAceite { .. } | DetalheEvento::ManifestacaoRejeicao { .. }
    );
    c.exigir(
        !manifestacao || evento.dh_evento.year() >= 2026,
        1193,
        "dhEvento",
        "a manifestação não pode ser anterior a 2026",
    );
    c.0
}

/// Confere o conjunto de uma substituição: a nota original, a substituta e o
/// evento de cancelamento por substituição que liga as duas.
///
/// O Anexo IV pede o mesmo "ambiente" nas duas notas (1143) sem dizer qual;
/// aqui é o `tpAmb`.
pub fn conferir_substituicao(
    original: (&NfseVia, &ChaveAcesso),
    substituta: (&NfseVia, &ChaveAcesso),
    evento: &EventoVia,
) -> Vec<Violacao> {
    let mut c = Conferencia::default();
    let ((antiga, chave_antiga), (nova, chave_nova)) = (original, substituta);
    let substituida = nova.subst.as_ref().map(|s| &s.ch_substda);
    c.exigir(
        evento.ch_nfse_via == *chave_antiga && substituida == Some(chave_antiga),
        1170,
        "chSubstda",
        "o evento e a nota substituta precisam indicar a nota original",
    );
    c.exigir(
        matches!(
            &evento.detalhe,
            DetalheEvento::CancelamentoPorSubstituicao { ch_substituta, .. }
                if ch_substituta == chave_nova
        ),
        1142,
        "chSubstituta",
        "o evento precisa indicar a nota substituta",
    );
    for (igual, campo) in [
        (antiga.serv.serie == nova.serv.serie, "serie"),
        (antiga.tp_amb == nova.tp_amb, "tpAmb"),
        (
            antiga.serv.c_praca_emi == nova.serv.c_praca_emi,
            "cPracaEmi",
        ),
        (antiga.serv.c_loc_oper == nova.serv.c_loc_oper, "cLocOper"),
        (antiga.fornec.cnpj == nova.fornec.cnpj, "CNPJ"),
        (antiga.dh_compet == nova.dh_compet, "dhCompet"),
        (
            antiga.serv.expl_via.cod_acesso_ped == nova.serv.expl_via.cod_acesso_ped,
            "codAcessoPed",
        ),
    ] {
        c.exigir(
            igual,
            1143,
            campo,
            "a nota substituta precisa repetir o valor da original",
        );
    }
    c.0
}
