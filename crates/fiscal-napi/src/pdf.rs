//! PDF do DANFE, do DANFCE, do DAMDFE e do DANFSe.

use fiscal_pdf::{
    DamdfeOptions, DanfceOptions, DanfcePaper, DanfeLayout, DanfeOptions, DanfseOptions,
    Orientation, PdfError,
};
use napi::bindgen_prelude::{Buffer, FromNapiValue, Object, Unknown, ValueType};
use napi_derive::napi;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::retorno::{Falha, Retorno, ler};

/// Opções de `gerarDanfePdf`.
#[napi(object)]
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DanfePdfOpcoes {
    /// Posição da folha. Omitida, segue o `tpImp` da nota.
    #[napi(ts_type = "'retrato' | 'paisagem'")]
    pub orientacao: Option<String>,
    /// Modelo do DANFE. `'rtc'` é o da NT 2026.010, com IBS, CBS e Imposto Seletivo, e
    /// `'classico'`, o anterior. O padrão, `'auto'`, usa `'rtc'` se a nota tem esses tributos
    /// ou foi emitida a partir de 01/12/2026.
    #[napi(ts_type = "'auto' | 'classico' | 'rtc'")]
    pub modelo: Option<String>,
    /// Logo do emitente, em JPEG ou PNG.
    #[serde(skip)]
    pub logo: Option<Buffer>,
    /// Imprime o canhoto. O padrão é `true`.
    pub canhoto: Option<bool>,
    /// Marca a nota como cancelada, mesmo sem o evento no XML.
    pub cancelada: Option<bool>,
    /// Texto a mais na marca d'água.
    pub marca_dagua: Option<String>,
}

/// Opções de `gerarDanfcePdf`.
#[napi(object)]
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DanfcePdfOpcoes {
    /// Largura da bobina, ou folha A4. O padrão é `'80mm'`.
    #[napi(ts_type = "'80mm' | '58mm' | 'a4'")]
    pub papel: Option<String>,
    /// Logo do emitente, em JPEG ou PNG.
    #[serde(skip)]
    pub logo: Option<Buffer>,
    /// Imprime os itens. Com `false`, sai o DANFE resumido, só com os totais.
    pub itens: Option<bool>,
    /// Marca a nota como cancelada, mesmo sem o evento no XML.
    pub cancelada: Option<bool>,
    /// Identificação da via, como `'Via do consumidor'`. Em contingência offline, gere um PDF
    /// para cada via.
    pub via: Option<String>,
}

/// Opções de `gerarDamdfePdf`.
#[napi(object)]
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DamdfePdfOpcoes {
    /// Posição da folha. O padrão é `'retrato'`.
    #[napi(ts_type = "'retrato' | 'paisagem'")]
    pub orientacao: Option<String>,
    /// Logo do emitente, em JPEG ou PNG.
    #[serde(skip)]
    pub logo: Option<Buffer>,
    /// Imprime a relação dos documentos vinculados, exigida em contingência. O padrão é `true`.
    pub documentos: Option<bool>,
    /// Marca o manifesto como cancelado.
    pub cancelado: Option<bool>,
    /// Marca o manifesto como encerrado.
    pub encerrado: Option<bool>,
    /// Texto a mais na marca d'água.
    pub marca_dagua: Option<String>,
}

/// Opções de `gerarDanfsePdf`.
#[napi(object)]
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DanfsePdfOpcoes {
    /// Logo do cabeçalho, em JPEG ou PNG. No padrão nacional, a NT SE/CGNFS-e 008/2026 pede a
    /// logomarca da NFS-e.
    #[serde(skip)]
    pub logo: Option<Buffer>,
    /// Município emissor no cabeçalho, como `'Manaus / AM'`. Omitido, usa o do XML.
    pub municipio: Option<String>,
    /// Endereço do QR Code. Só é preciso na NFS-e municipal sem endereço de consulta no XML.
    pub url_consulta: Option<String>,
    /// Imprime o canhoto. O padrão é `false`.
    pub canhoto: Option<bool>,
    /// Marca a nota como cancelada, mesmo sem a informação no XML.
    pub cancelada: Option<bool>,
    /// Marca a nota como substituída, mesmo sem a informação no XML.
    pub substituida: Option<bool>,
    /// Texto a mais na marca d'água.
    pub marca_dagua: Option<String>,
}

/// Gera o DANFE da NF-e em folha A4, a partir do XML, de preferência o autorizado (`nfeProc`).
///
/// O erro tem `code`: `'ENTRADA_INVALIDA'` (opção errada, com o nome em `campo`),
/// `'XML_INVALIDO'`, `'CAMPO_AUSENTE'`, `'LOGO_INVALIDO'`, `'QRCODE_INVALIDO'` ou
/// `'CODIGO_DE_BARRAS_INVALIDO'`.
#[napi(ts_return_type = "Buffer")]
pub fn gerar_danfe_pdf(
    xml: String,
    #[napi(ts_arg_type = "DanfePdfOpcoes | undefined | null")] opcoes: Option<Unknown>,
) -> Retorno<Buffer> {
    let gerar = || {
        let (lidas, logo) = ler_opcoes::<DanfePdfOpcoes>(opcoes)?;
        let mut options = DanfeOptions::default();
        options.orientation = lidas.orientacao.as_deref().map(orientacao).transpose()?;
        options.layout = match lidas.modelo.as_deref() {
            None | Some("auto") => DanfeLayout::Auto,
            Some("classico") => DanfeLayout::Classic,
            Some("rtc") => DanfeLayout::Rtc,
            Some(outro) => {
                return Err(fora_da_lista(
                    "modelo",
                    "'auto', 'classico' ou 'rtc'",
                    outro,
                ));
            }
        };
        options.logo = logo;
        options.receipt_stub = lidas.canhoto.unwrap_or(true);
        options.cancelled = lidas.cancelada.unwrap_or_default();
        options.watermark = lidas.marca_dagua;
        fiscal_pdf::render_danfe_xml(&xml, &options).map_err(falha)
    };
    Retorno(gerar().map(Buffer::from))
}

/// Gera o DANFE da NFC-e em bobina de 80 ou 58 mm, ou em folha A4.
///
/// O erro é como o de `gerarDanfePdf`.
#[napi(ts_return_type = "Buffer")]
pub fn gerar_danfce_pdf(
    xml: String,
    #[napi(ts_arg_type = "DanfcePdfOpcoes | undefined | null")] opcoes: Option<Unknown>,
) -> Retorno<Buffer> {
    let gerar = || {
        let (lidas, logo) = ler_opcoes::<DanfcePdfOpcoes>(opcoes)?;
        let mut options = DanfceOptions::default();
        options.paper = match lidas.papel.as_deref() {
            None | Some("80mm") => DanfcePaper::Mm80,
            Some("58mm") => DanfcePaper::Mm58,
            Some("a4") => DanfcePaper::A4,
            Some(outro) => return Err(fora_da_lista("papel", "'80mm', '58mm' ou 'a4'", outro)),
        };
        options.logo = logo;
        options.items = lidas.itens.unwrap_or(true);
        options.cancelled = lidas.cancelada.unwrap_or_default();
        options.copy_label = lidas.via;
        fiscal_pdf::render_danfce_xml(&xml, &options).map_err(falha)
    };
    Retorno(gerar().map(Buffer::from))
}

/// Gera o DAMDFE do MDF-e em folha A4.
///
/// O cancelamento e o encerramento são eventos à parte do XML: informe-os nas opções. O erro é
/// como o de `gerarDanfePdf`.
#[napi(ts_return_type = "Buffer")]
pub fn gerar_damdfe_pdf(
    xml: String,
    #[napi(ts_arg_type = "DamdfePdfOpcoes | undefined | null")] opcoes: Option<Unknown>,
) -> Retorno<Buffer> {
    let gerar = || {
        let (lidas, logo) = ler_opcoes::<DamdfePdfOpcoes>(opcoes)?;
        let mut options = DamdfeOptions::default();
        if let Some(posicao) = lidas.orientacao.as_deref() {
            options.orientation = orientacao(posicao)?;
        }
        options.logo = logo;
        options.documents = lidas.documentos.unwrap_or(true);
        options.cancelled = lidas.cancelado.unwrap_or_default();
        options.closed = lidas.encerrado.unwrap_or_default();
        options.watermark = lidas.marca_dagua;
        fiscal_pdf::render_damdfe_xml(&xml, &options).map_err(falha)
    };
    Retorno(gerar().map(Buffer::from))
}

/// Gera o DANFSe em folha A4, sem consultar servidor algum.
///
/// Lê a NFS-e Nacional 1.01 e 1.02, a municipal no padrão ABRASF e a de São Paulo. O XML deve
/// ter uma única nota. O erro é como o de `gerarDanfePdf`.
#[napi(ts_return_type = "Buffer")]
pub fn gerar_danfse_pdf(
    xml: String,
    #[napi(ts_arg_type = "DanfsePdfOpcoes | undefined | null")] opcoes: Option<Unknown>,
) -> Retorno<Buffer> {
    let gerar = || {
        let (lidas, logo) = ler_opcoes::<DanfsePdfOpcoes>(opcoes)?;
        let mut options = DanfseOptions::default();
        options.logo = logo;
        options.city = lidas.municipio;
        options.consult_url = lidas.url_consulta;
        options.receipt_stub = lidas.canhoto.unwrap_or_default();
        options.cancelled = lidas.cancelada.unwrap_or_default();
        options.replaced = lidas.substituida.unwrap_or_default();
        options.watermark = lidas.marca_dagua;
        fiscal_pdf::render_danfse_xml(&xml, &options).map_err(falha)
    };
    Retorno(gerar().map(Buffer::from))
}

/// Lê as opções e recusa nome desconhecido. O logo vem à parte: um `Buffer` não passa por JSON.
fn ler_opcoes<T: Default + DeserializeOwned>(
    opcoes: Option<Unknown>,
) -> Result<(T, Option<Vec<u8>>), Falha> {
    let Some(opcoes) = opcoes else {
        return Ok(Default::default());
    };
    if !matches!(opcoes.get_type(), Ok(ValueType::Object)) {
        return Err(Falha::entrada("opcoes", "esperado um objeto"));
    }
    let entrada = |campo: &str, e: napi::Error| Falha::entrada(campo, e.reason.clone());
    let objeto = Object::from_unknown(opcoes).map_err(|e| entrada("opcoes", e))?;
    let mut logo = None;
    let mut campos = Map::new();
    for nome in Object::keys(&objeto).map_err(|e| entrada("opcoes", e))? {
        if nome == "logo" {
            let buffer = objeto.get::<Buffer>(&nome);
            let buffer = buffer.map_err(|_| Falha::entrada(&nome, "esperado um Buffer"))?;
            logo = buffer.map(|b| b.to_vec());
        } else {
            let valor = objeto.get::<Value>(&nome).map_err(|e| entrada(&nome, e))?;
            campos.insert(nome, valor.unwrap_or_default());
        }
    }
    Ok((ler("opcoes", Value::Object(campos))?, logo))
}

fn orientacao(nome: &str) -> Result<Orientation, Falha> {
    match nome {
        "retrato" => Ok(Orientation::Portrait),
        "paisagem" => Ok(Orientation::Landscape),
        _ => Err(fora_da_lista("orientacao", "'retrato' ou 'paisagem'", nome)),
    }
}

fn fora_da_lista(campo: &str, aceitos: &str, recebido: &str) -> Falha {
    Falha::entrada(campo, format!("esperado {aceitos}, recebido '{recebido}'"))
}

fn falha(e: PdfError) -> Falha {
    let mensagem = e.to_string();
    match e {
        PdfError::InvalidXml(_) => Falha::nova("XML_INVALIDO", mensagem),
        PdfError::MissingField(campo) => Falha::nova("CAMPO_AUSENTE", mensagem).com("campo", campo),
        PdfError::InvalidImage(_) => Falha::nova("LOGO_INVALIDO", mensagem),
        PdfError::InvalidQrCode(_) => Falha::nova("QRCODE_INVALIDO", mensagem),
        PdfError::InvalidBarcode(_) => Falha::nova("CODIGO_DE_BARRAS_INVALIDO", mensagem),
        _ => Falha::nova("PDF", mensagem),
    }
}
