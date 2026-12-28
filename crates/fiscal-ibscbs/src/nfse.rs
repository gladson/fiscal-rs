//! Prévia e conferência do IBS e da CBS da NFS-e nacional, leiaute 1.02.
//!
//! Na NFS-e nacional, a DPS leva só a classificação. Quem calcula é o Sistema
//! Nacional, que devolve os valores no grupo `IBSCBS` da NFS-e.
//!
//! - [`conferir_dps`]: classificação e grupos da DPS, antes do envio.
//! - [`prever`]: o grupo `IBSCBS` que a NFS-e deve trazer.
//! - [`conferir_nfse`]: compara o grupo que voltou com as fórmulas oficiais.
//! - [`ler_nfse`]: preenche [`Operacao`] e [`IbsCbs`] com o XML da NFS-e devolvida.
//!
//! As regras são as do Anexo I v1.02, de 10/12/2026, da produção restrita. O módulo
//! não gera XML e não depende do `fiscalbr-nfse`.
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
//! - **Compra governamental.** O anexo manda comparar com a calculadora, sem descrever a
//!   conta. O módulo segue a da NF-e (NT 2025.002 v1.62): a partir de 2027, a alíquota do
//!   ente comprador recebe a soma e a dos outros é zero; `gTribCompraGov` traz as
//!   alíquotas de antes da soma, com a redução e o redutor. Até 28/02/2027, a conferência
//!   aceita também as alíquotas sem a soma.
//! - **Redutor.** O leiaute tem um só `pRedutor` e o aplica aos três tributos, mas o único
//!   percentual publicado (39,7%, para 2027) é o da CBS. A prévia usa esse; a conferência
//!   usa o que veio na nota e não confere o valor dele.
//! - **Crédito presumido.** O leiaute traz a fórmula do valor, mas o anexo não publica
//!   rejeição para ela. A diferença sai como [`CREDITO_PRESUMIDO`], sem código. Na tabela
//!   de hoje, nenhum cClassTrib da NFS-e aceita `cCredPres`: na DPS, todos dão E0962.
//!
//! # O que não é conferido
//!
//! - A alíquota nominal dos códigos com alíquota uniforme ou fixa. Neles, `gTribRegular` e
//!   `gTribCompraGov` são conferidos só pela conta do valor.
//! - O percentual do crédito presumido, que a tabela oficial descreve em texto, e as
//!   alíquotas de `gTribRegular` em compra governamental, sem regra publicada.
//! - A origem dos ajustes da base, a localidade de incidência, o ISSQN, o `vLiq` e as
//!   demais regras da DPS.

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::{Cents, Rate4};

use crate::calculo::{Item, Parametros, TributoCalculado, centavos};
use crate::classificacao::{
    CClassTrib, Documento, Grupo, Regra, TipoAliquota, classificar as buscar_classe,
    credito_presumido,
};
use crate::conferencia::{Codigo, Divergencia, TOLERANCIA, diferenca, parcela};
use crate::erro::{Erro, Result, Tributo};
use crate::vigencia::{Aliquotas, DE_2026, redutor_cbs, vigencia_em};

mod leitor;

pub use leitor::{NfseLida, ler_nfse};

/// Identificador **deste crate, não oficial**, da falta do `gIBSCBS` na DPS quando o CST
/// tem tributação.
///
/// É uma regra derivada: o Anexo I v1.02 proíbe o grupo quando o `ind_gIBSCBS` é zero
/// (E0961), e a NT 009 v1.02 (item 2.16) diz que a obrigatoriedade dele depende do mesmo
/// indicador. Nenhum dos dois publica um código para a falta, então a
/// [`Divergencia::rejeicao`] é `None`.
pub const GRUPO_AUSENTE: &str = "fiscalbr:gIBSCBS-ausente";

/// Identificador **deste crate, não oficial**, do valor de crédito presumido diferente de
/// `vBC` vezes o percentual da nota. O leiaute traz a fórmula, mas o Anexo I v1.02 não
/// publica rejeição para ela, então a [`Divergencia::rejeicao`] é `None`.
pub const CREDITO_PRESUMIDO: &str = "fiscalbr:vCredPres";

/// Ente que compra o serviço (`tpEnteGov`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnteGov {
    /// 1, União.
    Uniao,
    /// 2, Estado.
    Estado,
    /// 3, Distrito Federal.
    DistritoFederal,
    /// 4, Município.
    Municipio,
}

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

const TRIBUTOS: PorTributo<Tributo> = PorTributo {
    ibs_uf: Tributo::IbsUf,
    ibs_mun: Tributo::IbsMun,
    cbs: Tributo::Cbs,
};

impl<T: Copy> PorTributo<T> {
    fn de(&self, tributo: Tributo) -> T {
        match tributo {
            Tributo::IbsUf => self.ibs_uf,
            Tributo::IbsMun => self.ibs_mun,
            Tributo::Cbs => self.cbs,
        }
    }

    fn converter<U>(self, mut f: impl FnMut(T) -> Result<U>) -> Result<PorTributo<U>> {
        Ok(PorTributo {
            ibs_uf: f(self.ibs_uf)?,
            ibs_mun: f(self.ibs_mun)?,
            cbs: f(self.cbs)?,
        })
    }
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
    /// `tpEnteGov`, só em compra governamental.
    pub ente_gov: Option<EnteGov>,
    /// `gIBSCBS` da DPS.
    pub g_ibs_cbs: Option<GrupoDps>,
}

/// Grupo `gIBSCBS` da DPS.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GrupoDps {
    /// `cCredPres`.
    pub c_cred_pres: Option<String>,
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
    /// `pRedutor`, só em compra governamental.
    pub p_redutor: Option<Rate4>,
    /// `valores`.
    pub valores: Option<Valores>,
    /// `totCIBS/vTotNF`.
    pub v_tot_nf: Cents,
    /// `totCIBS/gIBS`.
    pub g_ibs: Option<TotalIbs>,
    /// `totCIBS/gCBS`.
    pub g_cbs: Option<Total>,
    /// `totCIBS/gIBS/gIBSCredPres`.
    pub cred_pres_ibs: Option<Parcela>,
    /// `totCIBS/gCBS/gCBSCredPres`.
    pub cred_pres_cbs: Option<Parcela>,
    /// `totCIBS/gTribRegular`.
    pub g_trib_regular: Option<PorTributo<Parcela>>,
    /// `totCIBS/gTribCompraGov`.
    pub g_trib_compra_gov: Option<PorTributo<Parcela>>,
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

/// Alíquota e valor de um tributo em `gTribRegular`, `gTribCompraGov`, `gIBSCredPres` ou
/// `gCBSCredPres`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Parcela {
    /// Como `pAliqEfeRegIBSUF`, `pIBSUF` ou `pCredPresIBS`.
    pub aliquota: Rate4,
    /// Como `vTribRegIBSUF`, `vIBSUF` ou `vCredPresIBS`.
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
            ente_gov: None,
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
        if !self.locacao_de_imoveis() {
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

    fn locacao_de_imoveis(&self) -> bool {
        self.c_trib_nac.starts_with("9903")
    }

    /// Se a falta dos grupos é aceita.
    fn dispensada(&self) -> bool {
        self.simples_nacional && self.competencia.year() <= 2026
    }

    fn diferimento(&self) -> Option<PorTributo<Rate4>> {
        self.g_ibs_cbs.as_ref()?.diferimento
    }

    fn c_cred_pres(&self) -> Option<&str> {
        self.g_ibs_cbs.as_ref()?.c_cred_pres.as_deref()
    }

    /// Ente que recebe a soma das alíquotas. Em 2026 elas não mudam.
    fn ente_da_soma(&self) -> Option<EnteGov> {
        self.ente_gov.filter(|_| self.competencia.year() >= 2027)
    }

    /// Alíquotas padrão aceitas na competência, antes da soma da compra governamental.
    fn nominais_aceitas(&self, tributo: Tributo) -> Result<Vec<Rate4>> {
        let v = vigencia_em(self.competencia)?;
        let mut aceitas = vec![Aliquotas::vigentes(self.competencia)?.de(tributo)];
        if v.aceita_2026 {
            aceitas.push(DE_2026.de(tributo));
        }
        Ok(aceitas)
    }

    /// Alíquotas padrão aceitas em `valores`, com a soma da compra governamental.
    fn nominais_da_nota(&self, tributo: Tributo) -> Result<Vec<Rate4>> {
        let Some(ente) = self.ente_da_soma() else {
            return self.nominais_aceitas(tributo);
        };
        let vigentes = Aliquotas::vigentes(self.competencia)?;
        let mut aceitas = vec![somada(ente, tributo, vigentes)];
        if !vigencia_em(self.competencia)?.cobranca {
            aceitas.extend(self.nominais_aceitas(tributo)?);
        }
        Ok(aceitas)
    }
}

/// Alíquota de um tributo depois da soma na do ente comprador.
fn somada(ente: EnteGov, tributo: Tributo, a: Aliquotas) -> Rate4 {
    let ibs = a.ibs_uf + a.ibs_mun;
    match (ente, tributo) {
        (EnteGov::Uniao, Tributo::Cbs) => ibs + a.cbs,
        (EnteGov::Estado | EnteGov::DistritoFederal, Tributo::IbsUf)
        | (EnteGov::Municipio, Tributo::IbsMun) => ibs,
        (_, Tributo::Cbs) => a.cbs,
        _ => Rate4(0),
    }
}

/// Calcula o grupo `IBSCBS` que a NFS-e deve trazer. Devolve `None` quando o CST não
/// tem tributação a declarar.
///
/// `aliquotas` são as nominais da operação: [`Aliquotas::vigentes`] ou, nos códigos com
/// alíquota uniforme ou fixa, as do setor. A redução vem da tabela de cClassTrib, e o
/// diferimento, da DPS.
///
/// - Na tributação regular, os tributos saem zerados e `gTribRegular` traz o que seria
///   devido, com a redução do `cClassTribReg`.
/// - Na compra governamental, passe as alíquotas sem a soma. O redutor é o
///   [`redutor_cbs`], e a prévia falha se ele não foi publicado para a data.
/// - O crédito presumido não é calculado, porque o percentual não está na DPS.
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
    let redutor = match op.ente_gov {
        Some(_) => Some(redutor_cbs(op.competencia)?),
        None => None,
    };
    let base = op.base()?;
    let regular = classe.regra(Grupo::TributacaoRegular) == Regra::Exige;
    let g_trib_regular = if regular {
        let grupo = op.g_ibs_cbs.as_ref().and_then(|g| g.regular.as_ref());
        let r = grupo.ok_or(Erro::TributacaoRegularAusente(classe.codigo))?;
        let da_regular = buscar_classe(&r.cst, &r.c_class_trib, op.competencia)?;
        let seria_devido =
            |t| calcular_parcela(t, com_reducao(da_regular, t, aliquotas.de(t)), base);
        Some(TRIBUTOS.converter(seria_devido)?)
    } else {
        None
    };
    let aliquotas = if regular {
        Aliquotas {
            ibs_uf: Rate4(0),
            ibs_mun: Rate4(0),
            cbs: Rate4(0),
        }
    } else {
        aliquotas
    };

    let parametros = |tributo, nominal| {
        let mut p = com_reducao(classe, tributo, nominal);
        p.redutor = redutor;
        p.diferimento = op.diferimento().map(|d| d.de(tributo));
        p
    };
    let g_trib_compra_gov = match op.ente_gov {
        Some(_) => {
            let sem_soma = |t| calcular_parcela(t, parametros(t, aliquotas.de(t)), base);
            Some(TRIBUTOS.converter(sem_soma)?)
        }
        None => None,
    };
    let nominal = |t| match op.ente_da_soma() {
        Some(ente) => somada(ente, t, aliquotas),
        None => aliquotas.de(t),
    };
    let mut item = Item::new(base, aliquotas);
    item.ibs_uf = parametros(Tributo::IbsUf, nominal(Tributo::IbsUf));
    item.ibs_mun = parametros(Tributo::IbsMun, nominal(Tributo::IbsMun));
    item.cbs = parametros(Tributo::Cbs, nominal(Tributo::Cbs));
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
        p_redutor: redutor,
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
        cred_pres_ibs: None,
        cred_pres_cbs: None,
        g_trib_regular,
        g_trib_compra_gov,
    }))
}

/// Alíquota com a redução da tabela, se o código tiver uma.
fn com_reducao(classe: &CClassTrib, tributo: Tributo, nominal: Rate4) -> Parametros {
    let mut p = Parametros::new(nominal);
    p.reducao = (classe.regra(Grupo::Reducao) == Regra::Exige).then(|| reducao(classe, tributo));
    p
}

fn reducao(classe: &CClassTrib, tributo: Tributo) -> Rate4 {
    match tributo {
        Tributo::IbsUf | Tributo::IbsMun => classe.reducao_ibs,
        Tributo::Cbs => classe.reducao_cbs,
    }
}

fn calcular_parcela(tributo: Tributo, p: Parametros, base: Cents) -> Result<Parcela> {
    Ok(Parcela {
        aliquota: duas_casas(p.aliquota_efetiva(tributo)?),
        valor: p.calcular(tributo, base)?.valor,
    })
}

/// Confere a classificação e os grupos do IBS e da CBS da DPS, antes do envio: regras
/// E0850, E0958, E0959, E0961, E0962, E0964, E0965 e E0969 a E0972, e a falta do
/// `gIBSCBS` ([`GRUPO_AUSENTE`]).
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

    if let Some(codigo) = &grupo.c_cred_pres {
        let da_nfse =
            credito_presumido(codigo).is_ok_and(|c| c.documentos.contains(&Documento::Nfse));
        c.apontar_se(
            !da_nfse || classe.regra(Grupo::CreditoPresumidoOperacao) == Regra::Veda,
            ("E0962", 962),
            &format!("o cCredPres {codigo} não vale para a NFS-e ou para o cClassTrib"),
        );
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

    let compra_gov = op.ente_gov.is_some();
    c.conferir_presenca(
        "pRedutor",
        g.p_redutor.is_some(),
        compra_gov,
        [("E1522", 1522), ("E1523", 1523)],
    );
    let v_bc = g.valores.as_ref().and_then(|v| v.v_bc);
    if v_bc.is_some_and(|v| v.0 < 0) {
        return Err(Erro::BaseNegativa);
    }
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
            c.conferir_aliquota(regras, aliquota, classe, op, g.p_redutor)?;
        }
        if let Some(total) = &total {
            let mut parametros = aliquota.map(|a| a.parametros(g.p_redutor));
            if let Some(p) = &mut parametros {
                p.diferimento = p_dif;
            }
            let efetiva = aliquota.map(|a| a.efetiva);
            c.conferir_total(regras, total, parametros.zip(efetiva), v_bc, p_dif)?;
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
    c.conferir_credito_presumido(op, g, v_bc);
    c.conferir_tributacao_regular(op, g.g_trib_regular, classe, v_bc)?;
    c.conferir_compra_governamental(op, g, classe, v_bc)?;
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

    /// Grupo que só existe, e tem de existir, quando a DPS traz o campo de que ele depende.
    fn conferir_presenca(
        &mut self,
        grupo: &str,
        existe: bool,
        devia: bool,
        [indevido, ausente]: [Codigo; 2],
    ) {
        self.apontar_se(
            existe && !devia,
            indevido,
            &format!("{grupo} não é permitido na NFS-e desta DPS"),
        );
        self.apontar_se(
            !existe && devia,
            ausente,
            &format!("falta {grupo} na NFS-e, exigido por esta DPS"),
        );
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
        op: &Operacao,
        redutor: Option<Rate4>,
    ) -> Result<()> {
        let tributo = regras.tributo;
        // Na tributação regular, como na NF-e, as três são zero (UB18-10, exceção 1).
        let recusada = if classe.regra(Grupo::TributacaoRegular) == Regra::Exige {
            a.nominal != Rate4(0)
        } else {
            classe.tipo_aliquota == TipoAliquota::Padrao
                && !op.nominais_da_nota(tributo)?.contains(&a.nominal)
        };
        if recusada {
            let motivo = format!(
                "a alíquota de {tributo} não pode ser {} em {}",
                a.nominal, op.competencia
            );
            self.apontar(regras.nominal, motivo);
        }

        let da_tabela = reducao(classe, tributo);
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

        let exata = a.parametros(redutor).aliquota_efetiva(tributo)?;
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
        aliquota: Option<(Parametros, Rate4)>,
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
        let (Some((parametros, efetiva)), Some(v_bc)) = (aliquota, v_bc) else {
            return Ok(());
        };
        let exato = parametros.calcular(tributo, v_bc)?;
        let aceitos = calculos_aceitos(tributo, &[parametros], efetiva, p_dif, v_bc)?;

        if let (Some(v_dif), Some(_)) = (total.v_dif, p_dif) {
            if !aceitos
                .iter()
                .any(|t| perto(v_dif, t.v_dif.0.into(), TOLERANCIA))
            {
                let campo = format!("o valor diferido de {tributo}");
                self.apontar(regras.v_dif, diferenca(&campo, v_dif, exato.v_dif));
            }
        }
        if !aceitos.iter().any(|t| valor_aceito(total.valor, t)) {
            let campo = format!("o valor de {tributo}");
            self.apontar(regras.valor, diferenca(&campo, total.valor, exato.valor));
        }
        Ok(())
    }

    /// Regras E1560, E1561, E1575 e E1576, e a fórmula do valor.
    fn conferir_credito_presumido(&mut self, op: &Operacao, g: &IbsCbs, v_bc: Option<Cents>) {
        let informado = op.c_cred_pres().is_some();
        for (grupo, campo, credito, codigos) in [
            (
                "gIBSCredPres",
                "vCredPresIBS",
                g.cred_pres_ibs,
                [("E1560", 1560), ("E1561", 1561)],
            ),
            (
                "gCBSCredPres",
                "vCredPresCBS",
                g.cred_pres_cbs,
                [("E1575", 1575), ("E1576", 1576)],
            ),
        ] {
            self.conferir_presenca(grupo, credito.is_some(), informado, codigos);
            let (Some(credito), Some(v_bc)) = (credito, v_bc) else {
                continue;
            };
            let esperado = parcela(v_bc.0, credito.aliquota);
            if !perto(credito.valor, esperado.into(), TOLERANCIA) {
                self.0.push(Divergencia {
                    item: None,
                    regra: CREDITO_PRESUMIDO,
                    rejeicao: None,
                    motivo: diferenca(campo, credito.valor, Cents(esperado)),
                });
            }
        }
    }

    /// Regras E1583 a E1590.
    fn conferir_tributacao_regular(
        &mut self,
        op: &Operacao,
        g: Option<PorTributo<Parcela>>,
        classe: &CClassTrib,
        v_bc: Option<Cents>,
    ) -> Result<()> {
        let exige = classe.regra(Grupo::TributacaoRegular) == Regra::Exige;
        let codigos = [("E1583", 1583), ("E1584", 1584)];
        self.conferir_presenca("gTribRegular", g.is_some(), exige, codigos);
        let Some(g) = g.filter(|_| exige) else {
            return Ok(());
        };
        // Uma classificação inválida na DPS é apontada por `conferir_dps`.
        let da_regular = op
            .g_ibs_cbs
            .as_ref()
            .and_then(|d| d.regular.as_ref())
            .and_then(|r| buscar_classe(&r.cst, &r.c_class_trib, op.competencia).ok())
            .filter(|c| c.tipo_aliquota == TipoAliquota::Padrao && op.ente_gov.is_none());
        for (tributo, campos, codigos) in [
            (
                Tributo::IbsUf,
                ["pAliqEfeRegIBSUF", "vTribRegIBSUF"],
                [("E1585", 1585), ("E1586", 1586)],
            ),
            (
                Tributo::IbsMun,
                ["pAliqEfeRegIBSMun", "vTribRegIBSMun"],
                [("E1587", 1587), ("E1588", 1588)],
            ),
            (
                Tributo::Cbs,
                ["pAliqEfeRegCBS", "vTribRegCBS"],
                [("E1589", 1589), ("E1590", 1590)],
            ),
        ] {
            let mut possiveis = Vec::new();
            if let Some(classe) = da_regular {
                let nominais = op.nominais_aceitas(tributo)?;
                possiveis.extend(nominais.iter().map(|n| com_reducao(classe, tributo, *n)));
            }
            self.conferir_parcela(
                tributo,
                campos,
                codigos,
                g.de(tributo),
                &possiveis,
                None,
                v_bc,
            )?;
        }
        Ok(())
    }

    /// Regras E1600 a E1607.
    fn conferir_compra_governamental(
        &mut self,
        op: &Operacao,
        informado: &IbsCbs,
        classe: &CClassTrib,
        v_bc: Option<Cents>,
    ) -> Result<()> {
        let g = informado.g_trib_compra_gov;
        let codigos = [("E1600", 1600), ("E1601", 1601)];
        self.conferir_presenca(
            "gTribCompraGov",
            g.is_some(),
            op.ente_gov.is_some(),
            codigos,
        );
        let Some(g) = g.filter(|_| op.ente_gov.is_some()) else {
            return Ok(());
        };
        let regular = classe.regra(Grupo::TributacaoRegular) == Regra::Exige;
        for (tributo, campos, codigos) in [
            (
                Tributo::IbsUf,
                ["gTribCompraGov/pIBSUF", "gTribCompraGov/vIBSUF"],
                [("E1602", 1602), ("E1603", 1603)],
            ),
            (
                Tributo::IbsMun,
                ["gTribCompraGov/pIBSMun", "gTribCompraGov/vIBSMun"],
                [("E1604", 1604), ("E1605", 1605)],
            ),
            (
                Tributo::Cbs,
                ["gTribCompraGov/pCBS", "gTribCompraGov/vCBS"],
                [("E1606", 1606), ("E1607", 1607)],
            ),
        ] {
            let nominais = if regular {
                vec![Rate4(0)]
            } else if classe.tipo_aliquota == TipoAliquota::Padrao {
                op.nominais_aceitas(tributo)?
            } else {
                Vec::new()
            };
            let p_dif = op.diferimento().map(|d| d.de(tributo));
            let parametros = |nominal: &Rate4| {
                let mut p = com_reducao(classe, tributo, *nominal);
                p.redutor = informado.p_redutor;
                p.diferimento = p_dif;
                p
            };
            let possiveis: Vec<_> = nominais.iter().map(parametros).collect();
            self.conferir_parcela(
                tributo,
                campos,
                codigos,
                g.de(tributo),
                &possiveis,
                p_dif,
                v_bc,
            )?;
        }
        Ok(())
    }

    /// Alíquota efetiva e valor. Sem `possiveis`, só a conta do valor é conferida.
    #[allow(clippy::too_many_arguments)]
    fn conferir_parcela(
        &mut self,
        tributo: Tributo,
        [campo_p, campo_v]: [&str; 2],
        [codigo_p, codigo_v]: [Codigo; 2],
        informada: Parcela,
        possiveis: &[Parametros],
        p_dif: Option<Rate4>,
        v_bc: Option<Cents>,
    ) -> Result<()> {
        let mut cabe = possiveis.is_empty();
        for p in possiveis {
            cabe |= cabe_em_duas_casas(informada.aliquota, p.aliquota_efetiva(tributo)?);
        }
        if let (false, Some(p)) = (cabe, possiveis.first()) {
            let esperada = duas_casas(p.aliquota_efetiva(tributo)?);
            self.apontar(codigo_p, diferenca(campo_p, informada.aliquota, esperada));
        }
        let Some(v_bc) = v_bc else { return Ok(()) };
        let aceitos = calculos_aceitos(tributo, possiveis, informada.aliquota, p_dif, v_bc)?;
        if !aceitos.iter().any(|t| valor_aceito(informada.valor, t)) {
            let mut do_campo = Parametros::new(informada.aliquota);
            do_campo.diferimento = p_dif;
            let esperado = match aceitos.first() {
                Some(t) => t.valor,
                None => do_campo.calcular(tributo, v_bc)?.valor,
            };
            self.apontar(codigo_v, diferenca(campo_v, informada.valor, esperado));
        }
        Ok(())
    }
}

/// O tributo pela alíquota com quatro casas e pela de duas casas que está na nota. Uma
/// alíquota da nota que não combina com nenhuma das possíveis não entra.
fn calculos_aceitos(
    tributo: Tributo,
    possiveis: &[Parametros],
    informada: Rate4,
    p_dif: Option<Rate4>,
    v_bc: Cents,
) -> Result<Vec<TributoCalculado>> {
    let mut aceitos = Vec::new();
    let mut cabe = possiveis.is_empty();
    for p in possiveis {
        aceitos.push(p.calcular(tributo, v_bc)?);
        cabe |= cabe_em_duas_casas(informada, p.aliquota_efetiva(tributo)?);
    }
    if cabe {
        let mut do_campo = Parametros::new(informada);
        do_campo.diferimento = p_dif;
        aceitos.push(do_campo.calcular(tributo, v_bc)?);
    }
    Ok(aceitos)
}

/// Com o diferimento descontado, como na NF-e, ou sem desconto, como no leiaute.
fn valor_aceito(informado: Cents, t: &TributoCalculado) -> bool {
    let liquido = i128::from(t.valor.0);
    [liquido, liquido + i128::from(t.v_dif.0)]
        .iter()
        .any(|v| perto(informado, *v, TOLERANCIA))
}

impl Aliquota {
    fn parametros(&self, redutor: Option<Rate4>) -> Parametros {
        let mut p = Parametros::new(self.nominal);
        p.reducao = self.reducao;
        p.redutor = redutor;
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
