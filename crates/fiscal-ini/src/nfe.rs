//! INI de NF-e e NFC-e 4.00 para [`InvoiceBuildData`], e INI de eventos.
//!
//! As chaves têm o nome da tag do leiaute. O XML sai do montador oficial
//! ([`fiscal_core::xml_builder::build_from_data`]), e cada valor do arquivo é conferido com o
//! XML gerado: o que o montador não leva, ou calcula diferente, vira [`IniError`].
//!
//! ## Seções
//!
//! | Grupo | Seções |
//! |---|---|
//! | Cabeçalho | `infNFe`, `Identificacao`, `gCompraGov`, `refDFeAnt001`, `NFRef001`, `Emitente`, `Destinatario`, `Retirada`, `Entrega`, `autXML01` |
//! | Item | `Produto001`, `NVE001001`, `gCred001001`, `DI001001`, `LADI001001001`, `detExport001001`, `rastro001001`, `Veiculo001`, `Medicamento001`, `Arma001001`, `Combustivel001`, `CIDE001`, `encerrante001`, `origComb001001`, `impostoDevol001`, `DFeReferenciado001001` |
//! | Tributos | `ICMS001`, `IPI001`, `II001`, `PIS001`, `PISST001`, `COFINS001`, `COFINSST001`, `ISSQN001`, `IS001`, `IBSCBS001` e os subgrupos `gIBSCBS`, `gIBSUF`, `gIBSMun`, `gCBS`, `gALCZFMCBS`, `gTribRegular`, `gIBSCredPres`, `gCBSCredPres`, `gCredPresOper`, `gTribCompraGov`, `gIBSCBSMono`, `gTransfCred`, `gCredPresIBSZFM`, `gAjusteCompet`, `gEstornoCred`, `gIBSSN`, `gCBSSN` |
//! | Totais | `Total`, `ISSQNtot`, `retTrib`, `ISTot`, `IBSCBSTot`, `gIBS`, `gIBSUFTot`, `gIBSMunTot`, `gCBSTot`, `gMono`, `gEstornoCredTot`, `gTribSNTot` |
//! | Transporte e cobrança | `Transportador`, `Reboque001`, `Volume001`, `Lacre001001`, `Fatura`, `Duplicata001`, `pag001`, `pgtoVinc001` |
//! | Final | `infIntermed`, `DadosAdicionais`, `InfAdic001`, `ObsFisco001`, `procRef001`, `Exporta`, `Compra`, `cana`, `forDia001`, `deduc001`, `infRespTec`, `guiaTransito`, `defensivo001` |

mod cabecalho;
mod conferencia;
mod evento;
mod fechamento;
mod item;
mod reforma;
mod tributos;

use fiscal_core::types::{InvoiceBuildData, InvoiceXmlResult, SchemaVersion};
use fiscal_core::xml_builder::build_from_data;

use crate::IniError;
use crate::parser::{Documento, Secao};
use conferencia::Conferencia;

pub use evento::{
    CreditoPresumidoRtc, DetalheEventoNfe, EpecNfe, EventoNfe, ItemEventoRtc, LocalEntrega,
    LoteEventosNfe, parse_nfe_evento_ini,
};

/// Contexto da leitura de uma nota: o arquivo e o que será conferido no fim.
struct Leitura<'d> {
    doc: &'d Documento,
    conferencia: Conferencia<'d>,
}

impl<'d> Leitura<'d> {
    /// Seções indexadas, com o limite de ocorrências do leiaute.
    fn indexadas(
        &self,
        prefixo: &str,
        pais: &[u32],
        maximo: usize,
    ) -> Result<Vec<(u32, &'d Secao)>, IniError> {
        let achadas = self.doc.indexadas(prefixo, pais)?;
        match achadas.get(maximo) {
            Some((_, secao)) => {
                Err(secao.erro(format!("o leiaute aceita no máximo {maximo} ocorrências")))
            }
            None => Ok(achadas),
        }
    }
}

/// Lê o INI de uma NF-e ou NFC-e.
///
/// O leiaute PL_010 é usado quando o arquivo traz algum campo que só existe nele. Sem isso,
/// vale o PL_009.
///
/// # Errors
///
/// Devolve [`IniError`] para erro de sintaxe, seção ou chave não reconhecida, valor
/// inválido, campo obrigatório ausente, recusa do montador oficial e valor do arquivo que
/// não chega ao XML ou sai diferente do informado.
pub fn parse_nfe_ini(texto: &str) -> Result<InvoiceBuildData, IniError> {
    ler(texto).map(|(dados, _)| dados)
}

/// Lê o INI e devolve o XML sem assinatura, pelo montador oficial.
///
/// # Errors
///
/// Os mesmos de [`parse_nfe_ini`].
pub fn nfe_ini_to_xml(texto: &str) -> Result<InvoiceXmlResult, IniError> {
    ler(texto).map(|(_, xml)| xml)
}

fn ler(texto: &str) -> Result<(InvoiceBuildData, InvoiceXmlResult), IniError> {
    let doc = Documento::ler(texto)?;
    let mut leitura = Leitura {
        doc: &doc,
        conferencia: Conferencia::default(),
    };
    let mut dados = cabecalho::ler(&mut leitura)?;
    dados.items = item::ler(&mut leitura, &dados)?;
    fechamento::ler(&mut leitura, &mut dados)?;
    doc.conferir_uso()?;
    if usa_pl010(&dados) {
        dados.schema_version = SchemaVersion::PL010;
    }
    let gerado = build_from_data(&dados)
        .map_err(|e| IniError::da_secao("infNFe", 0, format!("o montador oficial recusou: {e}")))?;
    leitura.conferencia.conferir(&gerado.xml)?;
    Ok((dados, gerado))
}

/// Se algum campo informado só existe no leiaute PL_010.
fn usa_pl010(d: &InvoiceBuildData) -> bool {
    let emitente = &d.issuer;
    d.tp_nf_debito.is_some()
        || d.tp_nf_credito.is_some()
        || d.c_ind_op.is_some()
        || d.compra_gov.is_some()
        || d.is_tot.is_some()
        || d.ibs_cbs_tot.is_some()
        || d.v_nf_tot_override.is_some()
        || !d.pgto_vinc.is_empty()
        || emitente.tp_regime_ibs_cbs.is_some()
        || emitente.isuf_emit.is_some()
        || emitente.c_ind_op_cn.is_some()
        || d.items.iter().any(|i| {
            i.is_data.is_some()
                || i.ibs_cbs.is_some()
                || i.n_dpi.is_some()
                || i.valor_liquido.is_some()
                || i.c_ativ_sn.is_some()
                || i.tp_cred_pres_ibs_zfm.is_some()
                || i.dfe_referenciado
                    .as_ref()
                    .is_some_and(|r| r.ind_ref_perda.is_some())
                || !i.dfe_referenciados.is_empty()
        })
}
