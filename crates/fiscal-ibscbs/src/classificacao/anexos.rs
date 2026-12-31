//! Tabela e consulta de Anexos da LC 214/2025 (NCM e NBS).
//!
//! Cada registro vincula um código NCM (2, 4, 6 ou 8 dígitos) ou NBS (9 dígitos)
//! a um anexo legal, preservando condições, exceções e período de vigência.
//! A base embarcada reúne referências oficiais verificadas da LC 214/2025 e pode
//! ser substituída em tempo de execução pela tabela completa do portal SVRS CFF
//! via [`CatalogoTributario::de_cff_json`](super::CatalogoTributario::de_cff_json).

use fiscal_core::FiscalDate;

use super::vigente;

/// Tipo de código fiscal associado a um item de anexo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum TipoCodigoAnexo {
    /// Nomenclatura Comum do Mercosul (prefixos de 2, 4, 6 ou 8 dígitos).
    Ncm,
    /// Nomenclatura Brasileira de Serviços (até 9 dígitos).
    Nbs,
}

/// Item de um Anexo da LC 214/2025 (consulta oficial SVRS CFF `anexos`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Anexo {
    /// Código interno do produto ou serviço na API CFF, quando informado.
    pub cod_int_prod_serv: Option<String>,
    /// Número do anexo (ex.: `1` a `15` ou anexos especiais como `90111`).
    pub nro_anexo: u32,
    /// Descrição do anexo.
    pub desc_anexo: String,
    /// Número do item no anexo da lei complementar.
    pub nro_item_anexo_lei: String,
    /// Descrição do item no anexo.
    pub desc_item_anexo: String,
    /// Código NCM (2, 4, 6 ou 8 dígitos) ou NBS (9 dígitos), apenas dígitos.
    pub cod_ncm_nbs: String,
    /// Indica se o código é NCM ou NBS.
    pub tipo_codigo: TipoCodigoAnexo,
    /// Tipo de permissão retornado pela API CFF, quando informado.
    pub tipo_permissao: Option<String>,
    /// Condição legal para aplicação do benefício, quando houver.
    pub desc_condicao: Option<String>,
    /// Exceção legal associada ao item, quando houver.
    pub desc_excecao: Option<String>,
    /// Observações complementares, quando houver.
    pub observacao: Option<String>,
    /// Primeiro dia de vigência, como `(ano, mês, dia)`.
    pub inicio: (i16, i8, i8),
    /// Último dia de vigência, incluído.
    pub fim: Option<(i16, i8, i8)>,
}

/// Registro estático embarcado de um item de anexo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AnexoEstatico {
    pub nro_anexo: u32,
    pub desc_anexo: &'static str,
    pub nro_item_anexo_lei: &'static str,
    pub desc_item_anexo: &'static str,
    pub cod_ncm_nbs: &'static str,
    pub tipo_codigo: TipoCodigoAnexo,
    pub desc_condicao: Option<&'static str>,
    pub desc_excecao: Option<&'static str>,
    pub inicio: (i16, i8, i8),
    pub fim: Option<(i16, i8, i8)>,
}

impl From<&AnexoEstatico> for Anexo {
    fn from(e: &AnexoEstatico) -> Self {
        Self {
            cod_int_prod_serv: None,
            nro_anexo: e.nro_anexo,
            desc_anexo: e.desc_anexo.to_owned(),
            nro_item_anexo_lei: e.nro_item_anexo_lei.to_owned(),
            desc_item_anexo: e.desc_item_anexo.to_owned(),
            cod_ncm_nbs: e.cod_ncm_nbs.to_owned(),
            tipo_codigo: e.tipo_codigo,
            tipo_permissao: None,
            desc_condicao: e.desc_condicao.map(str::to_owned),
            desc_excecao: e.desc_excecao.map(str::to_owned),
            observacao: None,
            inicio: e.inicio,
            fim: e.fim,
        }
    }
}

impl Anexo {
    /// Cria um registro de anexo com os campos obrigatórios.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        nro_anexo: u32,
        desc_anexo: impl Into<String>,
        nro_item_anexo_lei: impl Into<String>,
        desc_item_anexo: impl Into<String>,
        cod_ncm_nbs: impl Into<String>,
        tipo_codigo: TipoCodigoAnexo,
        inicio: (i16, i8, i8),
    ) -> Self {
        Self {
            cod_int_prod_serv: None,
            nro_anexo,
            desc_anexo: desc_anexo.into(),
            nro_item_anexo_lei: nro_item_anexo_lei.into(),
            desc_item_anexo: desc_item_anexo.into(),
            cod_ncm_nbs: somente_digitos(&cod_ncm_nbs.into()),
            tipo_codigo,
            tipo_permissao: None,
            desc_condicao: None,
            desc_excecao: None,
            observacao: None,
            inicio,
            fim: None,
        }
    }

    /// Informa se o item do anexo está vigente na data informada.
    pub fn vigente(&self, data: FiscalDate) -> bool {
        vigente(Some(self.inicio), self.fim, data)
    }

    /// Informa se há exceção legal descrita para este item.
    pub fn possui_excecao(&self) -> bool {
        self.desc_excecao
            .as_deref()
            .is_some_and(|e| !e.trim().is_empty())
    }

    /// Verifica se o item corresponde ao NCM consultado por prefixo de 2, 4, 6 ou 8 dígitos.
    pub fn corresponde_ncm(&self, ncm: &str) -> bool {
        if self.tipo_codigo != TipoCodigoAnexo::Ncm {
            return false;
        }
        let consulta = somente_digitos(ncm);
        let codigo = somente_digitos(&self.cod_ncm_nbs);
        if !matches!(consulta.len(), 2 | 4 | 6 | 8) || !matches!(codigo.len(), 2 | 4 | 6 | 8) {
            return false;
        }
        consulta.starts_with(&codigo)
    }

    /// Verifica se o item corresponde ao NBS consultado (até 9 dígitos).
    pub fn corresponde_nbs(&self, nbs: &str) -> bool {
        if self.tipo_codigo != TipoCodigoAnexo::Nbs {
            return false;
        }
        let consulta = somente_digitos(nbs);
        let codigo = somente_digitos(&self.cod_ncm_nbs);
        if consulta.is_empty() || consulta.len() > 9 || codigo.is_empty() || codigo.len() > 9 {
            return false;
        }
        consulta.starts_with(&codigo)
    }
}

/// Remove pontos, traços e espaços de códigos NCM/NBS.
pub(crate) fn somente_digitos(texto: &str) -> String {
    texto.chars().filter(char::is_ascii_digit).collect()
}

/// Busca itens vigentes de anexos por prefixo NCM (2, 4, 6 ou 8 dígitos),
/// ordenados do prefixo mais específico para o mais genérico.
pub(crate) fn buscar_por_ncm<'a>(
    anexos: &'a [Anexo],
    ncm: &str,
    data: FiscalDate,
) -> Vec<&'a Anexo> {
    let mut achados: Vec<&'a Anexo> = anexos
        .iter()
        .filter(|a| a.vigente(data) && a.corresponde_ncm(ncm))
        .collect();
    achados.sort_by(|a, b| {
        b.cod_ncm_nbs
            .len()
            .cmp(&a.cod_ncm_nbs.len())
            .then_with(|| a.nro_anexo.cmp(&b.nro_anexo))
            .then_with(|| a.nro_item_anexo_lei.cmp(&b.nro_item_anexo_lei))
    });
    achados
}

/// Busca itens vigentes de anexos por código NBS (9 dígitos ou prefixo),
/// ordenados do código mais específico para o mais genérico.
pub(crate) fn buscar_por_nbs<'a>(
    anexos: &'a [Anexo],
    nbs: &str,
    data: FiscalDate,
) -> Vec<&'a Anexo> {
    let mut achados: Vec<&'a Anexo> = anexos
        .iter()
        .filter(|a| a.vigente(data) && a.corresponde_nbs(nbs))
        .collect();
    achados.sort_by(|a, b| {
        b.cod_ncm_nbs
            .len()
            .cmp(&a.cod_ncm_nbs.len())
            .then_with(|| a.nro_anexo.cmp(&b.nro_anexo))
            .then_with(|| a.nro_item_anexo_lei.cmp(&b.nro_item_anexo_lei))
    });
    achados
}

/// Subconjunto embarcado de itens oficiais dos Anexos da LC 214/2025.
///
/// Para a relação integral de NCM/NBS atualizada periodicamente pela SVRS,
/// carregue o JSON do endpoint `anexos` em [`CatalogoTributario::de_cff_json`](super::CatalogoTributario::de_cff_json).
pub(crate) const ANEXOS_EMBARCADOS: &[AnexoEstatico] = &[
    // Anexo I — Cesta Básica Nacional de Alimentos (LC 214/2025, art. 125 — redução 100%)
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "1",
        desc_item_anexo: "Arroz",
        cod_ncm_nbs: "1006",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinado à alimentação humana"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "2",
        desc_item_anexo: "Leite fluido pasteurizado ou industrializado, na forma de ultrapasteurizado, leite em pó, integral, semidesnatado ou desnatado e fórmulas infantis definidas por previsão legal específica",
        cod_ncm_nbs: "0401",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinado à alimentação humana"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "2",
        desc_item_anexo: "Leite em pó integral, semidesnatado ou desnatado",
        cod_ncm_nbs: "0402",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinado à alimentação humana"),
        desc_excecao: Some("Exceto leite condensado e doce de leite"),
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "3",
        desc_item_anexo: "Manteiga",
        cod_ncm_nbs: "04051000",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinada à alimentação humana"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "5",
        desc_item_anexo: "Feijões",
        cod_ncm_nbs: "071333",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinados à alimentação humana"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "7",
        desc_item_anexo: "Café",
        cod_ncm_nbs: "0901",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinado à alimentação humana"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "11",
        desc_item_anexo: "Açúcar",
        cod_ncm_nbs: "1701",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinado à alimentação humana"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "13",
        desc_item_anexo: "Farinha de trigo",
        cod_ncm_nbs: "11010010",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinada à alimentação humana"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 1,
        desc_anexo: "Cesta Básica Nacional de Alimentos",
        nro_item_anexo_lei: "15",
        desc_item_anexo: "Pão comum",
        cod_ncm_nbs: "19059090",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some(
            "Apenas pão francês/comum contendo farinha de trigo, fermento, água e sal",
        ),
        desc_excecao: Some("Exceto panetones, bolos e pães especiais"),
        inicio: (2026, 1, 1),
        fim: None,
    },
    // Anexo II — Serviços de Educação (LC 214/2025, art. 129 — redução 60%)
    AnexoEstatico {
        nro_anexo: 2,
        desc_anexo: "Serviços de Educação",
        nro_item_anexo_lei: "1",
        desc_item_anexo: "Serviços de educação infantil, ensino fundamental e ensino médio",
        cod_ncm_nbs: "122011000",
        tipo_codigo: TipoCodigoAnexo::Nbs,
        desc_condicao: Some("Ensino regular conforme LDB"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    // Anexo III — Serviços de Saúde Humana (LC 214/2025, art. 130 — redução 60%)
    AnexoEstatico {
        nro_anexo: 3,
        desc_anexo: "Serviços de Saúde Humana",
        nro_item_anexo_lei: "1",
        desc_item_anexo: "Serviços hospitalares e médicos",
        cod_ncm_nbs: "123011000",
        tipo_codigo: TipoCodigoAnexo::Nbs,
        desc_condicao: Some("Prestados por estabelecimento ou profissional habilitado"),
        desc_excecao: Some("Exceto procedimentos estéticos sem finalidade terapêutica"),
        inicio: (2026, 1, 1),
        fim: None,
    },
    // Anexo VII — Alimentos destinados ao consumo humano (LC 214/2025, art. 135 — redução 60%)
    AnexoEstatico {
        nro_anexo: 7,
        desc_anexo: "Alimentos Destinados ao Consumo Humano",
        nro_item_anexo_lei: "1",
        desc_item_anexo: "Crustáceos e moluscos",
        cod_ncm_nbs: "0306",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinados ao consumo humano"),
        desc_excecao: Some("Exceto lagostas e lagostins"),
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 7,
        desc_anexo: "Alimentos Destinados ao Consumo Humano",
        nro_item_anexo_lei: "2",
        desc_item_anexo: "Leite fermentado, bebidas e compostos lácteos",
        cod_ncm_nbs: "0403",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Destinados ao consumo humano"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    // Anexo VIII — Produtos de Higiene Pessoal e Limpeza (LC 214/2025, art. 136 — redução 60%)
    AnexoEstatico {
        nro_anexo: 8,
        desc_anexo: "Produtos de Higiene Pessoal e Limpeza",
        nro_item_anexo_lei: "1",
        desc_item_anexo: "Sabões de toucador",
        cod_ncm_nbs: "34011190",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Uso em higiene pessoal"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    // Anexo XV — Produtos Hortícolas, Frutas e Ovos (LC 214/2025, art. 148 — redução 100%)
    AnexoEstatico {
        nro_anexo: 15,
        desc_anexo: "Produtos Hortícolas, Frutas e Ovos",
        nro_item_anexo_lei: "1",
        desc_item_anexo: "Ovos frescos de aves",
        cod_ncm_nbs: "04072100",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("In natura"),
        desc_excecao: None,
        inicio: (2026, 1, 1),
        fim: None,
    },
    AnexoEstatico {
        nro_anexo: 15,
        desc_anexo: "Produtos Hortícolas, Frutas e Ovos",
        nro_item_anexo_lei: "2",
        desc_item_anexo: "Frutas frescas do capítulo 08",
        cod_ncm_nbs: "08",
        tipo_codigo: TipoCodigoAnexo::Ncm,
        desc_condicao: Some("Produtos in natura destinados à alimentação humana"),
        desc_excecao: Some("Exceto frutas secas ou conservadas fora das hipóteses legais"),
        inicio: (2026, 1, 1),
        fim: None,
    },
];
