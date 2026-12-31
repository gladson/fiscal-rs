//! Bloco `<rodo>` — modal rodoviário do MDF-e 3.00.

use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

/// Identificação de participante (contratante ou responsável pelo pagamento)
/// que aceita CPF, CNPJ ou identificador estrangeiro conforme XSD 3.00.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum DocParticipante {
    /// `CPF` — 11 dígitos.
    Cpf(String),
    /// `CNPJ` — 14 caracteres.
    Cnpj(String),
    /// `idEstrangeiro` — identificador estrangeiro (2 a 20 caracteres).
    IdEstrangeiro(String),
}

impl DocParticipante {
    /// Constrói um documento CPF.
    pub fn cpf(v: impl Into<String>) -> Self {
        Self::Cpf(v.into())
    }

    /// Constrói um documento CNPJ.
    pub fn cnpj(v: impl Into<String>) -> Self {
        Self::Cnpj(v.into())
    }

    /// Constrói um identificador estrangeiro.
    pub fn id_estrangeiro(v: impl Into<String>) -> Self {
        Self::IdEstrangeiro(v.into())
    }
}

/// `rodo` — bloco do modal rodoviário.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Rodo {
    /// `infANTT` — informações para a agência reguladora (ANTT).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_antt: Option<InfAntt>,
    /// `veicTracao` — dados do veículo de tração.
    pub veic_tracao: VeicTracao,
    /// `veicReboque` — dados dos veículos de reboque (0 a 3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub veic_reboque: Vec<VeicReboque>,
    /// `codAgPorto` — código de agendamento no porto (0 a 16 caracteres, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cod_ag_porto: Option<String>,
    /// `lacRodo` — números dos lacres rodoviários (`<lacRodo><nLacre>`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lac_rodo: Vec<String>,
}

/// `infANTT` — grupo de informações para a ANTT no modal rodoviário.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfAntt {
    /// `RNTRC` — Registro Nacional de Transportadores Rodoviários de Carga (8 dígitos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rntrc: Option<String>,
    /// `infCIOT` — códigos CIOT da operação de transporte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_ciot: Vec<InfCiot>,
    /// `valePed` — informações de Vale-Pedágio obrigatório (Lei 10.209/2001).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vale_ped: Option<ValePed>,
    /// `infContratante` — contratantes do serviço de transporte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_contratante: Vec<InfContratante>,
    /// `infPag` — informações do pagamento do contrato de transporte.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_pag: Vec<InfPag>,
}

/// `infContratante` — contratante do serviço de transporte.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfContratante {
    /// `xNome` — razão social ou nome do contratante (2 a 60 caracteres, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_nome: Option<String>,
    /// Documento do contratante (`CPF`, `CNPJ` ou `idEstrangeiro`).
    pub doc: DocParticipante,
    /// `infContrato` — dados do contrato de prestação continuada (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_contrato: Option<InfContrato>,
}

/// `infContrato` — dados do contrato entre transportador e contratante.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfContrato {
    /// `NroContrato` — número do contrato (2 a 20 caracteres).
    pub nro_contrato: String,
    /// `vContratoGlobal` — valor global do contrato em decimal exato (ex.: `"5000.00"`).
    pub v_contrato_global: String,
}

/// `infPag` — informações do pagamento do contrato de transporte.
///
/// Reutilizado também nos eventos `110116` (Pagamento Operação) e
/// `110118` (Alteração do Pagamento do Serviço).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfPag {
    /// `xNome` — razão social ou nome do responsável pelo pagamento (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_nome: Option<String>,
    /// Documento do responsável pelo pagamento (`CPF`, `CNPJ` ou `idEstrangeiro`).
    pub doc: DocParticipante,
    /// `Comp` — componentes do pagamento do contrato (ao menos um).
    pub comp: Vec<CompPag>,
    /// `vContrato` — valor total do contrato em decimal exato (ex.: `"1250.00"`).
    pub v_contrato: String,
    /// `indAltoDesemp` — indicador de operação de transporte de alto desempenho (`"1"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_alto_desemp: Option<String>,
    /// `indPag` — indicador da forma de pagamento: `"0"` à vista, `"1"` à prazo.
    pub ind_pag: String,
    /// `vAdiant` — valor do adiantamento em decimal exato (apenas pagamento à prazo, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_adiant: Option<String>,
    /// `indAntecipaAdiant` — indicador de autorização para antecipar o adiantamento (`"1"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_antecipa_adiant: Option<String>,
    /// `infPrazo` — parcelas do pagamento à prazo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_prazo: Vec<InfPrazo>,
    /// `tpAntecip` — permissão de antecipação das parcelas (`"0"`, `"1"` ou `"2"`, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tp_antecip: Option<String>,
    /// `infBanc` — informações bancárias (banco/agência, IPEF ou PIX).
    pub inf_banc: InfBanc,
}

/// `Comp` — componente do pagamento do contrato de frete.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct CompPag {
    /// `tpComp` — tipo do componente: `01` Vale Pedágio, `02` Impostos/taxas,
    /// `03` Despesas, `04` Frete, `99` Outros.
    pub tp_comp: String,
    /// `vComp` — valor do componente em decimal exato (ex.: `"1200.00"`).
    pub v_comp: String,
    /// `xComp` — descrição quando `tpComp = "99"` (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_comp: Option<String>,
}

/// `infPrazo` — parcela do pagamento à prazo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfPrazo {
    /// `nParcela` — número da parcela com 3 dígitos (ex.: `"001"`).
    pub n_parcela: String,
    /// `dVenc` — data de vencimento no formato `AAAA-MM-DD`.
    pub d_venc: String,
    /// `vParcela` — valor da parcela em decimal exato (ex.: `"625.00"`).
    pub v_parcela: String,
}

/// `infBanc` — informações bancárias do pagamento de frete (choice no XSD 3.00).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InfBanc {
    /// Conta bancária (`<codBanco>` + `<codAgencia>`).
    Banco {
        /// `codBanco` — número do banco (3 a 5 caracteres).
        cod_banco: String,
        /// `codAgencia` — número da agência bancária (1 a 10 caracteres).
        cod_agencia: String,
    },
    /// Instituição de Pagamento Eletrônico de Frete (`<CNPJIPEF>`).
    Ipef {
        /// `CNPJIPEF` — CNPJ da IPEF (14 caracteres).
        cnpj_ipef: String,
    },
    /// Chave PIX (`<PIX>`).
    Pix {
        /// `PIX` — chave PIX para recebimento do frete (2 a 60 caracteres).
        pix: String,
    },
}

/// `valePed` — grupo único de Vale-Pedágio obrigatório conforme XSD 3.00.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct ValePed {
    /// `disp` — dispositivos de vale-pedágio (ao menos um quando `<valePed>` for emitido).
    pub disp: Vec<ValePedDisp>,
    /// `categCombVeic` — categoria de combinação veicular (`02`..`14`), opcional no XSD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categ_comb_veic: Option<String>,
}

/// `disp` — informações de um dispositivo de Vale-Pedágio dentro de `<valePed>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct ValePedDisp {
    /// `CNPJForn` — CNPJ da empresa fornecedora do Vale-Pedágio (14 dígitos).
    pub cnpj_forn: String,
    /// `CNPJPg` (14 dígitos) ou `CPFPg` (11 dígitos) do responsável pelo pagamento (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_id_pg: Option<String>,
    /// `nCompra` — identificador do vale-pedágio obrigatório / IDVPO (1–20 dígitos, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n_compra: Option<String>,
    /// `vValePed` — valor do vale-pedágio em decimal exato (ex.: `"45.50"`), obrigatório no XSD.
    pub v_vale_ped: String,
    /// `tpValePed` — tipo do vale-pedágio (`01` TAG, `04` leitura de placa), opcional no XSD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tp_vale_ped: Option<String>,
}

/// `infCIOT` — uma entrada de código CIOT.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfCiot {
    /// `CIOT` — código CIOT de 12 dígitos.
    pub ciot: String,
    /// Documento do responsável (CNPJ 14 dígitos ou CPF 11 dígitos).
    pub tax_id: String,
}

/// `veicTracao` — veículo de tração.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct VeicTracao {
    /// `cInt` — código interno do veículo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_int: Option<String>,
    /// `placa` — placa do veículo.
    pub placa: String,
    /// `RENAVAM` — RENAVAM do veículo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renavam: Option<String>,
    /// `tara` — tara em kg.
    pub tara: u32,
    /// `capKG` — capacidade de carga em kg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_kg: Option<u32>,
    /// `capM3` — capacidade de carga em m³.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_m3: Option<u32>,
    /// `prop` — proprietário do veículo, quando diverso do emitente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop: Option<Prop>,
    /// `condutor` — condutores do veículo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condutor: Vec<Condutor>,
    /// `tpRod` — tipo de rodado (`01`–`06`).
    pub tp_rod: String,
    /// `tpCar` — tipo de carroceria (`00`–`05`).
    pub tp_car: String,
    /// `UF` — UF de licenciamento do veículo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uf: Option<String>,
}

/// `prop` — proprietário ou possuidor do veículo (quando diverso do emitente).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Prop {
    /// Documento do proprietário (`CNPJ` com 14 dígitos ou `CPF` com 11 dígitos).
    pub tax_id: String,
    /// `RNTRC` — registro ANTT do proprietário (8 dígitos, obrigatório no XSD 3.00).
    pub rntrc: String,
    /// `xNome` — razão social ou nome do proprietário.
    pub x_nome: String,
    /// Par opcional `(IE, UF)` exigido em sequência pelo XSD 3.00 (`<xs:sequence minOccurs="0">`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ie_uf: Option<(String, String)>,
    /// `tpProp` — tipo do proprietário (`0` TAC Agregado, `1` TAC Independente, `2` Outros).
    pub tp_prop: String,
}

/// `condutor` — um condutor do veículo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Condutor {
    /// `xNome` — nome do condutor.
    pub x_nome: String,
    /// `CPF` — CPF do condutor (11 dígitos).
    pub cpf: String,
}

/// `veicReboque` — veículo de reboque.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct VeicReboque {
    /// `cInt` — código interno do veículo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_int: Option<String>,
    /// `placa` — placa do veículo.
    pub placa: String,
    /// `RENAVAM` — RENAVAM do veículo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renavam: Option<String>,
    /// `tara` — tara em kg.
    pub tara: u32,
    /// `capKG` — capacidade de carga em kg (obrigatório no XSD 3.00 para reboque).
    pub cap_kg: u32,
    /// `capM3` — capacidade de carga em m³.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_m3: Option<u32>,
    /// `prop` — proprietário do reboque, quando diverso do emitente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop: Option<Prop>,
    /// `tpCar` — tipo de carroceria (`00`–`05`).
    pub tp_car: String,
    /// `UF` — UF de licenciamento do reboque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uf: Option<String>,
}
