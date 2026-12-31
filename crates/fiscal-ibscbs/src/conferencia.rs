//! Conferência da NF-e e da NFC-e contra as regras de validação da
//! NT 2025.002-RTC v1.62.
//!
//! [`conferir_nfe`] confere o grupo `gIBSCBS` de cada item (regras UB13 a UB82a) e o
//! `IBSCBSTot` (regras W34 a W59j). [`conferir_campos_nfe`] confere os outros campos da
//! reforma, como `tpNFDebito`, `cIndOp` e `DFeReferenciado`, e inclui as NTs 2026.001,
//! 2026.005, 2026.006 e 2026.008, além do CSOSN e do CFOP do MEI (NT 2024.001 v1.20).
//! [`conferir_valor_total_nfe`] confere `vItem` e `vNFTot` (regras VB01-10, VB01-20 e
//! W60-10). As três só leem a nota. [`conferir_nfe_xml`] aplica as três a uma nota já
//! emitida, a partir do XML.
//!
//! Nos valores calculados, a diferença de R$ 0,01 é aceita e a de R$ 0,02, não. Os
//! totais, o `vIBS` do item e a alíquota efetiva devem ser exatos, porque a NT não
//! dá tolerância para eles.
//!
//! # Regras com data para começar
//!
//! A conferência aplica todas desde já, e uma nota apontada aqui pode ainda ser
//! autorizada. Em produção, começam em 22/03/2027 as regras de `gRedBC` (UB16a-20 a
//! UB16c-10) e de `indTransicao408` (UB56a), e em 26/04/2027 as de alíquota em
//! compra governamental (UB18-20 e UB37-20) e a W60-10. A VB01-10 e a VB01-20 não
//! têm data.
//!
//! # O que não é conferido
//!
//! - As contas de monofasia, Imposto Seletivo, crédito presumido, transferência,
//!   estorno e ajuste de competência. Do crédito presumido e do estorno, só a soma
//!   nos totais (W48, W56a, W59f e W59g) e o desconto no `vIBS` (UB54a) são vistos.
//! - A falta do grupo `IBSCBS` no item (UB12-10), ainda sem data em produção.
//! - O que [`conferir_campos_nfe`] lista na documentação dela.

mod campos;

pub use campos::{
    ATIVIDADE_DO_SIMPLES, GRUPOS_DO_SIMPLES, IDENTIFICACAO_DO_PRODUTO, REGIME_DO_SIMPLES,
    conferir_campos_nfe,
};

use std::fmt;

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::tax_ibs_cbs::{
    GAlcZfmCbsData, GDevTribData, GDifData, GIbsCbsData, GRedData, GTribCompraGovData,
    GTribRegularData, IbsCbsData, IbsCbsTotData,
};
use fiscal_core::types::{
    CalculationMethod, InvoiceBuildData, InvoiceItemData, InvoiceModel, SefazEnvironment, TaxRegime,
};
use fiscal_core::xml_parser::parse_nfe_xml;

use crate::calculo::{CEM_POR_CENTO, Parametros, dividir};
use crate::classificacao::{
    CCLASSTRIB, CClassTrib, CST, ContextoOperacao, Documento, Grupo, Regra, classificar,
    credito_presumido,
};
use crate::erro::{Erro, Result, Tributo};
use crate::vigencia::{aliquota_aceita, vigencia_em};

/// Diferença aceita nos valores calculados, em centavos.
pub(crate) const TOLERANCIA: i64 = 1;

/// Diferença aceita na soma de `gTribCompraGov` (UB82a-20), em centavos.
const TOLERANCIA_COMPRA_GOV: i64 = 4;

/// Regra de validação que a nota não cumpre.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Divergencia {
    /// Número do item, ou `None` nos totais.
    pub item: Option<u32>,
    /// Código da regra na nota técnica, como `"UB35-10"`. Na NFS-e, que não numera as
    /// regras, é o da rejeição, como `"E1530"`, ou um identificador deste crate, quando
    /// não há código oficial: veja [`GRUPO_AUSENTE`](crate::nfse::GRUPO_AUSENTE).
    pub regra: &'static str,
    /// Código oficial da rejeição, como 1041, ou `None` quando nenhum foi publicado.
    pub rejeicao: Option<u16>,
    /// O que está errado, com o valor esperado quando há um.
    pub motivo: String,
}

impl fmt::Display for Divergencia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(item) = self.item {
            write!(f, "item {item}: ")?;
        }
        let Self {
            regra,
            rejeicao,
            motivo,
            ..
        } = self;
        match rejeicao {
            None => write!(f, "{motivo} ({regra}, sem código oficial)"),
            Some(_) if regra.starts_with('E') => write!(f, "{motivo} (rejeição {regra})"),
            Some(rejeicao) => write!(f, "{motivo} (regra {regra}, rejeição {rejeicao})"),
        }
    }
}

/// Confere o IBS e a CBS dos itens e os totais. Uma lista vazia quer dizer que
/// nenhuma divergência foi encontrada.
///
/// Devolve erro quando não dá para conferir: número fora do formato, alíquota ainda
/// não publicada para a data ou nota no leiaute PL_009.
pub fn conferir_nfe(nota: &InvoiceBuildData) -> Result<Vec<Divergencia>> {
    let mut c = Conferencia::nova(nota)?;
    if let Some(g) = &nota.compra_gov {
        c.redutor = Some(aliquota("pRedutor", &g.p_redutor)?);
    }
    for item in &nota.items {
        if let Some(ibs_cbs) = &item.ibs_cbs {
            c.item = Some(item.item_number);
            c.conferir_item(item, ibs_cbs)?;
        }
    }
    c.item = None;
    c.conferir_totais()?;
    Ok(c.divergencias)
}

/// Confere `vItem` e `vNFTot`, como saem no XML.
///
/// O `vItem` esperado é o de [`CalculationMethod::RtcByDate`]: soma IBS, CBS e IS a
/// partir de 01/03/2027. O texto da regra VB01-10 os soma já em janeiro, mas a
/// observação 2 do cronograma da mesma nota técnica os deixa fora do valor a pagar
/// até 28/02/2027.
///
/// Os métodos `V1` e `V2` somam os tributos só no `vNFTot`, então uma nota com IBS e
/// CBS costuma ser apontada aqui. Para corrigir, use `RtcByDate`.
///
/// Não confere o `vItem` de importação (CFOP iniciado por 3), que a regra dispensa.
pub fn conferir_valor_total_nfe(nota: &InvoiceBuildData) -> Result<Vec<Divergencia>> {
    if !nota.schema_version.is_pl010() {
        return Err(Erro::LeiauteSemIbsCbs);
    }
    let xml = gerar(nota)?;
    let mut pela_regra = nota.clone();
    pela_regra.calculation_method = CalculationMethod::RtcByDate;
    pela_regra.items.iter_mut().for_each(|i| i.v_item = None);
    pela_regra.v_nf_tot_override = None;
    let informados = valores_no_xml(&xml, "vItem")?;
    let esperados = valores_no_xml(&gerar(&pela_regra)?, "vItem")?;

    let mut divergencias = Vec::new();
    let mut soma = 0;
    for ((item, informado), esperado) in nota.items.iter().zip(&informados).zip(&esperados) {
        // Item fora do total da nota também fica fora do vNFTot.
        if item.ind_tot != Some(0) || item.issqn.is_some() {
            soma += informado;
        }
        let veiculo_direto = item.veic_prod.as_ref().is_some_and(|v| v.tp_op == "2");
        if informado != esperado && !item.cfop.starts_with('3') {
            divergencias.push(Divergencia {
                item: Some(item.item_number),
                regra: if veiculo_direto { "VB01-20" } else { "VB01-10" },
                rejeicao: Some(1105),
                motivo: diferenca("vItem", Cents(*informado), Cents(*esperado)),
            });
        }
    }
    if let Some(&total) = valores_no_xml(&xml, "vNFTot")?.first()
        && total != soma
    {
        divergencias.push(Divergencia {
            item: None,
            regra: "W60-10",
            rejeicao: Some(1094),
            motivo: diferenca("vNFTot", Cents(total), Cents(soma)),
        });
    }
    Ok(divergencias)
}

/// Confere uma NF-e ou NFC-e já emitida, a partir do XML de `<NFe>` ou `<nfeProc>`.
///
/// Junta, nesta ordem, o que [`conferir_nfe`], [`conferir_campos_nfe`] e
/// [`conferir_valor_total_nfe`] apontam. `vItem` é opcional no leiaute: no item sem ele,
/// a VB01-10 e a VB01-20 não são conferidas, e basta um item assim para a W60-10 também
/// não ser, porque falta parcela na soma.
///
/// Não acessa a rede, não valida o XML contra o XSD e não confere a assinatura.
///
/// # Errors
///
/// - [`Erro::XmlNfeInvalido`] se o texto não for uma NF-e ou NFC-e legível;
/// - [`Erro::LeiauteSemIbsCbs`] se a nota não tiver nenhum campo da reforma;
/// - [`Erro::NotaInvalida`] se o `fiscal-core` não souber gerar a nota de novo, o que
///   acontece com os CSTs de ICMS 02, 15, 53 e 61. Sem isso não há `vItem` esperado. As
///   outras duas funções ainda servem, com a nota lida por
///   [`parse_nfe_xml`];
/// - os demais erros das três funções.
///
/// ```
/// # fn exemplo(xml: &str) -> fiscal_ibscbs::Result<()> {
/// for divergencia in fiscal_ibscbs::conferir_nfe_xml(xml)? {
///     println!("{divergencia}");
/// }
/// # Ok(())
/// # }
/// ```
pub fn conferir_nfe_xml(xml: &str) -> Result<Vec<Divergencia>> {
    let nota = parse_nfe_xml(xml)
        .map_err(|e| Erro::XmlNfeInvalido(e.to_string()))?
        .invoice;
    let mut divergencias = conferir_nfe(&nota)?;
    divergencias.extend(conferir_campos_nfe(&nota)?);

    let sem_v_item = |i: &InvoiceItemData| i.v_item.is_none();
    let falta_parcela = nota.items.iter().any(sem_v_item);
    let conferivel = |d: &Divergencia| match d.item {
        Some(numero) => !nota
            .items
            .iter()
            .any(|i| i.item_number == numero && sem_v_item(i)),
        None => !falta_parcela,
    };
    divergencias.extend(
        conferir_valor_total_nfe(&nota)?
            .into_iter()
            .filter(conferivel),
    );
    Ok(divergencias)
}

/// Regra e rejeição.
pub(crate) type Codigo = (&'static str, u16);

/// O que muda de um tributo para outro. As contas são as mesmas.
struct Regras {
    tributo: Tributo,
    p: &'static str,
    v: &'static str,
    diferimento_vedado: Codigo,
    diferimento_ausente: Codigo,
    v_dif: Codigo,
    reducao_vedada: Codigo,
    reducao_ausente: Codigo,
    p_red_aliq: Codigo,
    p_aliq_efet: Codigo,
    valor: Codigo,
}

const IBS_UF: Regras = Regras {
    tributo: Tributo::IbsUf,
    p: "pIBSUF",
    v: "vIBSUF",
    diferimento_vedado: ("UB22-10", 1029),
    diferimento_ausente: ("UB22-20", 1030),
    v_dif: ("UB23-10", 1031),
    reducao_vedada: ("UB26-10", 1032),
    reducao_ausente: ("UB26-20", 1033),
    p_red_aliq: ("UB27-10", 1034),
    p_aliq_efet: ("UB28-10", 1035),
    valor: ("UB35-10", 1041),
};

const IBS_MUN: Regras = Regras {
    tributo: Tributo::IbsMun,
    p: "pIBSMun",
    v: "vIBSMun",
    diferimento_vedado: ("UB40-20", 1083),
    diferimento_ausente: ("UB40-10", 1044),
    v_dif: ("UB42-10", 1045),
    reducao_vedada: ("UB45-10", 1007),
    reducao_ausente: ("UB45-20", 1074),
    p_red_aliq: ("UB46-10", 1046),
    p_aliq_efet: ("UB47-10", 1047),
    valor: ("UB54-10", 1052),
};

const CBS: Regras = Regras {
    tributo: Tributo::Cbs,
    p: "pCBS",
    v: "vCBS",
    diferimento_vedado: ("UB59-20", 1090),
    diferimento_ausente: ("UB59-10", 1061),
    v_dif: ("UB61-10", 1062),
    reducao_vedada: ("UB64-10", 1028),
    reducao_ausente: ("UB64-20", 1079),
    p_red_aliq: ("UB65-10", 1063),
    p_aliq_efet: ("UB66-10", 1064),
    valor: ("UB67-10", 1069),
};

/// Campos comuns a `gIBSUF`, `gIBSMun` e `gCBS`.
struct Informado<'a> {
    aliquota: &'a str,
    dif: Option<&'a GDifData>,
    dev: Option<&'a GDevTribData>,
    red: Option<&'a GRedData>,
    valor: &'a str,
}

/// Base de cálculo do item e a redução que vale para o tributo, em centavos.
#[derive(Clone, Copy)]
struct Base {
    v_bc: i64,
    reducao: i64,
}

struct Conferencia<'a> {
    nota: &'a InvoiceBuildData,
    data: FiscalDate,
    finalidade: u8,
    /// `pRedutor`, só em compra governamental.
    redutor: Option<Rate4>,
    /// Item em conferência, ou `None` nos totais.
    item: Option<u32>,
    divergencias: Vec<Divergencia>,
}

impl<'a> Conferencia<'a> {
    fn nova(nota: &'a InvoiceBuildData) -> Result<Self> {
        if !nota.schema_version.is_pl010() {
            return Err(Erro::LeiauteSemIbsCbs);
        }
        Ok(Self {
            nota,
            data: nota.issued_at.date(),
            finalidade: nota.purpose_code.unwrap_or(1),
            redutor: None,
            item: None,
            divergencias: Vec::new(),
        })
    }
}

impl Conferencia<'_> {
    fn apontar(&mut self, (regra, rejeicao): Codigo, motivo: impl Into<String>) {
        self.divergencias.push(Divergencia {
            item: self.item,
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
        informado: i64,
        esperado: i64,
        tolerancia: i64,
    ) {
        if (informado - esperado).abs() > tolerancia {
            self.apontar(codigo, diferenca(campo, Cents(informado), Cents(esperado)));
        }
    }

    /// CRT do Simples, sem `tpRegimeIBSCBS` que leve o IBS e a CBS para outro regime.
    fn regime_sem_opcao(&self, regime: TaxRegime) -> bool {
        let emitente = &self.nota.issuer;
        emitente.tax_regime == regime && emitente.tp_regime_ibs_cbs.is_none()
    }

    fn nfce(&self) -> bool {
        self.nota.model == InvoiceModel::Nfce
    }

    fn conferir_item(&mut self, item: &InvoiceItemData, d: &IbsCbsData) -> Result<()> {
        let classe = self.classificar(d);
        if let Some(classe) = classe {
            self.conferir_presenca(d, classe);
        }
        let Some(g) = &d.g_ibs_cbs else {
            return Ok(());
        };
        let v_bc = centavos("vBC", &g.v_bc)?;
        let (red_ibs, red_cbs) = self.conferir_reducao_da_base(item, g, v_bc)?;

        let (uf, mun, cbs) = (&g.g_ibs_uf, &g.g_ibs_mun, &g.g_cbs);
        let base_ibs = Base {
            v_bc,
            reducao: red_ibs,
        };
        let informado = Informado {
            aliquota: &uf.p_ibs_uf,
            dif: uf.g_dif.as_ref(),
            dev: uf.g_dev_trib.as_ref(),
            red: uf.g_red.as_ref(),
            valor: &uf.v_ibs_uf,
        };
        let v_uf = self.conferir_tributo(&IBS_UF, &informado, base_ibs, item, classe)?;
        let informado = Informado {
            aliquota: &mun.p_ibs_mun,
            dif: mun.g_dif.as_ref(),
            dev: mun.g_dev_trib.as_ref(),
            red: mun.g_red.as_ref(),
            valor: &mun.v_ibs_mun,
        };
        let v_mun = self.conferir_tributo(&IBS_MUN, &informado, base_ibs, item, classe)?;
        let informado = Informado {
            aliquota: &cbs.p_cbs,
            dif: cbs.g_dif.as_ref(),
            dev: cbs.g_dev_trib.as_ref(),
            red: cbs.g_red.as_ref(),
            valor: &cbs.v_cbs,
        };
        let base_cbs = Base {
            v_bc,
            reducao: red_cbs,
        };
        let v_cbs = self.conferir_tributo(&CBS, &informado, base_cbs, item, classe)?;

        self.apontar_se(
            uf.g_dev_trib.is_some(),
            ("UB24-10", 1111),
            "gDevTrib não é permitido no IBS da UF",
        );
        self.apontar_se(
            mun.g_dev_trib.is_some(),
            ("UB43-10", 1112),
            "gDevTrib não é permitido no IBS do município",
        );
        self.apontar_se(
            cbs.g_dev_trib.is_some() && self.nfce(),
            ("UB62-10", 1187),
            "gDevTrib não é permitido na NFC-e",
        );
        if cbs.ind_transicao_408 {
            if self.nfce() {
                self.apontar(
                    ("UB56a-10", 1315),
                    "indTransicao408 não é permitido na NFC-e",
                );
            } else if !matches!(self.finalidade, 1 | 2) {
                self.apontar(
                    ("UB56a-20", 1316),
                    "indTransicao408 só é permitido em NF-e normal ou complementar",
                );
            }
        }

        // Sem o campo, o XML sai com 0.00.
        let v_ibs = opcional("vIBS", g.v_ibs.as_deref())?;
        let esperado = v_uf + v_mun - credito_deduzido(d)?;
        self.comparar(("UB54a-10", 1150), "vIBS", v_ibs, esperado, 0);

        if let Some(zfm) = &cbs.g_alc_zfm_cbs {
            self.conferir_area_incentivada(item, zfm, v_bc)?;
        }
        self.conferir_tributacao_regular(d.g_trib_regular.as_ref(), classe, v_bc)?;
        if !self.nfce() {
            let soma = v_uf + v_mun + v_cbs;
            self.conferir_compra_governamental(d.g_trib_compra_gov.as_ref(), soma)?;
        }
        Ok(())
    }

    /// Regras UB13-10, UB14-10, UB14-20 e UB14-25.
    fn classificar(&mut self, d: &IbsCbsData) -> Option<&'static CClassTrib> {
        let classe = match classificar(&d.cst, &d.c_class_trib, self.data) {
            Ok(classe) => classe,
            Err(erro) => {
                let codigo = match erro {
                    Erro::CstInexistente(_) => ("UB13-10", 1020),
                    Erro::ClassificacaoIncompativel { .. } => ("UB14-20", 1024),
                    _ => ("UB14-10", 1023),
                };
                self.apontar(codigo, erro.to_string());
                return None;
            }
        };
        let (documento, nome) = if self.nfce() {
            (Documento::Nfce, "NFC-e")
        } else {
            (Documento::Nfe, "NF-e")
        };
        if !classe.aceita(documento) {
            let motivo = format!("o cClassTrib {} não vale para a {nome}", classe.codigo);
            self.apontar(("UB14-25", 1025), motivo);
        }
        Some(classe)
    }

    fn contexto(&self) -> ContextoOperacao {
        ContextoOperacao::de_nota(self.nota, self.redutor)
    }

    /// Grupos que o CST exige ou veda no item.
    fn conferir_presenca(&mut self, d: &IbsCbsData, classe: &CClassTrib) {
        let ctx = self.contexto();
        let regra = classe.regra_no_contexto(Grupo::IbsCbs, &ctx);
        self.apontar_se(
            regra == Regra::Veda && d.g_ibs_cbs.is_some(),
            ("UB13-20", 1021),
            "o CST não permite gIBSCBS",
        );
        self.apontar_se(
            regra == Regra::Exige && d.g_ibs_cbs.is_none(),
            ("UB13-30", 1022),
            "o CST exige gIBSCBS",
        );
        self.apontar_se(
            classe.regra_no_contexto(Grupo::IbsCbsMono, &ctx) == Regra::Veda
                && d.g_ibs_cbs_mono.is_some(),
            ("UB13-39", 1151),
            "o CST não permite gIBSCBSMono",
        );
        let regra = classe.regra_no_contexto(Grupo::TransferenciaCredito, &ctx);
        self.apontar_se(
            regra == Regra::Veda && d.g_transf_cred.is_some(),
            ("UB13-44", 1131),
            "o CST não permite gTransfCred",
        );
        self.apontar_se(
            regra == Regra::Exige && d.g_transf_cred.is_none(),
            ("UB13-45", 1132),
            "o CST exige gTransfCred",
        );
    }

    /// Regras UB16a a UB16c, só da NF-e. Devolve a redução do IBS e a da CBS.
    fn conferir_reducao_da_base(
        &mut self,
        item: &InvoiceItemData,
        g: &GIbsCbsData,
        v_bc: i64,
    ) -> Result<(i64, i64)> {
        let red = g.g_red_bc.as_ref();
        let ibs = opcional("vRedBCIBS", red.and_then(|r| r.v_red_bc_ibs.as_deref()))?;
        let cbs = opcional("vRedBCCBS", red.and_then(|r| r.v_red_bc_cbs.as_deref()))?;
        if self.nfce() {
            return Ok((ibs, cbs));
        }
        let bem_de_capital = item.bem_capital_usado.is_some();
        self.apontar_se(
            red.is_some() && !bem_de_capital,
            ("UB16a-10", 1308),
            "gRedBC só é permitido com indBemMovelUsado 2 ou 3",
        );
        self.apontar_se(
            red.is_none() && bem_de_capital,
            ("UB16a-20", 1309),
            "indBemMovelUsado 2 ou 3 exige gRedBC",
        );
        self.apontar_se(
            red.is_some_and(|r| r.v_red_bc_ibs.is_none() && r.v_red_bc_cbs.is_none()),
            ("UB16a-30", 1310),
            "gRedBC está vazio",
        );
        self.apontar_se(ibs > v_bc, ("UB16b-10", 1311), "vRedBCIBS é maior que vBC");
        self.apontar_se(cbs > v_bc, ("UB16c-10", 1312), "vRedBCCBS é maior que vBC");
        Ok((ibs, cbs))
    }

    /// Alíquota, redução, diferimento e valor de um tributo. Devolve o valor
    /// informado.
    fn conferir_tributo(
        &mut self,
        regras: &Regras,
        informado: &Informado<'_>,
        base: Base,
        item: &InvoiceItemData,
        classe: Option<&CClassTrib>,
    ) -> Result<i64> {
        let nominal = aliquota(regras.p, informado.aliquota)?;
        if let Some(classe) = classe {
            self.conferir_aliquota(regras, nominal, item, classe)?;
            self.conferir_grupos(regras, informado, classe)?;
        }

        let usada = match informado.red {
            Some(red) => {
                let mut parametros = Parametros::new(nominal);
                parametros.reducao = Some(aliquota("pRedAliq", &red.p_red_aliq)?);
                parametros.redutor = self.redutor;
                let esperada = parametros.aliquota_efetiva(regras.tributo)?;
                let efetiva = aliquota("pAliqEfet", &red.p_aliq_efet)?;
                if efetiva != esperada {
                    let campo = format!("pAliqEfet de {}", regras.tributo);
                    self.apontar(regras.p_aliq_efet, diferenca(&campo, efetiva, esperada));
                }
                efetiva
            }
            None => nominal,
        };

        let v_dif = match informado.dif {
            Some(dif) => {
                let p_dif = i128::from(aliquota("pDif", &dif.p_dif)?.0);
                let v_dif = centavos("vDif", &dif.v_dif)?;
                // A NT usa a base cheia aqui, sem descontar a redução.
                let bruto = i128::from(base.v_bc) * i128::from(usada.0) * p_dif;
                let esperado = dividir(bruto, CEM_POR_CENTO * CEM_POR_CENTO) as i64;
                let campo = format!("vDif de {}", regras.tributo);
                self.comparar(regras.v_dif, &campo, v_dif, esperado, TOLERANCIA);
                v_dif
            }
            None => 0,
        };
        let v_dev = opcional("vDevTrib", informado.dev.map(|d| d.v_dev_trib.as_str()))?;
        let valor = centavos(regras.v, informado.valor)?;
        let esperado = parcela(base.v_bc - base.reducao, usada) - v_dif - v_dev;
        self.comparar(regras.valor, regras.v, valor, esperado, TOLERANCIA);
        Ok(valor)
    }

    /// Grupos `gDif` e `gRed` de um tributo.
    fn conferir_grupos(
        &mut self,
        regras: &Regras,
        informado: &Informado<'_>,
        classe: &CClassTrib,
    ) -> Result<()> {
        let tributo = regras.tributo;
        let ctx = self.contexto();
        match (
            classe.regra_no_contexto(Grupo::Diferimento, &ctx),
            informado.dif,
        ) {
            (Regra::Veda, Some(_)) => self.apontar(
                regras.diferimento_vedado,
                format!("o CST não permite gDif em {tributo}"),
            ),
            (Regra::Exige, None) => self.apontar(
                regras.diferimento_ausente,
                format!("o CST exige gDif em {tributo}"),
            ),
            _ => {}
        }

        let regra_reducao = classe.regra_no_contexto(Grupo::Reducao, &ctx);
        let exige = regra_reducao == Regra::Exige || self.nota.compra_gov.is_some();
        let Some(red) = informado.red else {
            if exige {
                let motivo = format!("o CST ou a compra governamental exige gRed em {tributo}");
                self.apontar(regras.reducao_ausente, motivo);
            }
            return Ok(());
        };
        if !exige {
            let motivo = format!("o CST não permite gRed em {tributo}");
            self.apontar(regras.reducao_vedada, motivo);
            return Ok(());
        }
        // Quando só a compra governamental exige o grupo, a tabela traz zero.
        let esperada = match tributo {
            Tributo::IbsUf | Tributo::IbsMun => classe.reducao_ibs,
            Tributo::Cbs => classe.reducao_cbs,
        };
        let reducao = aliquota("pRedAliq", &red.p_red_aliq)?;
        if reducao != esperada {
            let campo = format!("pRedAliq de {tributo}");
            self.apontar(regras.p_red_aliq, diferenca(&campo, reducao, esperada));
        }
        Ok(())
    }

    /// Regras UB18, UB37 e UB56, com as exceções.
    fn conferir_aliquota(
        &mut self,
        regras: &Regras,
        aliquota: Rate4,
        item: &InvoiceItemData,
        classe: &CClassTrib,
    ) -> Result<()> {
        let tributo = regras.tributo;
        let ate_2026 = self.data.year() <= 2026;
        let cbs = tributo == Tributo::Cbs;
        // Em 2026, a exceção da CBS cobre só um tipo de nota de crédito.
        let dispensada = if cbs && ate_2026 {
            self.credito(&["04"])
        } else {
            matches!(self.finalidade, 2 | 4)
                || self.credito(&["01", "03", "04", "06"])
                || self.debito(&["04", "09"])
                || (cbs && self.regime_sem_opcao(TaxRegime::SimplesExcess))
        };
        if dispensada {
            return Ok(());
        }

        let ente = self
            .nota
            .compra_gov
            .as_ref()
            .map(|g| g.tp_ente_gov.as_str());
        let ente = ente.filter(|e| !ate_2026 && matches!(*e, "1" | "2" | "3" | "4"));
        let codigo = match tributo {
            Tributo::IbsUf if ente.is_some() => ("UB18-20", 1313),
            Tributo::IbsUf => ("UB18-10", 1026),
            Tributo::IbsMun if ente.is_some() => ("UB37-20", 1314),
            Tributo::IbsMun => ("UB37-10", 1036),
            Tributo::Cbs if ate_2026 => ("UB56-10", 1037),
            Tributo::Cbs => ("UB56-20", 1037),
        };
        let zero = Rate4(0);
        let g_cbs = item.ibs_cbs.as_ref().and_then(|d| d.g_ibs_cbs.as_ref());
        let g_cbs = g_cbs.map(|g| &g.g_cbs).filter(|_| cbs);
        let zfm = g_cbs.is_some_and(|g| g.g_alc_zfm_cbs.is_some());
        let so_zero = classe.regra(Grupo::TributacaoRegular) == Regra::Exige || (zfm && !ate_2026);
        let zero_permitido = g_cbs.is_some_and(|g| g.ind_transicao_408)
            || (cbs && ate_2026 && self.em_area_incentivada(item));

        let aceita = if so_zero {
            aliquota == zero
        } else if zero_permitido && aliquota == zero {
            true
        } else {
            let v = vigencia_em(self.data)?;
            let ibs = v.ibs_uf + v.ibs_mun;
            match (ente, tributo) {
                (Some("1"), Tributo::Cbs) if v.cobranca => {
                    let cbs = v.cbs.ok_or(Erro::AliquotaNaoPublicada {
                        tributo,
                        data: self.data,
                    })?;
                    aliquota == ibs + cbs
                }
                (Some("2" | "3"), Tributo::IbsUf) | (Some("4"), Tributo::IbsMun) => aliquota == ibs,
                (Some(_), Tributo::IbsUf | Tributo::IbsMun) => aliquota == zero,
                _ => self.aliquota_padrao_aceita(tributo, aliquota)?,
            }
        };
        if !aceita {
            let motivo = format!("{} não pode ser {aliquota} em {}", regras.p, self.data);
            self.apontar(codigo, motivo);
        }
        Ok(())
    }

    fn aliquota_padrao_aceita(&self, tributo: Tributo, aliquota: Rate4) -> Result<bool> {
        if aliquota_aceita(self.data, tributo, aliquota)? {
            return Ok(true);
        }
        // Em 2026, a homologação aceita também as alíquotas de 2027.
        let teste = self.nota.environment == SefazEnvironment::Homologation;
        match FiscalDate::new(2027, 1, 1) {
            Ok(de_2027) if teste && self.data.year() == 2026 => {
                aliquota_aceita(de_2027, tributo, aliquota)
            }
            _ => Ok(false),
        }
    }

    /// Condições da alíquota zero na Zona Franca de Manaus e nas áreas de livre
    /// comércio (UB56-10, exceção 3, e UB66a-20).
    fn em_area_incentivada(&self, item: &InvoiceItemData) -> bool {
        let destino = self.nota.recipient.as_ref();
        let Some(destino) = destino.and_then(|r| r.city_code.as_ref()) else {
            return false;
        };
        let origem = self.nota.issuer.city_code.0.as_str();
        let mesma_area = AREAS_INCENTIVADAS
            .iter()
            .any(|a| a.contains(&origem) && a.contains(&destino.0.as_str()));
        mesma_area && !ncm_sem_incentivo(&item.ncm)
    }

    /// Regras UB66a-10, UB66a-20, UB66c-10 e UB66e-10.
    fn conferir_area_incentivada(
        &mut self,
        item: &InvoiceItemData,
        g: &GAlcZfmCbsData,
        v_bc: i64,
    ) -> Result<()> {
        self.apontar_se(
            self.nota.issuer.isuf_emit.is_none(),
            ("UB66a-10", 1190),
            "gALCZFMCBS exige ISUFEmit",
        );
        self.apontar_se(
            !self.em_area_incentivada(item),
            ("UB66a-20", 1191),
            "gALCZFMCBS não é permitido para o NCM ou para os municípios da nota",
        );
        let processo = g.n_proc_suframa.as_deref().unwrap_or_default();
        self.apontar_se(
            g.tp_alc_zfm_cbs == "2" && processo.chars().all(|c| c == '0'),
            ("UB66c-10", 1192),
            "tpALCZFMCBS 2 exige nProcSuframa",
        );
        self.conferir_valor_regular(
            ("UB66e-10", 1218),
            ["pAliqEfetRegCBS", "vTribRegCBS"],
            [&g.p_aliq_efet_reg_cbs, &g.v_trib_reg_cbs],
            v_bc,
        )
    }

    /// Regras UB68 a UB72d.
    fn conferir_tributacao_regular(
        &mut self,
        g: Option<&GTribRegularData>,
        classe: Option<&CClassTrib>,
        v_bc: i64,
    ) -> Result<()> {
        let regra = classe.map(|c| c.regra(Grupo::TributacaoRegular));
        let Some(g) = g else {
            self.apontar_se(
                regra == Some(Regra::Exige),
                ("UB68-10", 1065),
                "o cClassTrib exige gTribRegular",
            );
            return Ok(());
        };
        self.apontar_se(
            regra == Some(Regra::Veda),
            ("UB68-11", 1114),
            "o cClassTrib não permite gTribRegular",
        );
        self.apontar_se(
            !CST.iter().any(|c| c.codigo == g.cst_reg),
            ("UB69-10", 1066),
            "o CSTReg não existe na tabela",
        );
        self.apontar_se(
            !CCLASSTRIB.iter().any(|c| c.codigo == g.c_class_trib_reg),
            ("UB70-10", 1067),
            "o cClassTribReg não existe na tabela",
        );
        self.conferir_valor_regular(
            ("UB72-10", 1040),
            ["pAliqEfetRegIBSUF", "vTribRegIBSUF"],
            [&g.p_aliq_efet_reg_ibs_uf, &g.v_trib_reg_ibs_uf],
            v_bc,
        )?;
        self.conferir_valor_regular(
            ("UB72b-10", 1051),
            ["pAliqEfetRegIBSMun", "vTribRegIBSMun"],
            [&g.p_aliq_efet_reg_ibs_mun, &g.v_trib_reg_ibs_mun],
            v_bc,
        )?;
        self.conferir_valor_regular(
            ("UB72d-10", 1068),
            ["pAliqEfetRegCBS", "vTribRegCBS"],
            [&g.p_aliq_efet_reg_cbs, &g.v_trib_reg_cbs],
            v_bc,
        )
    }

    /// Valor que seria devido fora do regime: a base vezes a alíquota informada.
    fn conferir_valor_regular(
        &mut self,
        codigo: Codigo,
        [campo_p, campo_v]: [&'static str; 2],
        [p, v]: [&str; 2],
        v_bc: i64,
    ) -> Result<()> {
        let esperado = parcela(v_bc, aliquota(campo_p, p)?);
        self.comparar(codigo, campo_v, centavos(campo_v, v)?, esperado, TOLERANCIA);
        Ok(())
    }

    /// Regras UB82a-10 a UB82a-30, só da NF-e.
    fn conferir_compra_governamental(
        &mut self,
        g: Option<&GTribCompraGovData>,
        soma_do_item: i64,
    ) -> Result<()> {
        let compra_gov = self.nota.compra_gov.is_some();
        let Some(g) = g else {
            self.apontar_se(
                compra_gov,
                ("UB82a-10", 1141),
                "a compra governamental exige gTribCompraGov",
            );
            return Ok(());
        };
        self.apontar_se(
            !compra_gov,
            ("UB82a-30", 1144),
            "gTribCompraGov só é permitido em compra governamental",
        );
        let soma = centavos("vTribIBSUF", &g.v_trib_ibs_uf)?
            + centavos("vTribIBSMun", &g.v_trib_ibs_mun)?
            + centavos("vTribCBS", &g.v_trib_cbs)?;
        let campo = "a soma de gTribCompraGov";
        self.comparar(
            ("UB82a-20", 1142),
            campo,
            soma,
            soma_do_item,
            TOLERANCIA_COMPRA_GOV,
        );
        Ok(())
    }

    /// Regras W34 a W59j: cada total é a soma do campo nos itens.
    fn conferir_totais(&mut self) -> Result<()> {
        let nota = self.nota;
        let itens: Vec<_> = nota
            .items
            .iter()
            .filter_map(|i| i.ibs_cbs.as_ref())
            .collect();
        let Some(total) = &nota.ibs_cbs_tot else {
            self.apontar_se(
                !itens.is_empty(),
                ("W34-20", 1119),
                "há itens com IBSCBS, mas falta IBSCBSTot",
            );
            return Ok(());
        };
        self.apontar_se(
            itens.is_empty(),
            ("W34-10", 1118),
            "há IBSCBSTot, mas nenhum item tem IBSCBS",
        );
        self.conferir_somas(TOTAIS, total, &itens)?;

        let no_total = total.g_trib_sn_v_ibs_sn.is_some() || total.g_trib_sn_v_cbs_sn.is_some();
        let nos_itens = itens.iter().any(|d| d.g_trib_sn.is_some());
        self.apontar_se(
            nos_itens && !no_total,
            ("W59h-10", 1275),
            "há itens com gTribSN, mas falta o total",
        );
        self.apontar_se(
            no_total && !nos_itens,
            ("W59h-20", 1276),
            "há total de gTribSN, mas nenhum item tem o grupo",
        );
        if no_total && nos_itens {
            self.conferir_somas(TOTAIS_DO_SIMPLES, total, &itens)?;
        }
        Ok(())
    }

    fn conferir_somas(
        &mut self,
        totais: &[Total],
        total: &IbsCbsTotData,
        itens: &[&IbsCbsData],
    ) -> Result<()> {
        for t in totais {
            let mut soma = 0;
            for item in itens {
                soma += opcional(t.campo, (t.no_item)(item))?;
            }
            let informado = opcional(t.campo, (t.no_total)(total))?;
            self.comparar(t.codigo, t.campo, informado, soma, 0);
        }
        Ok(())
    }
}

/// Total da nota e o campo do item que ele soma.
struct Total {
    codigo: Codigo,
    campo: &'static str,
    no_total: fn(&IbsCbsTotData) -> Option<&str>,
    no_item: fn(&IbsCbsData) -> Option<&str>,
}

const TOTAIS: &[Total] = &[
    Total {
        codigo: ("W38-10", 1077),
        campo: "gIBSUF/vDif",
        no_total: |t| t.g_ibs_uf_v_dif.as_deref(),
        no_item: |d| Some(&d.g_ibs_cbs.as_ref()?.g_ibs_uf.g_dif.as_ref()?.v_dif),
    },
    Total {
        codigo: ("W39-10", 1078),
        campo: "gIBSUF/vDevTrib",
        no_total: |t| t.g_ibs_uf_v_dev_trib.as_deref(),
        no_item: |d| {
            Some(
                &d.g_ibs_cbs
                    .as_ref()?
                    .g_ibs_uf
                    .g_dev_trib
                    .as_ref()?
                    .v_dev_trib,
            )
        },
    },
    Total {
        codigo: ("W41-10", 1080),
        campo: "gIBSUF/vIBSUF",
        no_total: |t| t.g_ibs_uf_v_ibs_uf.as_deref(),
        no_item: |d| Some(&d.g_ibs_cbs.as_ref()?.g_ibs_uf.v_ibs_uf),
    },
    Total {
        codigo: ("W43-10", 1081),
        campo: "gIBSMun/vDif",
        no_total: |t| t.g_ibs_mun_v_dif.as_deref(),
        no_item: |d| Some(&d.g_ibs_cbs.as_ref()?.g_ibs_mun.g_dif.as_ref()?.v_dif),
    },
    Total {
        codigo: ("W44-10", 1082),
        campo: "gIBSMun/vDevTrib",
        no_total: |t| t.g_ibs_mun_v_dev_trib.as_deref(),
        no_item: |d| {
            Some(
                &d.g_ibs_cbs
                    .as_ref()?
                    .g_ibs_mun
                    .g_dev_trib
                    .as_ref()?
                    .v_dev_trib,
            )
        },
    },
    Total {
        codigo: ("W46-10", 1084),
        campo: "gIBSMun/vIBSMun",
        no_total: |t| t.g_ibs_mun_v_ibs_mun.as_deref(),
        no_item: |d| Some(&d.g_ibs_cbs.as_ref()?.g_ibs_mun.v_ibs_mun),
    },
    Total {
        codigo: ("W47-10", 1085),
        campo: "gIBS/vIBS",
        no_total: |t| t.g_ibs_v_ibs.as_deref(),
        no_item: |d| d.g_ibs_cbs.as_ref()?.v_ibs.as_deref(),
    },
    Total {
        codigo: ("W48-10", 1086),
        campo: "gIBS/vCredPres",
        no_total: |t| t.g_ibs_v_cred_pres.as_deref(),
        no_item: credito_presumido_ibs,
    },
    Total {
        codigo: ("W53-10", 1088),
        campo: "gCBS/vDif",
        no_total: |t| t.g_cbs_v_dif.as_deref(),
        no_item: |d| Some(&d.g_ibs_cbs.as_ref()?.g_cbs.g_dif.as_ref()?.v_dif),
    },
    Total {
        codigo: ("W54-10", 1089),
        campo: "gCBS/vDevTrib",
        no_total: |t| t.g_cbs_v_dev_trib.as_deref(),
        no_item: |d| Some(&d.g_ibs_cbs.as_ref()?.g_cbs.g_dev_trib.as_ref()?.v_dev_trib),
    },
    Total {
        codigo: ("W56-10", 1091),
        campo: "gCBS/vCBS",
        no_total: |t| t.g_cbs_v_cbs.as_deref(),
        no_item: |d| Some(&d.g_ibs_cbs.as_ref()?.g_cbs.v_cbs),
    },
    Total {
        codigo: ("W56a-10", 1087),
        campo: "gCBS/vCredPres",
        no_total: |t| t.g_cbs_v_cred_pres.as_deref(),
        no_item: |d| {
            let g = d.g_cred_pres_oper.as_ref()?.g_cbs_cred_pres.as_ref()?;
            g.v_cred_pres.as_deref()
        },
    },
    Total {
        codigo: ("W59f-10", 1176),
        campo: "gEstornoCred/vIBSEstCred",
        no_total: |t| t.g_estorno_cred_v_ibs_est_cred.as_deref(),
        no_item: |d| Some(&d.g_estorno_cred.as_ref()?.v_ibs_est_cred),
    },
    Total {
        codigo: ("W59g-10", 1177),
        campo: "gEstornoCred/vCBSEstCred",
        no_total: |t| t.g_estorno_cred_v_cbs_est_cred.as_deref(),
        no_item: |d| Some(&d.g_estorno_cred.as_ref()?.v_cbs_est_cred),
    },
];

const TOTAIS_DO_SIMPLES: &[Total] = &[
    Total {
        codigo: ("W59i-10", 1277),
        campo: "gTribSN/vIBSSN",
        no_total: |t| t.g_trib_sn_v_ibs_sn.as_deref(),
        no_item: |d| Some(&d.g_trib_sn.as_ref()?.g_ibs_sn.as_ref()?.valor),
    },
    Total {
        codigo: ("W59j-10", 1284),
        campo: "gTribSN/vCBSSN",
        no_total: |t| t.g_trib_sn_v_cbs_sn.as_deref(),
        no_item: |d| Some(&d.g_trib_sn.as_ref()?.g_cbs_sn.valor),
    },
];

/// Municípios de cada área incentivada, na ordem da regra UB66a-20.
const AREAS_INCENTIVADAS: [&[&str]; 6] = [
    &["1301902", "1302603", "1303569"],
    &["1304062"],
    &["1100106"],
    &["1400100", "1400159"],
    &["1600303", "1600600"],
    &["1200104", "1200252", "1200203"],
];

/// Armas, fumo, bebidas alcoólicas, automóveis e perfumaria, menos as posições 3303
/// a 3307, como na regra UB66a-20.
fn ncm_sem_incentivo(ncm: &str) -> bool {
    match ncm.get(..4).and_then(|p| p.parse::<u16>().ok()) {
        Some(3303..=3307) => false,
        Some(p) => matches!(p, 2203..=2208 | 8703) || matches!(p / 100, 24 | 33 | 93),
        None => false,
    }
}

fn credito_presumido_ibs(d: &IbsCbsData) -> Option<&str> {
    let g = d.g_cred_pres_oper.as_ref()?.g_ibs_cred_pres.as_ref()?;
    g.v_cred_pres.as_deref()
}

/// Crédito presumido que a regra UB54a-10 desconta do `vIBS`. Um código fora da
/// tabela não desconta nada.
fn credito_deduzido(d: &IbsCbsData) -> Result<i64> {
    let codigo = d.g_cred_pres_oper.as_ref().map(|g| g.c_cred_pres.as_str());
    let deduz = codigo.is_some_and(|c| credito_presumido(c).is_ok_and(|p| p.deduz_do_tributo));
    if deduz {
        opcional("vCredPres", credito_presumido_ibs(d))
    } else {
        Ok(0)
    }
}

/// Base vezes alíquota, em centavos.
pub(crate) fn parcela(base: i64, aliquota: Rate4) -> i64 {
    dividir(i128::from(base) * i128::from(aliquota.0), CEM_POR_CENTO) as i64
}

pub(crate) fn diferenca(
    campo: &str,
    informado: impl fmt::Display,
    esperado: impl fmt::Display,
) -> String {
    format!("{campo} é {informado}, mas o esperado é {esperado}")
}

fn gerar(nota: &InvoiceBuildData) -> Result<String> {
    fiscal_core::xml_builder::build_from_data(nota)
        .map(|r| r.xml)
        .map_err(|e| Erro::NotaInvalida(e.to_string()))
}

/// Valores de uma tag simples no XML gerado pelo `fiscal-core`.
fn valores_no_xml(xml: &str, tag: &'static str) -> Result<Vec<i64>> {
    let (abre, fecha) = (format!("<{tag}>"), format!("</{tag}>"));
    xml.split(&abre)
        .skip(1)
        .filter_map(|resto| resto.split_once(&fecha))
        .map(|(valor, _)| centavos(tag, valor))
        .collect()
}

fn aliquota(campo: &'static str, texto: &str) -> Result<Rate4> {
    numero(campo, texto, 3, 4).map(Rate4)
}

fn centavos(campo: &'static str, texto: &str) -> Result<i64> {
    numero(campo, texto, 13, 2)
}

/// Campo que, ausente, vale zero.
fn opcional(campo: &'static str, texto: Option<&str>) -> Result<i64> {
    texto.map_or(Ok(0), |t| centavos(campo, t))
}

/// Converte um decimal do leiaute em inteiro com `casas` decimais.
pub(crate) fn numero(
    campo: &'static str,
    texto: &str,
    inteiros: usize,
    casas: usize,
) -> Result<i64> {
    let (inteiro, decimais) = texto.split_once('.').unwrap_or((texto, ""));
    let valido = (1..=inteiros).contains(&inteiro.len())
        && decimais.len() <= casas
        && !texto.ends_with('.')
        && [inteiro, decimais]
            .iter()
            .all(|p| p.bytes().all(|b| b.is_ascii_digit()));
    valido
        .then(|| format!("{inteiro}{decimais:0<casas$}").parse().ok())
        .flatten()
        .ok_or_else(|| Erro::NumeroInvalido {
            campo,
            valor: texto.into(),
        })
}
