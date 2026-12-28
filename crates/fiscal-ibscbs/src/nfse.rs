//! Prévia e conferência do IBS e da CBS da NFS-e nacional, leiaute 1.02.
//!
//! Na NFS-e nacional, a DPS leva só a classificação. Quem calcula é o Sistema
//! Nacional, que devolve os valores no grupo `IBSCBS` da NFS-e.
//!
//! - [`conferir_dps`]: classificação e grupos da DPS, antes do envio.
//! - [`prever`]: o grupo `IBSCBS` que a NFS-e deve trazer.
//! - [`conferir_nfse`]: compara o grupo que voltou com as fórmulas oficiais.
//!
//! As regras são as do Anexo I v1.02, de 10/12/2026, da produção restrita. O módulo
//! não lê nem gera XML e não depende do `fiscalbr-nfse`: quem chama preenche
//! [`Operacao`] e [`IbsCbs`].
//!
//! # Tolerância
//!
//! Nos valores que o anexo compara com a calculadora oficial, R$ 0,01 de diferença é
//! aceito e R$ 0,02, não. A base (E1530) e o total da nota (E1555) devem ser exatos,
//! porque o anexo não dá tolerância para eles.
//!
//! # Pontos sem confirmação oficial
//!
//! - **PIS e COFINS na base.** O anexo os desconta só até 31/12/2026, embora os dois
//!   continuem até 28/02/2027 e a LC 214/2025 (art. 12, § 2º) os exclua até 2032. O
//!   módulo segue o anexo.
//! - **Total da nota.** O anexo soma o IBS e a CBS desde 01/01/2027, dois meses antes
//!   da cobrança. O módulo segue o anexo.
//! - **Duas casas na alíquota efetiva.** O campo só tem duas: 0,05% com redução de 70%
//!   dá 0,015%, que não cabe. A prévia calcula com quatro casas e arredonda só o campo.
//!   A conferência aceita a alíquota arredondada para cima ou para baixo e o valor
//!   calculado com ela ou com a de quatro casas.
//! - **Diferimento.** O leiaute diz que `vIBSUF` é a base vezes a alíquota, sem
//!   desconto, mas a regra manda comparar com a calculadora, que usa os campos da NF-e,
//!   nos quais o diferimento é descontado. A prévia desconta; a conferência aceita os
//!   dois.
//! - **Alíquotas de 2026 em janeiro e fevereiro de 2027.** São aceitas, como na NF-e. O
//!   anexo não fala delas.
//! - **Falta do `gIBSCBS` na DPS.** O Anexo I v1.02 só publica código para o grupo
//!   indevido (E0961). A falta sai como [`GRUPO_AUSENTE`], sem código de rejeição.
//!
//! # O que não é conferido
//!
//! - Compra governamental e crédito presumido. Não use o módulo em uma nota com
//!   `tpEnteGov` ou `cCredPres`.
//! - A alíquota nominal dos códigos com alíquota uniforme ou fixa e as alíquotas da
//!   tributação regular.
//! - A origem dos ajustes da base, a localidade de incidência, o ISSQN, o `vLiq` e as
//!   demais regras da DPS.

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::{Cents, Rate4};

use crate::calculo::{Item, Parametros, TributoCalculado, centavos};
use crate::classificacao::{
    CClassTrib, Documento, Grupo, Regra, TipoAliquota, classificar as buscar_classe,
};
use crate::conferencia::{Codigo, Divergencia, TOLERANCIA, diferenca, parcela};
use crate::erro::{Erro, Result, Tributo};
use crate::vigencia::{Aliquotas, aliquota_aceita};

/// Identificador **deste crate, não oficial**, da falta do `gIBSCBS` na DPS quando o CST
/// tem tributação.
///
/// É uma regra derivada: o Anexo I v1.02 proíbe o grupo quando o `ind_gIBSCBS` é zero
/// (E0961), e a NT 009 v1.02 (item 2.16) diz que a obrigatoriedade dele depende do mesmo
/// indicador. Nenhum dos dois publica um código para a falta, então a
/// [`Divergencia::rejeicao`] é `None`.
pub const GRUPO_AUSENTE: &str = "fiscalbr:gIBSCBS-ausente";

/// Um valor para cada tributo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PorTributo<T> {
    /// IBS da unidade federada.
    pub ibs_uf: T,
    /// IBS do município.
    pub ibs_mun: T,
    /// CBS.
    pub cbs: T,
}

/// Campos da DPS e da NFS-e que entram nas contas do IBS e da CBS.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Operacao {
    /// `dCompet`.
    pub competencia: FiscalDate,
    /// Se o prestador é optante do Simples Nacional. Até 2026, os grupos do IBS e da
    /// CBS não são obrigatórios para ele.
    pub simples_nacional: bool,
    /// `cTribNac`, só com dígitos. Os que começam por `9903` são de locação de imóveis
    /// e não somam o ajuste de comércio exterior.
    pub c_trib_nac: String,
    /// `vServ`.
    pub v_serv: Cents,
    /// `vDescIncond`.
    pub v_desc_incond: Cents,
    /// `vCalcAjusteBCIBSCBS` ou, na locação de imóveis, `vCalcAjusteBCLocImoveis`.
    pub v_calc_ajuste: Cents,
    /// `vAjusteBCIBSCBSComExt`, que pode ser negativo.
    pub v_ajuste_com_ext: Cents,
    /// `vISSQN` da NFS-e.
    pub v_issqn: Cents,
    /// `vPis`.
    pub v_pis: Cents,
    /// `vCofins`.
    pub v_cofins: Cents,
    /// `vLiq` da NFS-e.
    pub v_liq: Cents,
    /// `CST` do IBS e da CBS.
    pub cst: String,
    /// `cClassTrib`.
    pub c_class_trib: String,
    /// `gIBSCBS` da DPS.
    pub g_ibs_cbs: Option<GrupoDps>,
}

/// Grupo `gIBSCBS` da DPS.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GrupoDps {
    /// `gTribRegular`.
    pub regular: Option<ClassificacaoRegular>,
    /// `gDif`: percentual diferido de cada tributo.
    pub diferimento: Option<PorTributo<Rate4>>,
}

/// Grupo `gTribRegular` da DPS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassificacaoRegular {
    /// `CSTReg`.
    pub cst: String,
    /// `cClassTribReg`.
    pub c_class_trib: String,
}

/// Grupo `IBSCBS` da NFS-e.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IbsCbs {
    /// `valores`.
    pub valores: Option<Valores>,
    /// `totCIBS/vTotNF`.
    pub v_tot_nf: Cents,
    /// `totCIBS/gIBS`.
    pub g_ibs: Option<TotalIbs>,
    /// `totCIBS/gCBS`.
    pub g_cbs: Option<Total>,
    /// `totCIBS/gTribRegular`.
    pub g_trib_regular: Option<PorTributo<ValorRegular>>,
}

/// Grupo `valores`: a base e as alíquotas.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Valores {
    /// `vBC`.
    pub v_bc: Option<Cents>,
    /// Grupos `uf`, `mun` e `fed`.
    pub aliquotas: PorTributo<Aliquota>,
}

/// Alíquotas de um tributo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Aliquota {
    /// `pIBSUF`, `pIBSMun` ou `pCBS`.
    pub nominal: Rate4,
    /// `pRedAliqUF`, `pRedAliqMun` ou `pRedAliqCBS`.
    pub reducao: Option<Rate4>,
    /// `pAliqEfetUF`, `pAliqEfetMun` ou `pAliqEfetCBS`.
    pub efetiva: Rate4,
}

/// Grupo `gIBS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TotalIbs {
    /// `vIBSTot`.
    pub v_ibs_tot: Cents,
    /// `gIBSUFTot`.
    pub uf: Total,
    /// `gIBSMunTot`.
    pub mun: Total,
}

/// Total de um tributo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Total {
    /// `vDifUF`, `vDifMun` ou `vDifCBS`.
    pub v_dif: Option<Cents>,
    /// `vIBSUF`, `vIBSMun` ou `vCBS`.
    pub valor: Cents,
}

/// Alíquota e valor de um tributo em `gTribRegular`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ValorRegular {
    /// `pAliqEfeRegIBSUF`, `pAliqEfeRegIBSMun` ou `pAliqEfeRegCBS`.
    pub aliquota: Rate4,
    /// `vTribRegIBSUF`, `vTribRegIBSMun` ou `vTribRegCBS`.
    pub valor: Cents,
}

impl Operacao {
    /// Operação sem descontos, ajustes, ISSQN, PIS nem COFINS, com `vLiq` igual a
    /// `vServ` e sem `gIBSCBS`. O resto é preenchido nos campos.
    pub fn new(
        competencia: FiscalDate,
        v_serv: Cents,
        cst: impl Into<String>,
        c_class_trib: impl Into<String>,
    ) -> Self {
        Self {
            competencia,
            simples_nacional: false,
            c_trib_nac: String::new(),
            v_serv,
            v_desc_incond: Cents(0),
            v_calc_ajuste: Cents(0),
            v_ajuste_com_ext: Cents(0),
            v_issqn: Cents(0),
            v_pis: Cents(0),
            v_cofins: Cents(0),
            v_liq: v_serv,
            cst: cst.into(),
            c_class_trib: c_class_trib.into(),
            g_ibs_cbs: None,
        }
    }

    /// `vBC` do IBS e da CBS, pela fórmula da regra E1530.
    ///
    /// O PIS e a COFINS só são descontados em 2026. O anexo não traz fórmula para antes
    /// de 2026 nem para depois de 2032.
    pub fn base(&self) -> Result<Cents> {
        let ano = self.competencia.year();
        if !(2026..=2032).contains(&ano) {
            return Err(Erro::BaseSemFormula(self.competencia));
        }
        let v = |c: Cents| i128::from(c.0);
        let mut base =
            v(self.v_serv) - v(self.v_desc_incond) - v(self.v_calc_ajuste) - v(self.v_issqn);
        if !self.c_trib_nac.starts_with("9903") {
            base += v(self.v_ajuste_com_ext);
        }
        if ano == 2026 {
            base -= v(self.v_pis) + v(self.v_cofins);
        }
        if base < 0 {
            return Err(Erro::BaseNegativa);
        }
        centavos("a base de cálculo", base)
    }

    /// `vTotNF`, pela fórmula da regra E1555.
    fn total(&self, v_ibs_tot: Cents, v_cbs: Cents) -> i128 {
        let tributos = if self.competencia.year() >= 2027 {
            i128::from(v_ibs_tot.0) + i128::from(v_cbs.0)
        } else {
            0
        };
        i128::from(self.v_liq.0) + tributos
    }

    /// Se a falta dos grupos é aceita.
    fn dispensada(&self) -> bool {
        self.simples_nacional && self.competencia.year() <= 2026
    }

    fn diferimento(&self) -> Option<PorTributo<Rate4>> {
        self.g_ibs_cbs.as_ref()?.diferimento
    }
}

/// Calcula o grupo `IBSCBS` que a NFS-e deve trazer. Devolve `None` quando o CST não
/// tem tributação a declarar.
///
/// `aliquotas` são as nominais da operação: [`Aliquotas::vigentes`] ou, nos códigos com
/// alíquota uniforme ou fixa, as do setor. A redução vem da tabela de cClassTrib, e o
/// diferimento, da DPS.
///
/// A tributação regular ainda não tem prévia e devolve [`Erro::PreviaIndisponivel`].
///
/// ```
/// use fiscal_core::{FiscalDate, newtypes::Cents};
/// use fiscal_ibscbs::{Aliquotas, nfse::{GrupoDps, Operacao, prever}};
///
/// let data = FiscalDate::new(2027, 3, 1).unwrap();
/// let mut servico = Operacao::new(data, Cents(100_000), "000", "000001");
/// servico.g_ibs_cbs = Some(GrupoDps::default());
/// servico.v_issqn = Cents(5_000);
///
/// let previa = prever(&servico, Aliquotas::vigentes(data)?)?.unwrap();
/// assert_eq!(previa.valores.unwrap().v_bc, Some(Cents(95_000)));
/// assert_eq!(previa.g_cbs.unwrap().valor, Cents(9_880)); // R$ 98,80
/// # Ok::<(), fiscal_ibscbs::Erro>(())
/// ```
pub fn prever(op: &Operacao, aliquotas: Aliquotas) -> Result<Option<IbsCbs>> {
    let classe = buscar_classe(&op.cst, &op.c_class_trib, op.competencia)?;
    if classe.regra(Grupo::IbsCbs) == Regra::Veda {
        return Ok(None);
    }
    if classe.regra(Grupo::TributacaoRegular) == Regra::Exige {
        return Err(Erro::PreviaIndisponivel(classe.codigo));
    }

    let mut item = Item::new(op.base()?, aliquotas);
    if classe.regra(Grupo::Reducao) == Regra::Exige {
        item.ibs_uf.reducao = Some(classe.reducao_ibs);
        item.ibs_mun.reducao = Some(classe.reducao_ibs);
        item.cbs.reducao = Some(classe.reducao_cbs);
    }
    if let Some(d) = op.diferimento() {
        item.ibs_uf.diferimento = Some(d.ibs_uf);
        item.ibs_mun.diferimento = Some(d.ibs_mun);
        item.cbs.diferimento = Some(d.cbs);
    }
    let r = item.calcular()?;
    let aliquota = |t: &TributoCalculado| Aliquota {
        nominal: t.aliquota,
        reducao: t.reducao,
        efetiva: duas_casas(t.aliquota_efetiva.unwrap_or(t.aliquota)),
    };
    let total = |t: &TributoCalculado| Total {
        v_dif: t.diferimento.map(|_| t.v_dif),
        valor: t.valor,
    };
    Ok(Some(IbsCbs {
        valores: Some(Valores {
            v_bc: Some(r.base),
            aliquotas: PorTributo {
                ibs_uf: aliquota(&r.ibs_uf),
                ibs_mun: aliquota(&r.ibs_mun),
                cbs: aliquota(&r.cbs),
            },
        }),
        v_tot_nf: centavos("o total da nota", op.total(r.v_ibs, r.cbs.valor))?,
        g_ibs: Some(TotalIbs {
            v_ibs_tot: r.v_ibs,
            uf: total(&r.ibs_uf),
            mun: total(&r.ibs_mun),
        }),
        g_cbs: Some(total(&r.cbs)),
        g_trib_regular: None,
    }))
}

/// Confere a classificação e os grupos do IBS e da CBS da DPS, antes do envio: regras
/// E0850, E0958, E0959, E0961, E0964, E0965 e E0969 a E0972, e a falta do `gIBSCBS`
/// ([`GRUPO_AUSENTE`]).
pub fn conferir_dps(op: &Operacao) -> Vec<Divergencia> {
    let mut c = Conferencia::default();
    if op.competencia.year() < 2026 {
        c.apontar(
            ("E0850", 850),
            "o IBS e a CBS só podem ser declarados a partir de 01/01/2026",
        );
        return c.0;
    }
    let codigos = [("E0958", 958), ("E0959", 959)];
    let Some(classe) = c.classificar(op.competencia, &op.cst, &op.c_class_trib, codigos) else {
        return c.0;
    };
    let tributa = classe.regra(Grupo::IbsCbs) == Regra::Exige;
    let Some(grupo) = &op.g_ibs_cbs else {
        if tributa && !op.dispensada() {
            c.0.push(Divergencia {
                item: None,
                regra: GRUPO_AUSENTE,
                rejeicao: None,
                motivo: "o CST tem tributação, mas falta gIBSCBS na DPS".into(),
            });
        }
        return c.0;
    };
    if !tributa {
        c.apontar(("E0961", 961), "o CST não permite gIBSCBS");
        return c.0;
    }

    let exige = classe.regra(Grupo::TributacaoRegular) == Regra::Exige;
    match &grupo.regular {
        Some(_) if !exige => c.apontar(("E0964", 964), "o cClassTrib não permite gTribRegular"),
        None if exige => c.apontar(("E0965", 965), "o cClassTrib exige gTribRegular"),
        _ => {}
    }
    if let Some(r) = &grupo.regular {
        let codigos = [("E0969", 969), ("E0970", 970)];
        c.classificar(op.competencia, &r.cst, &r.c_class_trib, codigos);
    }
    let exige = classe.regra(Grupo::Diferimento) == Regra::Exige;
    c.apontar_se(
        grupo.diferimento.is_some() && !exige,
        ("E0971", 971),
        "o CST não permite gDif",
    );
    c.apontar_se(
        grupo.diferimento.is_none() && exige,
        ("E0972", 972),
        "o CST exige gDif",
    );
    c.0
}

/// Confere o grupo `IBSCBS` da NFS-e com os dados da operação. Uma lista vazia quer
/// dizer que nenhuma divergência foi encontrada.
///
/// Devolve erro quando não dá para conferir: classificação inválida (veja
/// [`conferir_dps`]), alíquota ainda não publicada, percentual fora de 0% a 100% ou
/// base negativa.
pub fn conferir_nfse(op: &Operacao, informado: Option<&IbsCbs>) -> Result<Vec<Divergencia>> {
    let classe = buscar_classe(&op.cst, &op.c_class_trib, op.competencia)?;
    let tributa = classe.regra(Grupo::IbsCbs) == Regra::Exige;
    let mut c = Conferencia::default();
    let Some(g) = informado else {
        c.apontar_se(
            tributa && !op.dispensada(),
            ("E1515", 1515),
            "o CST exige IBSCBS na NFS-e",
        );
        return Ok(c.0);
    };
    if !tributa {
        c.conferir_sem_tributacao(g);
        return Ok(c.0);
    }

    let v_bc = g.valores.as_ref().and_then(|v| v.v_bc);
    match v_bc {
        Some(v_bc) => {
            let esperado = op.base()?;
            c.comparar(("E1530", 1530), "vBC", v_bc, esperado.0.into(), 0);
        }
        None => c.apontar(("E1525", 1525), "faltam valores ou valores/vBC"),
    }
    c.apontar_se(g.g_ibs.is_none(), ("E1563", 1563), "falta gIBS");
    c.apontar_se(g.g_cbs.is_none(), ("E1574", 1574), "falta gCBS");

    let aliquotas = g.valores.as_ref().map(|v| v.aliquotas);
    let dif = op.diferimento();
    for (regras, aliquota, total, p_dif) in [
        (
            &IBS_UF,
            aliquotas.map(|a| a.ibs_uf),
            g.g_ibs.map(|t| t.uf),
            dif.map(|d| d.ibs_uf),
        ),
        (
            &IBS_MUN,
            aliquotas.map(|a| a.ibs_mun),
            g.g_ibs.map(|t| t.mun),
            dif.map(|d| d.ibs_mun),
        ),
        (&CBS, aliquotas.map(|a| a.cbs), g.g_cbs, dif.map(|d| d.cbs)),
    ] {
        if let Some(aliquota) = &aliquota {
            c.conferir_aliquota(regras, aliquota, classe, op.competencia)?;
        }
        if let Some(total) = &total {
            c.conferir_total(regras, total, aliquota.as_ref(), v_bc, p_dif)?;
        }
    }

    if let Some(t) = &g.g_ibs {
        let soma = i128::from(t.uf.valor.0) + i128::from(t.mun.valor.0);
        c.comparar(("E1556", 1556), "vIBSTot", t.v_ibs_tot, soma, TOLERANCIA);
    }
    // Sem os dois grupos, a soma já não fecha e a falta foi apontada acima.
    if let (Some(ibs), Some(cbs)) = (&g.g_ibs, &g.g_cbs) {
        let esperado = op.total(ibs.v_ibs_tot, cbs.valor);
        c.comparar(("E1555", 1555), "vTotNF", g.v_tot_nf, esperado, 0);
    }
    c.conferir_tributacao_regular(g.g_trib_regular.as_ref(), classe, v_bc);
    Ok(c.0)
}

/// O que muda de um tributo para outro.
struct Regras {
    tributo: Tributo,
    nominal: Codigo,
    reducao_vedada: Codigo,
    reducao_ausente: Codigo,
    reducao: Codigo,
    efetiva: Codigo,
    diferimento_vedado: Codigo,
    diferimento_ausente: Codigo,
    v_dif: Codigo,
    valor: Codigo,
}

const IBS_UF: Regras = Regras {
    tributo: Tributo::IbsUf,
    nominal: ("E1539", 1539),
    reducao_vedada: ("E1540", 1540),
    reducao_ausente: ("E1541", 1541),
    reducao: ("E1559", 1559),
    efetiva: ("E1577", 1577),
    diferimento_vedado: ("E1565", 1565),
    diferimento_ausente: ("E1566", 1566),
    v_dif: ("E1567", 1567),
    valor: ("E1568", 1568),
};

const IBS_MUN: Regras = Regras {
    tributo: Tributo::IbsMun,
    nominal: ("E1578", 1578),
    reducao_vedada: ("E1545", 1545),
    reducao_ausente: ("E1546", 1546),
    reducao: ("E1564", 1564),
    efetiva: ("E1549", 1549),
    diferimento_vedado: ("E1569", 1569),
    diferimento_ausente: ("E1591", 1591),
    v_dif: ("E1571", 1571),
    valor: ("E1572", 1572),
};

const CBS: Regras = Regras {
    tributo: Tributo::Cbs,
    nominal: ("E1558", 1558),
    reducao_vedada: ("E1550", 1550),
    reducao_ausente: ("E1551", 1551),
    reducao: ("E1552", 1552),
    efetiva: ("E1554", 1554),
    diferimento_vedado: ("E1570", 1570),
    diferimento_ausente: ("E1580", 1580),
    v_dif: ("E1581", 1581),
    valor: ("E1582", 1582),
};

#[derive(Default)]
struct Conferencia(Vec<Divergencia>);

impl Conferencia {
    fn apontar(&mut self, (regra, rejeicao): Codigo, motivo: impl Into<String>) {
        self.0.push(Divergencia {
            item: None,
            regra,
            rejeicao: Some(rejeicao),
            motivo: motivo.into(),
        });
    }

    fn apontar_se(&mut self, falhou: bool, codigo: Codigo, motivo: &str) {
        if falhou {
            self.apontar(codigo, motivo);
        }
    }

    fn comparar(
        &mut self,
        codigo: Codigo,
        campo: &str,
        informado: Cents,
        esperado: i128,
        tolerancia: i64,
    ) {
        if !perto(informado, esperado, tolerancia) {
            // Só a mensagem usa o valor convertido.
            let esperado = Cents(i64::try_from(esperado).unwrap_or(i64::MAX));
            self.apontar(codigo, diferenca(campo, informado, esperado));
        }
    }

    /// Procura o cClassTrib. Os códigos são o de cClassTrib que não serve para a NFS-e
    /// e o de cClassTrib de outro CST.
    fn classificar(
        &mut self,
        data: FiscalDate,
        cst: &str,
        c_class_trib: &str,
        [invalido, de_outro_cst]: [Codigo; 2],
    ) -> Option<&'static CClassTrib> {
        match buscar_classe(cst, c_class_trib, data) {
            Ok(classe) => {
                if !classe.aceita(Documento::Nfse) {
                    let motivo = format!("o cClassTrib {} não vale para a NFS-e", classe.codigo);
                    self.apontar(invalido, motivo);
                }
                Some(classe)
            }
            Err(erro) => {
                let codigo = match erro {
                    Erro::ClassificacaoIncompativel { .. } => de_outro_cst,
                    _ => invalido,
                };
                self.apontar(codigo, erro.to_string());
                None
            }
        }
    }

    /// Grupos que não podem existir quando o `ind_gIBSCBS` é zero.
    fn conferir_sem_tributacao(&mut self, g: &IbsCbs) {
        self.apontar(("E1517", 1517), "o CST não permite IBSCBS na NFS-e");
        let v_bc = g.valores.as_ref().and_then(|v| v.v_bc);
        for (existe, codigo, grupo) in [
            (g.valores.is_some(), ("E1524", 1524), "valores"),
            (v_bc.is_some(), ("E1526", 1526), "vBC"),
            (g.g_ibs.is_some(), ("E1562", 1562), "gIBS"),
            (g.g_cbs.is_some(), ("E1573", 1573), "gCBS"),
        ] {
            self.apontar_se(existe, codigo, &format!("o CST não permite {grupo}"));
        }
    }

    /// Alíquota nominal, redução e alíquota efetiva.
    fn conferir_aliquota(
        &mut self,
        regras: &Regras,
        a: &Aliquota,
        classe: &CClassTrib,
        data: FiscalDate,
    ) -> Result<()> {
        let tributo = regras.tributo;
        if classe.tipo_aliquota == TipoAliquota::Padrao
            && !aliquota_aceita(data, tributo, a.nominal)?
        {
            let motivo = format!(
                "a alíquota de {tributo} não pode ser {} em {data}",
                a.nominal
            );
            self.apontar(regras.nominal, motivo);
        }

        let da_tabela = match tributo {
            Tributo::IbsUf | Tributo::IbsMun => classe.reducao_ibs,
            Tributo::Cbs => classe.reducao_cbs,
        };
        match (a.reducao, classe.regra(Grupo::Reducao) == Regra::Exige) {
            (Some(_), false) => self.apontar(
                regras.reducao_vedada,
                format!("o cClassTrib não permite redução de alíquota em {tributo}"),
            ),
            (None, true) => self.apontar(
                regras.reducao_ausente,
                format!("o cClassTrib exige redução de alíquota em {tributo}"),
            ),
            (Some(r), true) if r != da_tabela => {
                let campo = format!("a redução de alíquota de {tributo}");
                self.apontar(regras.reducao, diferenca(&campo, r, da_tabela));
            }
            _ => {}
        }

        let exata = a.parametros().aliquota_efetiva(tributo)?;
        if !cabe_em_duas_casas(a.efetiva, exata) {
            let campo = format!("a alíquota efetiva de {tributo}");
            let motivo = diferenca(&campo, a.efetiva, duas_casas(exata));
            self.apontar(regras.efetiva, motivo);
        }
        Ok(())
    }

    /// Diferimento e valor de um tributo.
    fn conferir_total(
        &mut self,
        regras: &Regras,
        total: &Total,
        aliquota: Option<&Aliquota>,
        v_bc: Option<Cents>,
        p_dif: Option<Rate4>,
    ) -> Result<()> {
        let tributo = regras.tributo;
        self.apontar_se(
            total.v_dif.is_some() && p_dif.is_none(),
            regras.diferimento_vedado,
            &format!("há valor diferido em {tributo}, mas a DPS não tem gDif"),
        );
        self.apontar_se(
            total.v_dif.is_none() && p_dif.is_some(),
            regras.diferimento_ausente,
            &format!("a DPS tem gDif, mas falta o valor diferido em {tributo}"),
        );
        let (Some(a), Some(v_bc)) = (aliquota, v_bc) else {
            return Ok(());
        };
        if v_bc.0 < 0 {
            return Err(Erro::BaseNegativa);
        }

        let mut parametros = a.parametros();
        parametros.diferimento = p_dif;
        let exato = parametros.calcular(tributo, v_bc)?;
        let mut aceitos = vec![exato];
        if cabe_em_duas_casas(a.efetiva, parametros.aliquota_efetiva(tributo)?) {
            let mut com_o_campo = Parametros::new(a.efetiva);
            com_o_campo.diferimento = p_dif;
            aceitos.push(com_o_campo.calcular(tributo, v_bc)?);
        }

        if let (Some(v_dif), Some(_)) = (total.v_dif, p_dif) {
            if !aceitos
                .iter()
                .any(|t| perto(v_dif, t.v_dif.0.into(), TOLERANCIA))
            {
                let campo = format!("o valor diferido de {tributo}");
                self.apontar(regras.v_dif, diferenca(&campo, v_dif, exato.v_dif));
            }
        }
        // Com o diferimento descontado, como na NF-e, ou sem desconto, como no leiaute.
        let aceito = |t: &TributoCalculado| {
            let liquido = i128::from(t.valor.0);
            [liquido, liquido + i128::from(t.v_dif.0)]
                .iter()
                .any(|v| perto(total.valor, *v, TOLERANCIA))
        };
        if !aceitos.iter().any(aceito) {
            let campo = format!("o valor de {tributo}");
            self.apontar(regras.valor, diferenca(&campo, total.valor, exato.valor));
        }
        Ok(())
    }

    /// Regras E1583, E1584, E1586, E1588 e E1590.
    fn conferir_tributacao_regular(
        &mut self,
        g: Option<&PorTributo<ValorRegular>>,
        classe: &CClassTrib,
        v_bc: Option<Cents>,
    ) {
        let exige = classe.regra(Grupo::TributacaoRegular) == Regra::Exige;
        let Some(g) = g else {
            let motivo = "o cClassTrib exige gTribRegular na NFS-e";
            self.apontar_se(exige, ("E1584", 1584), motivo);
            return;
        };
        let motivo = "o cClassTrib não permite gTribRegular na NFS-e";
        self.apontar_se(!exige, ("E1583", 1583), motivo);
        let Some(v_bc) = v_bc else { return };
        for (codigo, campo, r) in [
            (("E1586", 1586), "vTribRegIBSUF", g.ibs_uf),
            (("E1588", 1588), "vTribRegIBSMun", g.ibs_mun),
            (("E1590", 1590), "vTribRegCBS", g.cbs),
        ] {
            let esperado = parcela(v_bc.0, r.aliquota);
            self.comparar(codigo, campo, r.valor, esperado.into(), TOLERANCIA);
        }
    }
}

impl Aliquota {
    fn parametros(&self) -> Parametros {
        let mut p = Parametros::new(self.nominal);
        p.reducao = self.reducao;
        p
    }
}

/// Um centésimo de ponto percentual, a última casa das alíquotas do leiaute.
const ULTIMA_CASA: i64 = 100;

/// Arredonda uma alíquota não negativa para as duas casas do leiaute.
fn duas_casas(aliquota: Rate4) -> Rate4 {
    Rate4((aliquota.0 + ULTIMA_CASA / 2) / ULTIMA_CASA * ULTIMA_CASA)
}

/// Se a alíquota informada é a exata, ou ela arredondada para cima ou para baixo.
fn cabe_em_duas_casas(informada: Rate4, exata: Rate4) -> bool {
    informada.0.abs_diff(exata.0) < ULTIMA_CASA.unsigned_abs()
}

fn perto(informado: Cents, esperado: i128, tolerancia: i64) -> bool {
    (i128::from(informado.0) - esperado).abs() <= tolerancia.into()
}
