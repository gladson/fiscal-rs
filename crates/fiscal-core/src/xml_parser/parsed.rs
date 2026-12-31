//! Tipos devolvidos pela leitura.

use serde::Serialize;

use super::header;
use super::node::XmlNode;
use crate::FiscalError;
use crate::datetime::FiscalDateTime;
use crate::newtypes::Cents;
use crate::types::InvoiceBuildData;

/// NF-e ou NFC-e lida de um XML.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct ParsedNFe {
    /// Nota nos tipos usados na emissão.
    pub invoice: InvoiceBuildData,
    /// Chave de acesso de 44 posições, sem o prefixo `NFe`.
    pub access_key: String,
    /// `DigestValue` da assinatura, em base64. A leitura não o confere.
    pub signature_digest: Option<String>,
    /// Conteúdo do QR Code (`qrCode`).
    pub qr_code: Option<String>,
    /// Endereço de consulta pela chave (`urlChave`).
    pub url_chave: Option<String>,
    /// Protocolo de autorização ou denegação, no `<nfeProc>`.
    pub protocol: Option<ParsedProtocol>,
    /// Cancelamento homologado que acompanha o `<nfeProc>`.
    pub cancel_event: Option<ParsedEvent>,
    /// Versão do leiaute (`infNFe/@versao`).
    pub version: String,
    /// Município do fato gerador (`cMunFG`), que pode não ser o do emitente.
    pub c_mun_fg: String,
    /// `hashCSRT` do responsável técnico. O CSRT não pode ser obtido a partir dele.
    pub hash_csrt: Option<String>,
    /// Totais do grupo `ICMSTot`, como vieram no XML.
    pub totals: ParsedTotals,
    /// Detalhes de cada item que não cabem em `InvoiceItemData`, na ordem de `invoice.items`.
    pub item_details: Vec<ParsedItemDetail>,
}

/// Protocolo (`infProt`), com o mesmo leiaute na NF-e e no MDF-e.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct ParsedProtocol {
    /// Número do protocolo. Ausente em nota rejeitada.
    pub n_prot: Option<String>,
    /// Data e hora do recebimento.
    pub dh_recbto: FiscalDateTime,
    /// Código da situação.
    pub c_stat: String,
    /// Descrição da situação.
    pub x_motivo: String,
    /// `DigestValue` registrado pela SEFAZ, em base64.
    pub dig_val: Option<String>,
    /// Versão do aplicativo da SEFAZ.
    pub ver_aplic: Option<String>,
}

impl ParsedProtocol {
    /// Lê o elemento `<infProt>`.
    ///
    /// # Errors
    ///
    /// Devolve erro se faltar `dhRecbto`, `cStat` ou `xMotivo`, ou se a data for inválida.
    pub fn from_inf_prot(inf: &XmlNode) -> Result<Self, FiscalError> {
        Ok(Self {
            n_prot: inf.string("nProt"),
            dh_recbto: header::datetime(inf, "dhRecbto")?.ok_or_else(|| inf.missing("dhRecbto"))?,
            c_stat: inf.required("cStat")?,
            x_motivo: inf.required("xMotivo")?,
            dig_val: inf.value("digVal").map(compact),
            ver_aplic: inf.string("verAplic"),
        })
    }
}

/// Evento registrado pela SEFAZ (`retEvento/infEvento`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct ParsedEvent {
    /// Tipo do evento, como `110111`.
    pub tp_evento: String,
    /// Descrição do evento.
    pub x_evento: Option<String>,
    /// Número sequencial do evento.
    pub n_seq_evento: Option<String>,
    /// Código da situação.
    pub c_stat: String,
    /// Descrição da situação.
    pub x_motivo: String,
    /// Número do protocolo do evento.
    pub n_prot: Option<String>,
    /// Data e hora do registro.
    pub dh_reg_evento: Option<FiscalDateTime>,
    /// Justificativa, quando o pedido do evento também está no XML.
    pub x_just: Option<String>,
}

/// Cancelamento e cancelamento por substituição.
const CANCEL_EVENTS: [&str; 2] = ["110111", "110112"];
/// Situações em que o cancelamento vale: vinculado, não vinculado e fora do prazo.
const CANCEL_STATUSES: [&str; 3] = ["135", "136", "155"];

/// Procura o cancelamento homologado desta nota entre os filhos do `<nfeProc>`.
pub(super) fn cancel_event(root: &XmlNode) -> Result<Option<ParsedEvent>, FiscalError> {
    if root.name() != "nfeProc" {
        return Ok(None);
    }
    let key = root
        .path(&["NFe", "infNFe"])
        .and_then(|n| n.attr("Id"))
        .and_then(|id| id.strip_prefix("NFe"));
    for holder in root.children() {
        let ret = match holder.name() {
            "retEvento" => holder,
            "procEventoNFe" => match holder.child("retEvento") {
                Some(ret) => ret,
                None => continue,
            },
            _ => continue,
        };
        let Some(inf) = ret.child("infEvento") else {
            continue;
        };
        let is = |name: &str, accepted: &[&str]| {
            inf.value(name)
                .is_some_and(|v| accepted.contains(&v.trim()))
        };
        let same_key = inf.value("chNFe").map(str::trim) == key;
        if is("tpEvento", &CANCEL_EVENTS) && is("cStat", &CANCEL_STATUSES) && same_key {
            let request = holder.path(&["evento", "infEvento", "detEvento"]);
            return Ok(Some(ParsedEvent {
                tp_evento: inf.required("tpEvento")?,
                x_evento: inf.string("xEvento"),
                n_seq_evento: inf.string("nSeqEvento"),
                c_stat: inf.required("cStat")?,
                x_motivo: inf.string("xMotivo").unwrap_or_default(),
                n_prot: inf.string("nProt"),
                dh_reg_evento: header::datetime(inf, "dhRegEvento")?,
                x_just: request.and_then(|r| r.string("xJust")),
            }));
        }
    }
    Ok(None)
}

macro_rules! totals {
    ($($(#[$doc:meta])* $field:ident = $tag:literal,)*) => {
        /// Valores do grupo `total/ICMSTot`, em centavos. `None` é campo ausente no XML.
        #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
        #[serde(rename_all = "camelCase")]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[cfg_attr(feature = "ts", ts(export))]
        #[non_exhaustive]
        pub struct ParsedTotals {
            $($(#[$doc])* pub $field: Option<Cents>,)*
        }

        impl ParsedTotals {
            pub(super) fn read(inf: &XmlNode) -> Result<Self, FiscalError> {
                let tot = inf.required_child("total")?.required_child("ICMSTot")?;
                Ok(Self { $($field: tot.cents($tag)?,)* })
            }
        }
    };
}

totals! {
    /// Base do ICMS.
    v_bc = "vBC",
    /// ICMS.
    v_icms = "vICMS",
    /// ICMS desonerado.
    v_icms_deson = "vICMSDeson",
    /// Fundo de combate à pobreza da UF de destino.
    v_fcp_uf_dest = "vFCPUFDest",
    /// ICMS interestadual da UF de destino.
    v_icms_uf_dest = "vICMSUFDest",
    /// ICMS interestadual da UF do remetente.
    v_icms_uf_remet = "vICMSUFRemet",
    /// Fundo de combate à pobreza.
    v_fcp = "vFCP",
    /// Base do ICMS por substituição tributária.
    v_bc_st = "vBCST",
    /// ICMS por substituição tributária.
    v_st = "vST",
    /// Fundo de combate à pobreza retido por substituição tributária.
    v_fcp_st = "vFCPST",
    /// Fundo de combate à pobreza retido antes por substituição tributária.
    v_fcp_st_ret = "vFCPSTRet",
    /// Quantidade tributada do ICMS monofásico próprio, em centésimos.
    q_bc_mono = "qBCMono",
    /// ICMS monofásico próprio.
    v_icms_mono = "vICMSMono",
    /// Quantidade tributada do ICMS monofásico sujeito a retenção, em centésimos.
    q_bc_mono_reten = "qBCMonoReten",
    /// ICMS monofásico sujeito a retenção.
    v_icms_mono_reten = "vICMSMonoReten",
    /// Quantidade tributada do ICMS monofásico já retido, em centésimos.
    q_bc_mono_ret = "qBCMonoRet",
    /// ICMS monofásico já retido.
    v_icms_mono_ret = "vICMSMonoRet",
    /// Produtos e serviços.
    v_prod = "vProd",
    /// Frete.
    v_frete = "vFrete",
    /// Seguro.
    v_seg = "vSeg",
    /// Desconto.
    v_desc = "vDesc",
    /// Imposto de importação.
    v_ii = "vII",
    /// IPI.
    v_ipi = "vIPI",
    /// IPI devolvido.
    v_ipi_devol = "vIPIDevol",
    /// PIS.
    v_pis = "vPIS",
    /// COFINS.
    v_cofins = "vCOFINS",
    /// Outras despesas acessórias.
    v_outro = "vOutro",
    /// Total da nota.
    v_nf = "vNF",
    /// Total aproximado dos tributos.
    v_tot_trib = "vTotTrib",
}

/// Campo do XML com o nome da tag e o texto original.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct XmlField {
    /// Nome da tag.
    pub name: String,
    /// Texto da tag.
    pub value: String,
}

impl XmlField {
    fn all(node: &XmlNode) -> Vec<Self> {
        let fields = node.children().iter().filter(|c| c.children().is_empty());
        fields
            .map(|c| Self {
                name: c.name().to_owned(),
                value: c.text().to_owned(),
            })
            .collect()
    }
}

/// Item com os textos exatos do XML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct ParsedItemDetail {
    /// Número do item (`det/@nItem`).
    pub item_number: u32,
    /// Quantidade comercial.
    pub q_com: String,
    /// Valor unitário comercial, com até 10 casas.
    pub v_un_com: String,
    /// Quantidade tributável.
    pub q_trib: String,
    /// Valor unitário tributável, com até 10 casas.
    pub v_un_trib: String,
    /// Grupo do ICMS usado, como `ICMS00` ou `ICMSSN102`.
    pub icms_group: Option<String>,
    /// Todos os campos do grupo do ICMS.
    pub icms: Vec<XmlField>,
    /// Campos da partilha do ICMS com a UF de destino (`ICMSUFDest`).
    pub icms_uf_dest: Vec<XmlField>,
    /// Campos do IPI fora da tributação: `CNPJProd`, `cSelo`, `qSelo` e `cEnq`.
    pub ipi: Vec<XmlField>,
    /// Alíquota específica do Imposto Seletivo (`adRemIS`).
    pub ad_rem_is: Option<String>,
}

impl ParsedItemDetail {
    pub(super) fn read(det: &XmlNode) -> Result<Self, FiscalError> {
        let prod = det.required_child("prod")?;
        let imposto = det.child("imposto");
        let group = |name: &str| imposto.and_then(|i| i.child(name));
        let icms = group("ICMS").and_then(|i| i.children().first());
        let fields = |node: Option<&XmlNode>| node.map(XmlField::all).unwrap_or_default();
        Ok(Self {
            item_number: super::item::item_number(det)?,
            q_com: prod.required("qCom")?,
            v_un_com: prod.required("vUnCom")?,
            q_trib: prod.required("qTrib")?,
            v_un_trib: prod.required("vUnTrib")?,
            icms_group: icms.map(|n| n.name().to_owned()),
            icms: fields(icms),
            icms_uf_dest: fields(group("ICMSUFDest")),
            ipi: fields(group("IPI")),
            ad_rem_is: group("IS").and_then(|n| n.string("adRemIS")),
        })
    }

    /// Texto de um campo do grupo do ICMS, como `vBC` ou `pICMS`.
    pub fn icms_field(&self, name: &str) -> Option<&str> {
        self.icms
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.value.as_str())
    }
}

/// Tira espaços e quebras de linha de um valor em base64.
pub(super) fn compact(text: &str) -> String {
    text.split_ascii_whitespace().collect()
}
