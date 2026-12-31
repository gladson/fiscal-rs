//! Catálogo tributário dinâmico ([`CatalogoTributario`]) com carga embarcada ou via
//! JSON oficial da API SVRS Conformidade Fácil (CFF).

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;

use super::anexos::{ANEXOS_EMBARCADOS, Anexo, buscar_por_nbs, buscar_por_ncm};
use super::ind_oper::{INDICADORES_EMBARCADOS, IndicadorOperacao};
use super::{
    CCLASSTRIB, CCREDPRES, CClassTrib, CCredPres, CST, ContextoOperacao, Cst, Documento, Grupo,
    PercentualCredPres, Regra, TipoAliquota, aplicar_regra_no_contexto, vigente,
};
use crate::erro::{Erro, Result, Tributo};

/// Registro de CST em um [`CatalogoTributario`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct CstEntrada {
    /// Código de três dígitos.
    pub codigo: String,
    /// Descrição oficial.
    pub descricao: String,
    /// Grupos com indicador 1.
    pub grupos: Vec<Grupo>,
    /// Data de publicação, como `(ano, mês, dia)`.
    pub publicacao: Option<(i16, i8, i8)>,
    /// Primeiro dia de vigência, quando informado no nível do CST.
    pub inicio: Option<(i16, i8, i8)>,
    /// Último dia de vigência, quando informado no nível do CST.
    pub fim: Option<(i16, i8, i8)>,
}

impl From<&Cst> for CstEntrada {
    fn from(c: &Cst) -> Self {
        Self {
            codigo: c.codigo.to_owned(),
            descricao: c.descricao.to_owned(),
            grupos: c.grupos.to_vec(),
            publicacao: c.publicacao,
            inicio: c.inicio,
            fim: c.fim,
        }
    }
}

impl CstEntrada {
    /// Informa se o CST está vigente na data quando possui vigência declarada.
    /// Sem vigência no nível do CST, devolve `true`.
    pub fn vigente(&self, data: FiscalDate) -> bool {
        if self.inicio.is_none() && self.fim.is_none() {
            return true;
        }
        let d = crate::vigencia::dia(data);
        self.inicio.is_none_or(|i| i <= d) && self.fim.is_none_or(|f| d <= f)
    }
}

/// Registro de `cClassTrib` em um [`CatalogoTributario`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct CClassTribEntrada {
    /// Código de seis dígitos. Os três primeiros identificam o CST.
    pub codigo: String,
    /// Código do CST associado (3 dígitos).
    pub cst: String,
    /// Nome oficial.
    pub nome: String,
    /// Nome reduzido, quando informado pela API CFF.
    pub nome_reduzido: Option<String>,
    /// Dispositivo da LC 214/2025, quando informado.
    pub dispositivo: Option<String>,
    /// Número do anexo da LC 214/2025 vinculado, quando houver.
    pub nro_anexo: Option<u32>,
    /// URL da legislação de referência, quando informada.
    pub url_legislacao: Option<String>,
    /// Tipo de alíquota aplicável.
    pub tipo_aliquota: TipoAliquota,
    /// Redução da alíquota do IBS.
    pub reducao_ibs: Rate4,
    /// Redução da alíquota da CBS.
    pub reducao_cbs: Rate4,
    /// Grupos específicos da classificação (além dos grupos do CST).
    pub grupos: Vec<Grupo>,
    /// Tipo de receita bruta do Simples Nacional (0..=5 ou 9).
    pub tp_rbsn: u8,
    /// Indicador de doação (`0`, `1` ou `2`).
    pub tp_doacao: u8,
    /// Data de publicação, como `(ano, mês, dia)`.
    pub publicacao: Option<(i16, i8, i8)>,
    /// Primeiro dia de vigência, como `(ano, mês, dia)`.
    pub inicio: (i16, i8, i8),
    /// Último dia de vigência, incluído.
    pub fim: Option<(i16, i8, i8)>,
    /// Documentos fiscais que aceitam o código.
    pub documentos: Vec<Documento>,
}

impl From<&CClassTrib> for CClassTribEntrada {
    fn from(c: &CClassTrib) -> Self {
        Self {
            codigo: c.codigo.to_owned(),
            cst: c.codigo[..3].to_owned(),
            nome: c.nome.to_owned(),
            nome_reduzido: c.nome_reduzido.map(str::to_owned),
            dispositivo: c.dispositivo.map(str::to_owned),
            nro_anexo: c.nro_anexo,
            url_legislacao: c.url_legislacao.map(str::to_owned),
            tipo_aliquota: c.tipo_aliquota,
            reducao_ibs: c.reducao_ibs,
            reducao_cbs: c.reducao_cbs,
            grupos: c.grupos.to_vec(),
            tp_rbsn: c.tp_rbsn,
            tp_doacao: c.tp_doacao,
            publicacao: None,
            inicio: c.inicio,
            fim: c.fim,
            documentos: c.documentos.to_vec(),
        }
    }
}

impl CClassTribEntrada {
    /// Informa se o código pode ser usado no documento fiscal.
    pub fn aceita(&self, documento: Documento) -> bool {
        self.documentos.contains(&documento)
    }

    /// Informa se a classificação está vigente na data.
    pub fn vigente(&self, data: FiscalDate) -> bool {
        vigente(Some(self.inicio), self.fim, data)
    }

    /// Aplica a regra geral da tabela considerando os grupos da classificação e do CST.
    pub fn regra_com_cst(&self, cst: &CstEntrada, grupo: Grupo) -> Regra {
        if !self.grupos.contains(&grupo) && !cst.grupos.contains(&grupo) {
            Regra::Veda
        } else if grupo == Grupo::CreditoPresumidoOperacao {
            Regra::Permite
        } else {
            Regra::Exige
        }
    }

    /// Aplica a regra da tabela considerando o [`ContextoOperacao`].
    pub fn regra_no_contexto_com_cst(
        &self,
        cst: &CstEntrada,
        grupo: Grupo,
        ctx: &ContextoOperacao,
    ) -> Regra {
        let base = self.regra_com_cst(cst, grupo);
        let exige_ibs_cbs = self.regra_com_cst(cst, Grupo::IbsCbs) == Regra::Exige;
        aplicar_regra_no_contexto(base, exige_ibs_cbs, grupo, ctx)
    }

    /// Compara os grupos informados com as regras da tabela para o par `(CST, cClassTrib)`.
    pub fn conferir_grupos_com_cst(
        &self,
        cst: &CstEntrada,
        informados: &[Grupo],
    ) -> Vec<(Grupo, Regra)> {
        let exigidos = cst.grupos.iter().chain(self.grupos.iter());
        let faltando = exigidos.filter(|g| !informados.contains(g));
        faltando
            .map(|g| (*g, self.regra_com_cst(cst, *g)))
            .filter(|(_, regra)| *regra == Regra::Exige)
            .chain(
                informados
                    .iter()
                    .map(|g| (*g, self.regra_com_cst(cst, *g)))
                    .filter(|(_, regra)| *regra == Regra::Veda),
            )
            .collect()
    }
}

/// Registro de `cCredPres` em um [`CatalogoTributario`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct CCredPresEntrada {
    /// Código de dois dígitos.
    pub codigo: String,
    /// Descrição oficial.
    pub descricao: String,
    /// Dispositivo legal.
    pub dispositivo: String,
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
    /// Se exige declaração de pagamento integral.
    pub exige_declaracao_pagamento: bool,
    /// Percentual da CBS no texto original.
    pub percentual_cbs: Option<String>,
    /// Percentual do IBS no texto original.
    pub percentual_ibs: Option<String>,
    /// Redução do percentual do IBS na transição, no texto original.
    pub reducao_transicao_ibs: Option<String>,
    /// Orientação sobre o `cClassTrib` da nota referenciada.
    pub nota_referenciada: String,
    /// Primeiro dia de vigência na CBS.
    pub inicio_cbs: Option<(i16, i8, i8)>,
    /// Último dia de vigência na CBS, incluído.
    pub fim_cbs: Option<(i16, i8, i8)>,
    /// Primeiro dia de vigência no IBS.
    pub inicio_ibs: Option<(i16, i8, i8)>,
    /// Último dia de vigência no IBS, incluído.
    pub fim_ibs: Option<(i16, i8, i8)>,
    /// Documentos fiscais que aceitam o código.
    pub documentos: Vec<Documento>,
}

impl From<&CCredPres> for CCredPresEntrada {
    fn from(c: &CCredPres) -> Self {
        Self {
            codigo: c.codigo.to_owned(),
            descricao: c.descricao.to_owned(),
            dispositivo: c.dispositivo.to_owned(),
            via_nota: c.via_nota,
            via_evento: c.via_evento,
            deduz_do_tributo: c.deduz_do_tributo,
            grupo_cbs: c.grupo_cbs,
            grupo_ibs: c.grupo_ibs,
            exige_declaracao_pagamento: c.exige_declaracao_pagamento,
            percentual_cbs: c.percentual_cbs.map(str::to_owned),
            percentual_ibs: c.percentual_ibs.map(str::to_owned),
            reducao_transicao_ibs: c.reducao_transicao_ibs.map(str::to_owned),
            nota_referenciada: c.nota_referenciada.to_owned(),
            inicio_cbs: c.inicio_cbs,
            fim_cbs: c.fim_cbs,
            inicio_ibs: c.inicio_ibs,
            fim_ibs: c.fim_ibs,
            documentos: c.documentos.to_vec(),
        }
    }
}

impl CCredPresEntrada {
    /// Informa se o crédito vale na data para o tributo.
    pub fn vigente(&self, tributo: Tributo, data: FiscalDate) -> bool {
        match tributo {
            Tributo::IbsUf | Tributo::IbsMun => vigente(self.inicio_ibs, self.fim_ibs, data),
            Tributo::Cbs => vigente(self.inicio_cbs, self.fim_cbs, data),
        }
    }

    /// Informa se o crédito pode ser utilizado no documento fiscal.
    pub fn aceita(&self, documento: Documento) -> bool {
        self.documentos.contains(&documento)
    }

    /// Percentual da CBS interpretado como valor fixo ou regra textual.
    pub fn percentual_cbs_tipado(&self) -> Option<PercentualCredPres> {
        self.percentual_cbs
            .as_deref()
            .map(PercentualCredPres::parse)
    }

    /// Percentual do IBS interpretado como valor fixo ou regra textual.
    pub fn percentual_ibs_tipado(&self) -> Option<PercentualCredPres> {
        self.percentual_ibs
            .as_deref()
            .map(PercentualCredPres::parse)
    }

    /// Redução de transição do IBS interpretada como valor fixo ou regra textual.
    pub fn reducao_transicao_ibs_tipada(&self) -> Option<PercentualCredPres> {
        self.reducao_transicao_ibs
            .as_deref()
            .map(PercentualCredPres::parse)
    }
}

/// Catálogo completo de tabelas tributárias do IBS e da CBS.
///
/// Pode ser carregado a partir das tabelas embarcadas ([`Self::embarcado`]) ou
/// atualizado em tempo de execução a partir dos JSONs oficiais da API SVRS
/// Conformidade Fácil ([`Self::de_cff_json`], com feature `serde`), sem qualquer
/// acesso à rede dentro de `fiscal-ibscbs`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CatalogoTributario {
    csts: Vec<CstEntrada>,
    classificacoes: Vec<CClassTribEntrada>,
    creditos_presumidos: Vec<CCredPresEntrada>,
    anexos: Vec<Anexo>,
    indicadores_operacao: Vec<IndicadorOperacao>,
}

impl Default for CatalogoTributario {
    fn default() -> Self {
        Self::embarcado()
    }
}

impl CatalogoTributario {
    /// Carrega o catálogo com todas as tabelas estáticas embarcadas no crate.
    pub fn embarcado() -> Self {
        Self {
            csts: CST.iter().map(CstEntrada::from).collect(),
            classificacoes: CCLASSTRIB.iter().map(CClassTribEntrada::from).collect(),
            creditos_presumidos: CCREDPRES.iter().map(CCredPresEntrada::from).collect(),
            anexos: ANEXOS_EMBARCADOS.iter().map(Anexo::from).collect(),
            indicadores_operacao: INDICADORES_EMBARCADOS
                .iter()
                .map(IndicadorOperacao::from)
                .collect(),
        }
    }

    /// Constrói um catálogo a partir de coleções explícitas.
    pub fn novo(
        csts: Vec<CstEntrada>,
        classificacoes: Vec<CClassTribEntrada>,
        creditos_presumidos: Vec<CCredPresEntrada>,
        anexos: Vec<Anexo>,
        indicadores_operacao: Vec<IndicadorOperacao>,
    ) -> Self {
        Self {
            csts,
            classificacoes,
            creditos_presumidos,
            anexos,
            indicadores_operacao,
        }
    }

    /// Deserializa os JSONs oficiais dos 4 endpoints da API SVRS Conformidade Fácil
    /// (`classTrib`, `credPresumido`, `anexos`, `indOper`), convertendo percentuais
    /// decimais diretamente para [`Rate4`] sem ponto flutuante.
    ///
    /// Quando `cred_pres_json`, `anexos_json` ou `ind_oper_json` for `None`, o
    /// catálogo mantém a respectiva tabela embarcada.
    #[cfg(feature = "serde")]
    pub fn de_cff_json(
        class_trib_json: &str,
        cred_pres_json: Option<&str>,
        anexos_json: Option<&str>,
        ind_oper_json: Option<&str>,
    ) -> Result<Self> {
        super::cff_json::carregar_catalogo(
            class_trib_json,
            cred_pres_json,
            anexos_json,
            ind_oper_json,
        )
    }

    /// Lista de CSTs carregados.
    pub fn csts(&self) -> &[CstEntrada] {
        &self.csts
    }

    /// Lista de classificações tributárias (`cClassTrib`) carregadas.
    pub fn classificacoes(&self) -> &[CClassTribEntrada] {
        &self.classificacoes
    }

    /// Lista de códigos de crédito presumido (`cCredPres`) carregados.
    pub fn creditos_presumidos(&self) -> &[CCredPresEntrada] {
        &self.creditos_presumidos
    }

    /// Lista de itens de anexos (NCM/NBS) carregados.
    pub fn anexos(&self) -> &[Anexo] {
        &self.anexos
    }

    /// Lista de indicadores dos locais de operação (`cIndOp`) carregados.
    pub fn indicadores_operacao(&self) -> &[IndicadorOperacao] {
        &self.indicadores_operacao
    }

    /// Consulta um CST pelo código de 3 dígitos.
    pub fn cst(&self, codigo: &str) -> Result<&CstEntrada> {
        self.csts
            .iter()
            .find(|c| c.codigo == codigo)
            .ok_or_else(|| Erro::CstInexistente(codigo.into()))
    }

    /// Procura o `cClassTrib` conferindo existência do CST, pertencimento e vigência
    /// tanto do CST (quando declarada) quanto da classificação.
    pub fn classificar(
        &self,
        cst: &str,
        c_class_trib: &str,
        data: FiscalDate,
    ) -> Result<&CClassTribEntrada> {
        let cst_entrada = self.cst(cst)?;
        if !cst_entrada.vigente(data) {
            return Err(Erro::CatalogoForaDeVigencia {
                codigo: cst_entrada.codigo.clone(),
                data,
            });
        }
        let classe = self
            .classificacoes
            .iter()
            .find(|c| c.codigo == c_class_trib)
            .ok_or_else(|| Erro::ClassificacaoInexistente(c_class_trib.into()))?;
        if classe.cst != cst && !classe.codigo.starts_with(cst) {
            return Err(Erro::CatalogoClassificacaoIncompativel {
                cst: cst.into(),
                c_class_trib: classe.codigo.clone(),
            });
        }
        if !classe.vigente(data) {
            return Err(Erro::CatalogoForaDeVigencia {
                codigo: classe.codigo.clone(),
                data,
            });
        }
        Ok(classe)
    }

    /// Consulta a regra geral da tabela para uma classificação e grupo.
    pub fn regra(&self, classe: &CClassTribEntrada, grupo: Grupo) -> Regra {
        match self.cst(&classe.cst) {
            Ok(cst) => classe.regra_com_cst(cst, grupo),
            Err(_) => {
                if !classe.grupos.contains(&grupo) {
                    Regra::Veda
                } else if grupo == Grupo::CreditoPresumidoOperacao {
                    Regra::Permite
                } else {
                    Regra::Exige
                }
            }
        }
    }

    /// Consulta a regra da tabela ajustada pelo [`ContextoOperacao`].
    pub fn regra_no_contexto(
        &self,
        classe: &CClassTribEntrada,
        grupo: Grupo,
        ctx: &ContextoOperacao,
    ) -> Regra {
        let base = self.regra(classe, grupo);
        let exige_ibs_cbs = self.regra(classe, Grupo::IbsCbs) == Regra::Exige;
        aplicar_regra_no_contexto(base, exige_ibs_cbs, grupo, ctx)
    }

    /// Procura um código de crédito presumido (`cCredPres`).
    pub fn credito_presumido(&self, codigo: &str) -> Result<&CCredPresEntrada> {
        self.creditos_presumidos
            .iter()
            .find(|c| c.codigo == codigo)
            .ok_or_else(|| Erro::CreditoPresumidoInexistente(codigo.into()))
    }

    /// Busca itens vigentes de anexos por prefixo NCM (2, 4, 6 ou 8 dígitos),
    /// retornando também condições e exceções associadas.
    pub fn anexos_por_ncm(&self, ncm: &str, data: FiscalDate) -> Vec<&Anexo> {
        buscar_por_ncm(&self.anexos, ncm, data)
    }

    /// Busca itens vigentes de anexos por código NBS (9 dígitos ou prefixo),
    /// retornando também condições e exceções associadas.
    pub fn anexos_por_nbs(&self, nbs: &str, data: FiscalDate) -> Vec<&Anexo> {
        buscar_por_nbs(&self.anexos, nbs, data)
    }

    /// Lista os itens vigentes de um anexo específico (ex.: Anexo 1 = Cesta Básica).
    pub fn anexos_por_numero(&self, nro_anexo: u32, data: FiscalDate) -> Vec<&Anexo> {
        self.anexos
            .iter()
            .filter(|a| a.nro_anexo == nro_anexo && a.vigente(data))
            .collect()
    }

    /// Consulta um indicador de local de operação (`cIndOp`) pelo código de 6 dígitos.
    pub fn indicador_operacao(&self, codigo: &str) -> Result<&IndicadorOperacao> {
        self.indicadores_operacao
            .iter()
            .find(|i| i.codigo == codigo)
            .ok_or_else(|| Erro::IndicadorOperacaoInexistente(codigo.into()))
    }

    /// Consulta um `cIndOp` verificando se está vigente na data informada.
    pub fn indicador_operacao_vigente(
        &self,
        codigo: &str,
        data: FiscalDate,
    ) -> Result<&IndicadorOperacao> {
        let ind = self.indicador_operacao(codigo)?;
        if !ind.vigente(data) {
            return Err(Erro::CatalogoForaDeVigencia {
                codigo: ind.codigo.clone(),
                data,
            });
        }
        Ok(ind)
    }
}
