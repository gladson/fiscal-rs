//! Tabelas oficiais de CST, cClassTrib e cCredPres do IBS e da CBS.
//!
//! As tabelas são geradas por `dados/gerar.py` a partir das planilhas publicadas
//! no Portal da NF-e. [`FONTE_CLASSIFICACAO`] e [`FONTE_CREDITO_PRESUMIDO`] dizem
//! de que versão elas vieram, com o endereço e o SHA-256 de cada arquivo.
//!
//! Uma tabela nova pode sair a qualquer momento, e cada autorizador tem prazo para
//! adotá-la: o da v1.80 vai até 04/01/2027. Um código daqui pode ser recusado por
//! quem ainda usa a tabela anterior.

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;
use fiscal_core::types::{InvoiceBuildData, InvoiceModel, TaxRegime};

use crate::erro::{Erro, Result, Tributo};
use crate::vigencia::dia;

mod anexos;
mod catalogo;
#[cfg(feature = "serde")]
mod cff_json;
mod ind_oper;
// Uma linha por código: assim a diferença entre versões fica legível.
#[rustfmt::skip]
mod tabelas;

pub use anexos::{Anexo, TipoCodigoAnexo};
pub use catalogo::{CClassTribEntrada, CCredPresEntrada, CatalogoTributario, CstEntrada};
pub use ind_oper::{IndicadorOperacao, indicador_operacao};
pub use tabelas::{CCLASSTRIB, CCREDPRES, CST, FONTE_CLASSIFICACAO, FONTE_CREDITO_PRESUMIDO};

/// Planilha oficial de onde veio uma tabela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Fonte {
    /// Informe técnico e versão.
    pub documento: &'static str,
    /// Data de publicação no portal, como (ano, mês, dia).
    pub publicacao: (i16, i8, i8),
    /// Endereço do arquivo.
    pub url: &'static str,
    /// SHA-256 do arquivo.
    pub sha256: &'static str,
}

/// Grupo de campos do documento controlado por um indicador das tabelas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Grupo {
    /// `gIBSCBS`, tributação pela alíquota sobre a base.
    IbsCbs,
    /// `gIBSCBSMono`, tributação monofásica.
    IbsCbsMono,
    /// `gRed`, redução de alíquota.
    Reducao,
    /// `gDif`, diferimento.
    Diferimento,
    /// `gTransfCred`, transferência de crédito.
    TransferenciaCredito,
    /// `gCredPresIBSZFM`, crédito presumido de IBS na Zona Franca de Manaus.
    CreditoPresumidoIbsZfm,
    /// `gAjusteCompet`, ajuste de competência.
    AjusteCompetencia,
    /// Redução da base de cálculo (`ind_RedutorBC`).
    ReducaoBase,
    /// `gTribRegular`, tributação regular.
    TributacaoRegular,
    /// `gCredPresOper`, crédito presumido da operação.
    CreditoPresumidoOperacao,
    /// `gMonoPadrao`, monofasia padrão de combustível (`IndMonoVal`).
    MonofasiaPadrao,
    /// `gMonoReten`, monofasia com retenção.
    MonofasiaRetencao,
    /// `gMonoRet`, monofasia cobrada anteriormente.
    MonofasiaRetidaAnteriormente,
    /// `gMonoDif`, diferimento monofásico (`IndMonoDif`).
    MonofasiaDiferimento,
    /// Diferença do percentual de biocombustível (`ind_gpBioDiferenca`).
    DiferencaBiocombustivel,
    /// `gEstornoCred`, estorno de crédito.
    EstornoCredito,
}

/// O que a tabela diz sobre um grupo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Regra {
    /// O grupo deve ser informado.
    Exige,
    /// O grupo pode ser informado.
    Permite,
    /// O grupo não pode ser informado.
    Veda,
}

/// Documento fiscal que aceita ou não um código.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Documento {
    /// NF-e de alienação de bens imóveis.
    NfeAbi,
    /// NF-e, modelo 55.
    Nfe,
    /// NFC-e, modelo 65.
    Nfce,
    /// CT-e.
    Cte,
    /// CT-e OS.
    CteOs,
    /// BP-e.
    Bpe,
    /// BP-e TA.
    BpeTa,
    /// BP-e TM.
    BpeTm,
    /// NF3-e.
    Nf3e,
    /// NFS-e nacional.
    Nfse,
    /// NFS-e Via.
    NfseVia,
    /// NFCom.
    NfCom,
    /// NFAg.
    NfAg,
    /// NFGas.
    NfGas,
    /// Declaração de regimes específicos.
    Dere,
    /// DIR.
    Dir,
    /// Duimp.
    Duimp,
}

/// Coluna "Tipo de Alíquota" da tabela de cClassTrib.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum TipoAliquota {
    /// Alíquota padrão, a de [`Aliquotas::vigentes`](crate::Aliquotas::vigentes).
    Padrao,
    /// Uniforme do setor.
    UniformeSetorial,
    /// Uniforme nacional, de referência.
    UniformeNacional,
    /// Fixa.
    Fixa,
    /// Operação sem alíquota.
    SemAliquota,
}

/// Percentual de crédito presumido interpretado sem ponto flutuante.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PercentualCredPres {
    /// Percentual numérico fixo (ex.: `"7%"` vira `Rate4(70_000)`).
    Fixo(Rate4),
    /// Regra textual ou fórmula legal que depende do caso concreto.
    RegraTextual(String),
}

impl PercentualCredPres {
    /// Interpreta um percentual de crédito presumido a partir do texto oficial.
    ///
    /// Textos puramente numéricos (com ou sem `%`, usando `.` ou `,`) tornam-se
    /// [`Self::Fixo`]; fórmulas ou descrições viram [`Self::RegraTextual`].
    pub fn parse(texto: &str) -> Self {
        let limpo = texto.trim();
        let sem_pct = limpo.strip_suffix('%').unwrap_or(limpo).trim();
        if let Some(rate) = parse_percentual_fixo(sem_pct) {
            Self::Fixo(rate)
        } else {
            Self::RegraTextual(limpo.to_owned())
        }
    }
}

fn parse_percentual_fixo(texto: &str) -> Option<Rate4> {
    if texto.is_empty() {
        return None;
    }
    let (inteiro_str, fracao_str) = if let Some(pos) = texto.find(['.', ',']) {
        let (a, b) = texto.split_at(pos);
        let resto = &b[1..];
        if resto.contains(['.', ',']) {
            return None;
        }
        (a, resto)
    } else {
        (texto, "")
    };
    if (inteiro_str.is_empty() && fracao_str.is_empty())
        || !inteiro_str.bytes().all(|b| b.is_ascii_digit())
        || !fracao_str.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let inteiro: i128 = if inteiro_str.is_empty() {
        0
    } else {
        inteiro_str.parse().ok()?
    };
    let mut fracao_4: i128 = 0;
    let bytes = fracao_str.as_bytes();
    for i in 0..4 {
        let digito = bytes.get(i).map_or(0, |b| i128::from(b - b'0'));
        fracao_4 = fracao_4 * 10 + digito;
    }
    if bytes.get(4).is_some_and(|b| *b >= b'5') {
        fracao_4 += 1;
    }
    let total = inteiro.checked_mul(10_000)?.checked_add(fracao_4)?;
    (0..=1_000_000)
        .contains(&total)
        .then_some(Rate4(total as i64))
}

/// Linha da tabela de CST.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cst {
    /// Código de três dígitos.
    pub codigo: &'static str,
    /// Descrição oficial.
    pub descricao: &'static str,
    /// Grupos com indicador 1.
    pub grupos: &'static [Grupo],
    /// Data de publicação, como `(ano, mês, dia)`, quando informada.
    pub publicacao: Option<(i16, i8, i8)>,
    /// Primeiro dia de vigência no nível do CST, quando informado.
    pub inicio: Option<(i16, i8, i8)>,
    /// Último dia de vigência no nível do CST, quando informado.
    pub fim: Option<(i16, i8, i8)>,
}

/// Linha da tabela de cClassTrib.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CClassTrib {
    /// Código de seis dígitos. Os três primeiros são o CST.
    pub codigo: &'static str,
    /// Nome oficial.
    pub nome: &'static str,
    /// Nome reduzido, quando fornecido pela tabela.
    pub nome_reduzido: Option<&'static str>,
    /// Dispositivo da LC 214/2025, quando a tabela traz um.
    pub dispositivo: Option<&'static str>,
    /// Número do anexo da LC 214/2025 vinculado, quando houver.
    pub nro_anexo: Option<u32>,
    /// URL oficial da legislação de referência, quando houver.
    pub url_legislacao: Option<&'static str>,
    /// Que alíquota se aplica.
    pub tipo_aliquota: TipoAliquota,
    /// Redução da alíquota do IBS.
    pub reducao_ibs: Rate4,
    /// Redução da alíquota da CBS. Pode ser diferente da do IBS.
    pub reducao_cbs: Rate4,
    /// Grupos com indicador 1. Os do CST ficam em [`Cst::grupos`].
    pub grupos: &'static [Grupo],
    /// Receita bruta do Simples Nacional: 0 não é receita bruta; 1 interna; 2
    /// interna sem cálculo de IBS e CBS; 3 exportação direta; 4 exportação
    /// indireta; 5 mercado interno e exportação; 9 incompatível com o Simples.
    pub tp_rbsn: u8,
    /// Campo `indDoacao`: 0 vedado; 1 obrigatório; 2 obrigatório quando a doação
    /// é tributada pelo art. 6º, § 2º, I.
    pub tp_doacao: u8,
    /// Primeiro dia de vigência, como (ano, mês, dia).
    pub inicio: (i16, i8, i8),
    /// Último dia de vigência, incluído.
    pub fim: Option<(i16, i8, i8)>,
    /// Documentos que aceitam o código.
    pub documentos: &'static [Documento],
}

/// Linha da tabela de cCredPres.
///
/// Os percentuais ficam no texto oficial. Alguns são números ("7%"), outros são
/// regras escritas ou nomes de campos, e o crate não os interpreta.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CCredPres {
    /// Código de dois dígitos.
    pub codigo: &'static str,
    /// Descrição oficial.
    pub descricao: &'static str,
    /// Artigo da LC 214/2025.
    pub dispositivo: &'static str,
    /// Se o crédito é apropriado na própria nota.
    pub via_nota: bool,
    /// Se o crédito é apropriado por evento.
    pub via_evento: bool,
    /// Se o crédito é deduzido do valor do tributo do item.
    pub deduz_do_tributo: bool,
    /// Se há grupo de crédito presumido da CBS.
    pub grupo_cbs: bool,
    /// Se há grupo de crédito presumido do IBS.
    pub grupo_ibs: bool,
    /// Se é preciso declarar o pagamento do valor integral da operação.
    pub exige_declaracao_pagamento: bool,
    /// Percentual do crédito da CBS, no texto oficial.
    pub percentual_cbs: Option<&'static str>,
    /// Percentual do crédito do IBS, no texto oficial.
    pub percentual_ibs: Option<&'static str>,
    /// Redução do percentual do IBS na transição, no texto oficial.
    pub reducao_transicao_ibs: Option<&'static str>,
    /// Orientação sobre o cClassTrib da nota referenciada.
    pub nota_referenciada: &'static str,
    /// Primeiro dia de vigência na CBS, como (ano, mês, dia).
    pub inicio_cbs: Option<(i16, i8, i8)>,
    /// Último dia de vigência na CBS, incluído.
    pub fim_cbs: Option<(i16, i8, i8)>,
    /// Primeiro dia de vigência no IBS.
    pub inicio_ibs: Option<(i16, i8, i8)>,
    /// Último dia de vigência no IBS, incluído.
    pub fim_ibs: Option<(i16, i8, i8)>,
    /// Documentos que aceitam o código, na nota ou por evento.
    pub documentos: &'static [Documento],
}

/// Procura o cClassTrib e confere o CST e a vigência, como nas regras UB13-10,
/// UB14-10 e UB14-20 da NT 2025.002 v1.62.
///
/// ```
/// use fiscal_core::{FiscalDate, newtypes::Rate4};
/// use fiscal_ibscbs::classificacao::{Documento, classificar};
///
/// let data = FiscalDate::new(2027, 3, 1).unwrap();
/// let prouni = classificar("200", "200025", data)?;
/// assert_eq!(prouni.reducao_ibs, Rate4(600_000)); // 60%
/// assert_eq!(prouni.reducao_cbs, Rate4(1_000_000)); // 100%
/// assert!(prouni.aceita(Documento::Nfse));
/// # Ok::<(), fiscal_ibscbs::Erro>(())
/// ```
pub fn classificar(cst: &str, c_class_trib: &str, data: FiscalDate) -> Result<&'static CClassTrib> {
    if !CST.iter().any(|c| c.codigo == cst) {
        return Err(Erro::CstInexistente(cst.into()));
    }
    let classe = CCLASSTRIB
        .iter()
        .find(|c| c.codigo == c_class_trib)
        .ok_or_else(|| Erro::ClassificacaoInexistente(c_class_trib.into()))?;
    if !classe.codigo.starts_with(cst) {
        return Err(Erro::ClassificacaoIncompativel {
            cst: cst.into(),
            c_class_trib: classe.codigo,
        });
    }
    if !vigente(Some(classe.inicio), classe.fim, data) {
        return Err(Erro::ForaDeVigencia {
            codigo: classe.codigo,
            data,
        });
    }
    Ok(classe)
}

/// Procura o cCredPres. A vigência depende do tributo; veja
/// [`CCredPres::vigente`].
pub fn credito_presumido(codigo: &str) -> Result<&'static CCredPres> {
    CCREDPRES
        .iter()
        .find(|c| c.codigo == codigo)
        .ok_or_else(|| Erro::CreditoPresumidoInexistente(codigo.into()))
}

/// Ente federativo adquirente em compra governamental (`tpEnteGov`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum EnteGovernamental {
    /// `1` — União.
    Uniao,
    /// `2` — Estado.
    Estado,
    /// `3` — Distrito Federal.
    DistritoFederal,
    /// `4` — Município.
    Municipio,
}

impl EnteGovernamental {
    /// Código oficial de `tpEnteGov` no leiaute da NF-e.
    pub const fn codigo(self) -> &'static str {
        match self {
            Self::Uniao => "1",
            Self::Estado => "2",
            Self::DistritoFederal => "3",
            Self::Municipio => "4",
        }
    }

    /// Converte o código textual `"1"`..`"4"` em [`EnteGovernamental`].
    pub fn de_codigo(codigo: &str) -> Option<Self> {
        match codigo {
            "1" => Some(Self::Uniao),
            "2" => Some(Self::Estado),
            "3" => Some(Self::DistritoFederal),
            "4" => Some(Self::Municipio),
            _ => None,
        }
    }
}

/// Dados de compra governamental aplicados ao contexto da operação (`gCompraGov`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct CompraGovernamental {
    /// Ente federativo adquirente (`tpEnteGov`).
    pub ente: EnteGovernamental,
    /// Redutor aplicado à CBS (LC 214/2025, art. 472).
    pub redutor_cbs: Rate4,
    /// Redutor aplicado ao IBS, quando publicado.
    pub redutor_ibs: Option<Rate4>,
}

impl CompraGovernamental {
    /// Cria os parâmetros de compra governamental com o redutor da CBS.
    pub fn new(ente: EnteGovernamental, redutor_cbs: Rate4) -> Self {
        Self {
            ente,
            redutor_cbs,
            redutor_ibs: None,
        }
    }

    /// Define o redutor aplicável ao IBS, quando houver.
    pub fn com_redutor_ibs(mut self, redutor_ibs: Rate4) -> Self {
        self.redutor_ibs = Some(redutor_ibs);
        self
    }

    /// Redutor aplicável a um tributo específico.
    pub fn redutor_de(&self, tributo: Tributo) -> Rate4 {
        match tributo {
            Tributo::IbsUf | Tributo::IbsMun => self.redutor_ibs.unwrap_or(self.redutor_cbs),
            Tributo::Cbs => self.redutor_cbs,
        }
    }
}

/// Contexto operacional de um documento fiscal para avaliação de exceções das tabelas.
///
/// Unifica as exceções de finalidade (`finNFe`), tipo de nota de débito/crédito,
/// regime tributário e compra governamental (ex.: regras UB13-30 e UB26-20).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ContextoOperacao {
    /// Documento fiscal em emissão/conferência.
    pub documento: Documento,
    /// Finalidade da NF-e (`finNFe`: `1` normal, `2` complementar, `3` ajuste,
    /// `4` devolução, `5` crédito, `6` débito).
    pub finalidade: u8,
    /// Tipo de nota de débito (`tpNFDebito`), quando `finalidade == 6`.
    pub tp_nf_debito: Option<String>,
    /// Tipo de nota de crédito (`tpNFCredito`), quando `finalidade == 5`.
    pub tp_nf_credito: Option<String>,
    /// Regime tributário do emitente (`CRT`).
    pub regime: TaxRegime,
    /// Opção de regime IBS/CBS para optante do Simples (`tpRegimeIBSCBS`).
    pub tp_regime_ibs_cbs: Option<String>,
    /// Parâmetros de compra governamental (`gCompraGov`), quando presentes.
    pub compra_gov: Option<CompraGovernamental>,
}

impl Default for ContextoOperacao {
    fn default() -> Self {
        Self {
            documento: Documento::Nfe,
            finalidade: 1,
            tp_nf_debito: None,
            tp_nf_credito: None,
            regime: TaxRegime::Normal,
            tp_regime_ibs_cbs: None,
            compra_gov: None,
        }
    }
}

impl ContextoOperacao {
    /// Cria um contexto padrão para o documento informado.
    pub fn para_documento(documento: Documento) -> Self {
        Self {
            documento,
            ..Self::default()
        }
    }

    /// Monta o contexto a partir de uma [`InvoiceBuildData`] do `fiscal-core`.
    pub fn de_nota(nota: &InvoiceBuildData, redutor_compra_gov: Option<Rate4>) -> Self {
        let documento = if nota.model == InvoiceModel::Nfce {
            Documento::Nfce
        } else {
            Documento::Nfe
        };
        let compra_gov = nota.compra_gov.as_ref().and_then(|g| {
            let ente = EnteGovernamental::de_codigo(&g.tp_ente_gov)?;
            Some(CompraGovernamental::new(
                ente,
                redutor_compra_gov.unwrap_or_default(),
            ))
        });
        Self {
            documento,
            finalidade: nota.purpose_code.unwrap_or(1),
            tp_nf_debito: nota.tp_nf_debito.clone(),
            tp_nf_credito: nota.tp_nf_credito.clone(),
            regime: nota.issuer.tax_regime,
            tp_regime_ibs_cbs: nota.issuer.tp_regime_ibs_cbs.clone(),
            compra_gov,
        }
    }

    /// Informa se o emitente é do Simples Nacional sem opção por outro regime de IBS/CBS.
    pub fn simples_sem_opcao(&self) -> bool {
        self.regime == TaxRegime::SimplesNacional && self.tp_regime_ibs_cbs.is_none()
    }

    /// Informa se o contexto dispensa a obrigatoriedade de `gIBSCBS` (regra UB13-30).
    pub fn dispensa_g_ibs_cbs(&self) -> bool {
        self.finalidade == 4
            || matches!(self.tp_nf_credito.as_deref(), Some("03" | "06"))
            || matches!(self.tp_nf_debito.as_deref(), Some("07" | "09"))
            || self.simples_sem_opcao()
    }
}

pub(crate) fn aplicar_regra_no_contexto(
    regra_base: Regra,
    exige_ibs_cbs: bool,
    grupo: Grupo,
    ctx: &ContextoOperacao,
) -> Regra {
    match grupo {
        Grupo::IbsCbs if regra_base == Regra::Exige && ctx.dispensa_g_ibs_cbs() => Regra::Permite,
        // Compra governamental exige `gRed` mesmo quando o CST o veda (UB26-20/UB45-20/UB64-20).
        Grupo::Reducao if ctx.compra_gov.is_some() && exige_ibs_cbs => Regra::Exige,
        _ => regra_base,
    }
}

impl CClassTrib {
    /// Linha do CST a que o código pertence.
    pub fn cst(&self) -> &'static Cst {
        CST.iter()
            .find(|c| self.codigo.starts_with(c.codigo))
            .expect("o gerador só aceita cClassTrib com CST na tabela")
    }

    /// Se o código pode ser usado no documento.
    pub fn aceita(&self, documento: Documento) -> bool {
        self.documentos.contains(&documento)
    }

    /// O que as tabelas dizem sobre o grupo.
    ///
    /// É a regra geral. Para considerar exceções por finalidade da nota, regime do
    /// emitente ou compra governamental (como UB13-30 e UB26-20), use
    /// [`regra_no_contexto`](Self::regra_no_contexto).
    pub fn regra(&self, grupo: Grupo) -> Regra {
        if !self.grupos.contains(&grupo) && !self.cst().grupos.contains(&grupo) {
            Regra::Veda
        } else if grupo == Grupo::CreditoPresumidoOperacao {
            // Observação 2 da regra UB120-20: "permite, mas não exige".
            Regra::Permite
        } else {
            Regra::Exige
        }
    }

    /// Regra da tabela ajustada pelo [`ContextoOperacao`] (finalidade, regime e
    /// compra governamental).
    pub fn regra_no_contexto(&self, grupo: Grupo, ctx: &ContextoOperacao) -> Regra {
        let base = self.regra(grupo);
        let exige_ibs_cbs = self.regra(Grupo::IbsCbs) == Regra::Exige;
        aplicar_regra_no_contexto(base, exige_ibs_cbs, grupo, ctx)
    }

    /// Compara os grupos informados com [`regra`](Self::regra). Devolve cada
    /// grupo exigido que falta e cada grupo vedado que foi informado.
    pub fn conferir_grupos(&self, informados: &[Grupo]) -> Vec<(Grupo, Regra)> {
        let exigidos = self.cst().grupos.iter().chain(self.grupos);
        let faltando = exigidos.filter(|g| !informados.contains(g));
        faltando
            .map(|g| (*g, self.regra(*g)))
            .filter(|(_, regra)| *regra == Regra::Exige)
            .chain(
                informados
                    .iter()
                    .map(|g| (*g, self.regra(*g)))
                    .filter(|(_, regra)| *regra == Regra::Veda),
            )
            .collect()
    }
}

impl CCredPres {
    /// Se o crédito vale na data para o tributo.
    pub fn vigente(&self, tributo: Tributo, data: FiscalDate) -> bool {
        match tributo {
            Tributo::IbsUf | Tributo::IbsMun => vigente(self.inicio_ibs, self.fim_ibs, data),
            Tributo::Cbs => vigente(self.inicio_cbs, self.fim_cbs, data),
        }
    }

    /// Percentual da CBS interpretado como valor fixo ou regra textual.
    pub fn percentual_cbs_tipado(&self) -> Option<PercentualCredPres> {
        self.percentual_cbs.map(PercentualCredPres::parse)
    }

    /// Percentual do IBS interpretado como valor fixo ou regra textual.
    pub fn percentual_ibs_tipado(&self) -> Option<PercentualCredPres> {
        self.percentual_ibs.map(PercentualCredPres::parse)
    }

    /// Redução de transição do IBS interpretada como valor fixo ou regra textual.
    pub fn reducao_transicao_ibs_tipada(&self) -> Option<PercentualCredPres> {
        self.reducao_transicao_ibs.map(PercentualCredPres::parse)
    }
}

pub(crate) fn vigente(
    inicio: Option<(i16, i8, i8)>,
    fim: Option<(i16, i8, i8)>,
    data: FiscalDate,
) -> bool {
    let dia = dia(data);
    inicio.is_some_and(|i| i <= dia) && fim.is_none_or(|f| dia <= f)
}
