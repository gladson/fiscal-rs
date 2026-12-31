//! DAMDFE em folha A4, com os campos do Anexo II do Manual de Orientação do MDF-e.
//!
//! O leiaute do Manual vem primeiro. Os campos a mais ficam abaixo dele, como o Manual pede.

use fiscal_mdfe::types::{
    Aereo, Aquav, DocParticipante, Ferrov, InfAntt, LocalLotacao, Modal, MunDescarga, Peri,
    ProdPred, Rodo, Seg, UnidTransp,
};

use super::sheet::{LABEL, Sheet, VALUE, cell};
use super::table::{CellLines, Column, Line, Table, column, min_height, wrap_row};
use super::{fonts, new_canvas};
use crate::engine::canvas::Align::{Left, Right};
use crate::engine::canvas::{Canvas, TextStyle};
use crate::extract::mdfe::DamdfeDoc;
use crate::format::{self, money};
use crate::{DamdfeOptions, Orientation, PdfError};

const MARGIN: f32 = 6.0;
/// O Manual pede no mínimo 25 mm, com a margem clara.
const QR_CODE: f32 = 32.0;
/// Largura do código de barras no Manual.
const BARCODE: f32 = 90.0;
const HEADING: TextStyle = TextStyle::new(9.0).bold();
const SMALL: TextStyle = TextStyle::new(7.0);
const CONSULT: &str = "https://dfe-portal.svrs.rs.gov.br/MDFe/Consulta";

type Rows = Vec<Vec<CellLines>>;

pub(crate) fn render(doc: &DamdfeDoc, options: &DamdfeOptions) -> Result<Vec<u8>, PdfError> {
    // A folha traz o total de páginas, que só se sabe depois de desenhar todas.
    let pages = draw(doc, options, 0)?.page_count();
    draw(doc, options, pages)?.finish(&format!("DAMDFE {}", doc.access_key))
}

fn draw(doc: &DamdfeDoc, options: &DamdfeOptions, pages: usize) -> Result<Canvas, PdfError> {
    let (canvas, logo) = new_canvas(fonts!(options), options.logo.as_deref())?;
    let mut damdfe = Damdfe {
        sheet: Sheet {
            canvas,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            bottom: 0.0,
        },
        doc,
        options,
        logo,
        pages,
    };
    damdfe.draw()?;
    Ok(damdfe.sheet.canvas)
}

struct Damdfe<'a> {
    sheet: Sheet,
    doc: &'a DamdfeDoc,
    options: &'a DamdfeOptions,
    logo: Option<usize>,
    /// Total de páginas, ou zero na primeira passada.
    pages: usize,
}

impl Damdfe<'_> {
    fn draw(&mut self) -> Result<(), PdfError> {
        let mdfe = &self.doc.mdfe;
        self.start_page()?;
        match &mdfe.modal {
            Modal::Rodo(rodo) => self.road(rodo)?,
            Modal::Aereo(aereo) => self.air(aereo),
            Modal::Aquav(aquav) => self.water(aquav)?,
            Modal::Ferrov(ferrov) => self.rail(ferrov)?,
        }
        if self.options.documents {
            let rows = mdfe.inf_doc.inf_mun_descarga.iter();
            let rows = rows.flat_map(documents).collect();
            self.table("INFORMAÇÕES DA COMPOSIÇÃO DA CARGA", &DOCUMENTS, rows)?;
        }
        self.notes()?;
        self.cargo()?;
        self.table(
            "SEGURO DA CARGA",
            &INSURANCE,
            mdfe.seg.iter().map(insurance).collect(),
        )
    }

    fn landscape(&self) -> bool {
        self.options.orientation == Orientation::Landscape
    }

    fn start_page(&mut self) -> Result<(), PdfError> {
        let (width, height) = if self.landscape() {
            (297.0, 210.0)
        } else {
            (210.0, 297.0)
        };
        let banners = self.banners();
        let sheet = &mut self.sheet;
        sheet.canvas.add_page(width, height);
        sheet.canvas.draw_watermark(&banners, 0.88);
        sheet.x = MARGIN;
        sheet.y = MARGIN;
        sheet.w = width - 2.0 * MARGIN;
        sheet.bottom = height - MARGIN;
        self.header()
    }

    fn contingency(&self) -> bool {
        self.doc.mdfe.ide.tp_emis == "2" && self.doc.protocol.is_none()
    }

    fn banners(&self) -> Vec<String> {
        let doc = self.doc;
        let homologation = doc.mdfe.ide.tp_amb == "2";
        let pending = doc.protocol.is_none() && !self.contingency() && !homologation;
        let banners = [
            (doc.cancelled || self.options.cancelled, "CANCELADO"),
            (doc.closed || self.options.closed, "ENCERRADO"),
            (self.contingency(), "CONTINGÊNCIA"),
            (homologation, "HOMOLOGAÇÃO"),
            (pending, "SEM VALOR FISCAL"),
        ];
        let shown = banners.into_iter().filter(|(show, _)| *show);
        let extra = self.options.watermark.iter().cloned();
        extra.chain(shown.map(|(_, text)| text.into())).collect()
    }

    fn header(&mut self) -> Result<(), PdfError> {
        let doc = self.doc;
        let (x, top, w) = (self.sheet.x, self.sheet.y, self.sheet.w);
        if let Some(data) = &doc.qr_code {
            let left = x + w - QR_CODE;
            let canvas = &mut self.sheet.canvas;
            canvas.draw_qrcode(left, top, QR_CODE, data)?;
        }
        self.sheet.w = w - QR_CODE - 2.0;
        self.issuer();
        self.identification();
        self.modal_header();
        self.sheet.w = w;
        self.sheet.y = self.sheet.y.max(top + QR_CODE) + 1.5;
        self.control()
    }

    fn issuer(&mut self) {
        let logo = self.logo;
        let emit = &self.doc.mdfe.emit;
        let e = &emit.ender_emit;
        let rntrc = match &self.doc.mdfe.modal {
            Modal::Rodo(r) => r.inf_antt.as_ref().and_then(|a| a.rntrc.as_deref()),
            _ => None,
        };
        let complement = e.x_cpl.as_deref().unwrap_or_default();
        let zip = labeled("CEP", &format::zip_code(&e.cep));
        let phone = format::phone(e.fone.as_deref().unwrap_or_default());
        let label = if emit.tax_id.len() == 11 {
            "CPF"
        } else {
            "CNPJ"
        };
        let lines = [
            format::join(&[&e.x_lgr, &e.nro, complement, &e.x_bairro], ", "),
            format::join(
                &[
                    &format!("{} - {}", e.x_mun, e.uf),
                    &zip,
                    &labeled("Fone:", &phone),
                ],
                "   ",
            ),
            format::join(
                &[
                    &labeled(label, &format::tax_id(&emit.tax_id)),
                    &labeled("IE", emit.ie.as_deref().unwrap_or_default()),
                    &labeled("RNTRC", rntrc.unwrap_or_default()),
                ],
                "   ",
            ),
        ];
        let Sheet {
            canvas, x, y, w, ..
        } = &mut self.sheet;
        let (mut left, mut width) = (*x, *w);
        if let Some(logo) = logo {
            canvas.draw_image(logo, *x, *y, 26.0, 16.0);
            left += 28.0;
            width -= 28.0;
        }
        canvas.draw_text(left, *y + 0.8, width, &emit.x_nome, HEADING.shrink());
        canvas.draw_lines(left, *y + 5.4, width, &lines, SMALL.shrink());
        *y += 17.0;
        let title = "DAMDFE - Documento Auxiliar de Manifesto Eletrônico de Documentos Fiscais";
        canvas.draw_text(*x, *y, *w, title, TextStyle::new(8.0).bold().shrink());
        *y += 4.4;
    }

    fn identification(&mut self) {
        let ide = &self.doc.mdfe.ide;
        let page = format!("{}/{}", self.sheet.canvas.page_count(), self.pages);
        let bold = |weight, label, value: String| cell(weight, label, value).style(VALUE.bold());
        self.sheet.row(&[
            bold(1.0, "MODELO", "58".into()),
            bold(1.0, "SÉRIE", ide.serie.to_string()),
            bold(1.6, "NÚMERO", ide.n_mdf.to_string()),
            bold(0.9, "FL", page),
            bold(2.8, "DATA E HORA DE EMISSÃO", format::date_time(ide.dh_emi)),
            bold(1.3, "UF CARREG.", ide.uf_ini.clone()),
            bold(1.3, "UF DESCARREG.", ide.uf_fim.clone()),
        ]);
    }

    /// Campos do modal que o Manual põe logo abaixo da identificação.
    fn modal_header(&mut self) {
        match &self.doc.mdfe.modal {
            Modal::Aquav(a) => {
                let vessel = format!("{} - {}", a.c_embar, a.x_embar);
                self.sheet.row(&[cell(1.0, "EMBARCAÇÃO", vessel)]);
            }
            Modal::Ferrov(f) => {
                let at = f.trem.dh_trem.as_deref().unwrap_or_default();
                self.sheet.row(&[
                    cell(1.4, "PREFIXO DO TREM", &f.trem.x_pref),
                    cell(1.8, "DATA E HORA", format::iso_date_time(at)),
                    cell(1.0, "ORIGEM DO TREM", &f.trem.x_ori),
                    cell(1.0, "DESTINO DO TREM", &f.trem.x_dest),
                    cell(1.2, "QTD. DE VAGÕES", &f.trem.q_vag),
                ]);
            }
            _ => {}
        }
    }

    /// Totais e protocolo à esquerda, código de barras e chave à direita.
    fn control(&mut self) -> Result<(), PdfError> {
        let doc = self.doc;
        let tot = &doc.mdfe.tot;
        let (x, y, w) = (self.sheet.x, self.sheet.y, self.sheet.w);
        let left = w - BARCODE - 3.0;
        let title = match &doc.mdfe.modal {
            Modal::Rodo(_) => "Modal Rodoviário de Carga",
            Modal::Aereo(_) => "Modal Aéreo de Carga",
            Modal::Aquav(_) => "Modal Aquaviário de Carga",
            Modal::Ferrov(_) => "Modal Ferroviário de Carga",
        };
        self.sheet.canvas.draw_text(x, y, left, title, HEADING);

        self.sheet.w = left;
        self.sheet.y = y + 5.0;
        let count = |n: Option<u32>| n.unwrap_or(0).to_string();
        let (label, weight) = weight(&tot.c_unid, &doc.cargo_weight);
        self.sheet.row(&[
            cell(1.0, "QTD. CT-e", count(tot.q_cte)),
            cell(1.0, "QTD. NF-e", count(tot.q_nfe)),
            cell(1.1, "QTD. MDF-e REF.", count(tot.q_mdfe)),
            cell(1.6, label, weight).style(VALUE.bold().shrink()),
        ]);
        self.protocol(left);
        self.sheet.w = w;

        let right = x + w - BARCODE;
        let canvas = &mut self.sheet.canvas;
        canvas.draw_text(right, y, BARCODE, "CONTROLE DO FISCO", LABEL);
        if !doc.access_key.is_empty() {
            canvas.draw_barcode_128c(right, y + 2.6, BARCODE, 15.0, &doc.access_key)?;
        }
        let key = format::access_key(&doc.access_key);
        canvas.draw_text(right, y + 18.4, BARCODE, "CHAVE DE ACESSO", LABEL);
        let style = TextStyle::new(8.0).bold().shrink();
        canvas.draw_text(right, y + 20.6, BARCODE, &key, style);
        let consult = format!("Consulte em {CONSULT}");
        canvas.draw_text(right, y + 24.2, BARCODE, &consult, SMALL.shrink());
        self.sheet.y = y + 27.4;
        Ok(())
    }

    fn protocol(&mut self, width: f32) {
        let ide = &self.doc.mdfe.ide;
        let mut lines = Vec::new();
        if ide.tp_amb == "2" {
            lines.push("EMITIDO EM AMBIENTE DE HOMOLOGAÇÃO – SEM VALOR FISCAL".to_owned());
        }
        match &self.doc.protocol {
            Some(p) => lines.push(format!("{} - {}", p.number, format::date_time(p.at))),
            None if self.contingency() => {
                let at = format::date_time(ide.dh_emi);
                lines.push(format!(
                    "EMISSÃO EM CONTINGÊNCIA. Obrigatória a autorização em 168 horas após esta emissão ({at})"
                ));
            }
            None => lines.push("MDF-e SEM AUTORIZAÇÃO DE USO".to_owned()),
        }
        let Sheet { canvas, x, y, .. } = &mut self.sheet;
        *y += 1.6;
        canvas.draw_text(*x, *y, width, "PROTOCOLO DE AUTORIZAÇÃO", LABEL);
        let style = SMALL.bold();
        let lines = canvas.wrap(&lines.join("\n"), width, style);
        canvas.draw_lines(*x, *y + 2.4, width, &lines, style);
    }

    /// Tabela em toda a largura, que continua nas próximas folhas.
    fn table(&mut self, title: &str, columns: &[Column], rows: Rows) -> Result<(), PdfError> {
        // `true` se a linha já foi quebrada na largura das colunas, que não muda entre folhas.
        let mut rows = rows.into_iter().map(|row| (false, row));
        let mut next = rows.next();
        if next.is_some() && self.sheet.bottom - self.sheet.y < 4.4 + min_height() {
            self.start_page()?;
        }
        while next.is_some() {
            self.sheet.section(title);
            let mut table = Table::start(&mut self.sheet, columns);
            let bottom = self.sheet.bottom;
            while let Some((wrapped, row)) = next {
                let row = if wrapped {
                    row
                } else {
                    wrap_row(&self.sheet, columns, row)
                };
                let rest = table.row(&mut self.sheet, row, bottom);
                next = rest.map(|rest| (true, rest));
                if next.is_some() {
                    break;
                }
                next = rows.next();
            }
            let end = self.sheet.y;
            table.finish(&mut self.sheet, end);
            if next.is_some() {
                self.start_page()?;
            }
        }
        Ok(())
    }

    /// Duas tabelas lado a lado. Se não couberem, uma abaixo da outra.
    fn side_by_side(
        &mut self,
        left: (&str, &[Column], Rows),
        right: (&str, &[Column], Rows),
    ) -> Result<(), PdfError> {
        let (x, y, w) = (self.sheet.x, self.sheet.y, self.sheet.w);
        let rows = left.2.len().max(right.2.len());
        // Duas linhas de texto por linha da tabela, no pior caso.
        if y + 10.0 + rows as f32 * 6.0 > self.sheet.bottom {
            self.table(left.0, left.1, left.2)?;
            return self.table(right.0, right.1, right.2);
        }
        let half = (w - 2.0) / 2.0;
        self.sheet.w = half;
        self.table(left.0, left.1, left.2)?;
        let after = self.sheet.y;
        self.sheet.x = x + half + 2.0;
        self.sheet.y = y;
        self.table(right.0, right.1, right.2)?;
        self.sheet.x = x;
        self.sheet.w = w;
        self.sheet.y = self.sheet.y.max(after);
        Ok(())
    }

    fn road(&mut self, rodo: &Rodo) -> Result<(), PdfError> {
        let issuer = rodo.inf_antt.as_ref().and_then(|a| a.rntrc.as_deref());
        let tractor = &rodo.veic_tracao;
        let rntrc = |owner: Option<&fiscal_mdfe::types::Prop>| {
            // Veículo do próprio emitente não tem o grupo do proprietário.
            owner
                .map_or(issuer.unwrap_or_default(), |p| &p.rntrc)
                .to_owned()
        };
        let mut vehicles = vec![vec![
            text(&tractor.placa),
            text(rntrc(tractor.prop.as_ref())),
            text(tractor.uf.as_deref().unwrap_or_default()),
            text("Tração"),
        ]];
        vehicles.extend(rodo.veic_reboque.iter().map(|v| {
            vec![
                text(&v.placa),
                text(rntrc(v.prop.as_ref())),
                text(v.uf.as_deref().unwrap_or_default()),
                text("Reboque"),
            ]
        }));
        let drivers = tractor.condutor.iter();
        let drivers = drivers.map(|c| vec![text(format::tax_id(&c.cpf)), text(&c.x_nome)]);
        self.side_by_side(
            ("VEÍCULO", &VEHICLES, vehicles),
            ("CONDUTOR", &DRIVERS, drivers.collect()),
        )?;
        if let Some(antt) = &rodo.inf_antt {
            self.antt(antt)?;
        }
        Ok(())
    }

    fn antt(&mut self, antt: &InfAntt) -> Result<(), PdfError> {
        let toll = antt.vale_ped.iter().flat_map(|v| &v.disp).map(|d| {
            vec![
                text(format::tax_id(d.tax_id_pg.as_deref().unwrap_or_default())),
                text(format::tax_id(&d.cnpj_forn)),
                text(d.n_compra.as_deref().unwrap_or_default()),
                number(format::decimal(&d.v_vale_ped, 2)),
            ]
        });
        self.table("VALE PEDÁGIO", &TOLL, toll.collect())?;
        let ciot = antt.inf_ciot.iter();
        let ciot = ciot.map(|c| vec![text(&c.ciot), text(format::tax_id(&c.tax_id))]);
        let contractors = antt.inf_contratante.iter().map(|c| {
            vec![
                text(participant(&c.doc)),
                text(c.x_nome.as_deref().unwrap_or_default()),
            ]
        });
        self.side_by_side(
            ("CIOT", &CIOT, ciot.collect()),
            (
                "CONTRATANTES DO TRANSPORTE",
                &CONTRACTORS,
                contractors.collect(),
            ),
        )
    }

    fn air(&mut self, a: &Aereo) {
        self.sheet.section("AERONAVE, VOO E AERÓDROMOS");
        self.sheet.row(&[
            cell(1.0, "MARCA DE NACIONALIDADE", &a.nac),
            cell(1.0, "MARCA DE MATRÍCULA", &a.matr),
            cell(1.0, "NÚMERO DO VOO", &a.n_voo),
            cell(1.0, "DATA DO VOO", format::iso_date(&a.d_voo)),
            cell(1.0, "AERÓDROMO DE EMBARQUE", &a.c_aer_emb),
            cell(1.0, "AERÓDROMO DE DESTINO", &a.c_aer_des),
        ]);
    }

    fn water(&mut self, a: &Aquav) -> Result<(), PdfError> {
        let loading = a.inf_term_carreg.iter();
        let loading = loading.map(|t| vec![text(&t.c_term_carreg), text(&t.x_term_carreg)]);
        let unloading = a.inf_term_descarreg.iter();
        let unloading =
            unloading.map(|t| vec![text(&t.c_term_descarreg), text(&t.x_term_descarreg)]);
        self.side_by_side(
            ("TERMINAIS DE CARREGAMENTO", &TERMINALS, loading.collect()),
            (
                "TERMINAIS DE DESCARREGAMENTO",
                &TERMINALS,
                unloading.collect(),
            ),
        )?;
        let navigation = match a.tp_nav.as_deref() {
            Some("0") => "Interior",
            Some("1") => "Cabotagem",
            _ => "",
        };
        self.sheet.section("VIAGEM");
        self.sheet.row(&[
            cell(1.0, "NÚMERO DA VIAGEM", &a.n_viag),
            cell(1.0, "IRIN DO NAVIO", &a.irin),
            cell(1.0, "PORTO DE EMBARQUE", &a.c_prt_emb),
            cell(1.0, "PORTO DE DESTINO", &a.c_prt_dest),
            cell(
                1.0,
                "PORTO DE TRANSBORDO",
                a.prt_trans.as_deref().unwrap_or_default(),
            ),
            cell(1.0, "NAVEGAÇÃO", navigation),
        ]);
        let barges = a.inf_emb_comb.iter();
        let barges = barges.map(|b| vec![text(&b.c_emb_comb), text(&b.x_balsa)]);
        self.table("EMBARCAÇÕES DO COMBOIO", &TERMINALS, barges.collect())?;
        let cargo = a.inf_unid_carga_vazia.iter().map(|u| {
            let kind = cargo_unit(&u.tp_unid_carga_vazia);
            vec![text(kind), text(&u.id_unid_carga_vazia)]
        });
        let vehicles = a.inf_unid_transp_vazia.iter().map(|u| {
            let kind = transport_unit(&u.tp_unid_transp_vazia);
            vec![text(kind), text(&u.id_unid_transp_vazia)]
        });
        let empty = cargo.chain(vehicles).collect();
        self.table("UNIDADES VAZIAS", &EMPTY_UNITS, empty)
    }

    fn rail(&mut self, f: &Ferrov) -> Result<(), PdfError> {
        let wagons = f.vag.iter().map(|v| {
            vec![
                text(&v.serie),
                text(&v.n_vag),
                text(v.n_seq.as_deref().unwrap_or_default()),
                text(v.tp_vag.as_deref().unwrap_or_default()),
                number(format::decimal(&v.tu, 3)),
                number(format::decimal(&v.peso_bc, 3)),
                number(format::decimal(&v.peso_r, 3)),
            ]
        });
        self.table("INFORMAÇÕES DOS VAGÕES", &WAGONS, wagons.collect())
    }

    /// Último quadro do leiaute do Manual.
    fn notes(&mut self) -> Result<(), PdfError> {
        let info = self.doc.mdfe.inf_adic.as_ref();
        let fisco = info.and_then(|i| i.inf_ad_fisco.clone());
        let notes = info.and_then(|i| i.inf_cpl.clone());
        let lines: CellLines = notes.into_iter().chain(fisco).map(Line::Text).collect();
        let rows = if lines.is_empty() {
            vec![]
        } else {
            vec![vec![lines]]
        };
        self.table("OBSERVAÇÕES", &NOTES, rows)
    }

    /// Percurso, valor da carga, produto predominante e lacres.
    fn cargo(&mut self) -> Result<(), PdfError> {
        let doc = self.doc;
        let ide = &doc.mdfe.ide;
        let product = doc.mdfe.prod_pred.as_ref();
        let needed = 4.4 + 6.4 * if product.is_some() { 3.0 } else { 2.0 };
        if self.sheet.bottom - self.sheet.y < needed {
            self.start_page()?;
        }
        let loading: Vec<&str> = ide.inf_mun_carrega.iter().map(|m| &*m.x_mun).collect();
        let route: Vec<&str> = ide.inf_percurso.iter().map(String::as_str).collect();
        let mut seals = doc.mdfe.lacres.clone();
        if let Modal::Rodo(rodo) = &doc.mdfe.modal {
            seals.extend(rodo.lac_rodo.iter().cloned());
        }
        let trip = ide.dh_ini_viagem.map(format::date_time);
        let value = VALUE.shrink();
        self.sheet.section("DADOS DA VIAGEM E DA CARGA");
        self.sheet.row(&[
            cell(3.0, "MUNICÍPIOS DE CARREGAMENTO", loading.join(", ")).style(value),
            cell(2.0, "UF DO PERCURSO", route.join(", ")).style(value),
            cell(1.6, "INÍCIO DA VIAGEM", trip.unwrap_or_default()),
        ]);
        self.sheet.row(&[
            cell(
                1.6,
                "VALOR TOTAL DA CARGA",
                format!("R$ {}", money(doc.cargo_value)),
            ),
            cell(5.0, "LACRES", seals.join(", ")).style(value),
        ]);
        if let Some(product) = product {
            self.product(product);
        }
        Ok(())
    }

    fn product(&mut self, p: &ProdPred) {
        let place = |local: &LocalLotacao| match local {
            LocalLotacao::Cep { cep } => format::zip_code(cep),
            LocalLotacao::Coordenadas {
                latitude,
                longitude,
            } => format!("{latitude}, {longitude}"),
        };
        let lot = p.inf_lotacao.as_ref();
        let from = lot.map(|l| place(&l.inf_local_carrega));
        let to = lot.map(|l| place(&l.inf_local_descarrega));
        self.sheet.row(&[
            cell(2.6, "PRODUTO PREDOMINANTE", &p.x_prod),
            cell(1.7, "TIPO DE CARGA", cargo_kind(&p.tp_carga)).style(VALUE.shrink()),
            cell(0.8, "NCM", p.ncm.as_deref().unwrap_or_default()),
            cell(1.1, "GTIN", p.c_ean.as_deref().unwrap_or_default()).style(VALUE.shrink()),
            cell(1.1, "CARREGAMENTO", from.unwrap_or_default()).style(VALUE.shrink()),
            cell(1.1, "DESCARREGAMENTO", to.unwrap_or_default()).style(VALUE.shrink()),
        ]);
    }
}

const VEHICLES: [Column; 4] = [
    column("PLACA", 1.0, Left),
    column("RNTRC", 1.0, Left),
    column("UF", 0.5, Left),
    column("TIPO", 0.9, Left),
];
const DRIVERS: [Column; 2] = [column("CPF", 1.0, Left), column("NOME", 3.0, Left)];
const TOLL: [Column; 4] = [
    column("RESPONSÁVEL", 1.0, Left),
    column("FORNECEDOR", 1.0, Left),
    column("Nº COMPROVANTE", 1.2, Left),
    column("VALOR", 0.6, Right),
];
const CIOT: [Column; 2] = [column("CIOT", 1.0, Left), column("RESPONSÁVEL", 1.4, Left)];
const CONTRACTORS: [Column; 2] = [column("CNPJ / CPF", 1.0, Left), column("NOME", 2.0, Left)];
const TERMINALS: [Column; 2] = [column("CÓDIGO", 1.0, Left), column("NOME", 4.0, Left)];
const EMPTY_UNITS: [Column; 2] = [
    column("TIPO", 1.0, Left),
    column("IDENTIFICAÇÃO", 4.0, Left),
];
const WAGONS: [Column; 7] = [
    column("SÉRIE DE IDENT.", 1.0, Left),
    column("NÚM. IDENT.", 1.2, Left),
    column("SEQ.", 0.7, Left),
    column("TIPO", 0.7, Left),
    column("TON. ÚTIL", 1.0, Right),
    column("PESO BC (TON)", 1.0, Right),
    column("PESO REAL (TON)", 1.0, Right),
];
const DOCUMENTS: [Column; 4] = [
    column("DOCUMENTOS FISCAIS VINCULADOS AO MANIFESTO", 3.0, Left),
    column("MUNICÍPIO DE DESCARREGAMENTO", 1.6, Left),
    column("UNIDADE DE TRANSPORTE", 1.5, Left),
    column("UNIDADE DE CARGA", 1.5, Left),
];
const INSURANCE: [Column; 4] = [
    column("RESPONSÁVEL", 1.3, Left),
    column("SEGURADORA", 2.0, Left),
    column("APÓLICE", 1.0, Left),
    column("AVERBAÇÕES", 2.0, Left),
];
const NOTES: [Column; 1] = [column("INFORMAÇÕES DO CONTRIBUINTE E DO FISCO", 1.0, Left)];

fn text(value: impl Into<String>) -> CellLines {
    vec![Line::Text(value.into())]
}

fn number(value: String) -> CellLines {
    vec![Line::Number(value)]
}

fn labeled(label: &str, value: &str) -> String {
    match value {
        "" => String::new(),
        value => format!("{label} {value}"),
    }
}

fn weight(unit: &str, value: &str) -> (&'static str, String) {
    let label = match unit {
        "02" => "PESO TOTAL (TON)",
        _ => "PESO TOTAL (KG)",
    };
    (label, format::decimal(value, 2))
}

fn participant(doc: &DocParticipante) -> String {
    match doc {
        DocParticipante::Cpf(id) | DocParticipante::Cnpj(id) => format::tax_id(id),
        DocParticipante::IdEstrangeiro(id) => id.clone(),
    }
}

/// Uma linha para cada documento descarregado no município.
fn documents(city: &MunDescarga) -> Rows {
    let cte = city.inf_cte.iter();
    let cte = cte.map(|d| ("CT-e", &d.ch_cte, &d.inf_unid_transp, &d.peri));
    let nfe = city.inf_nfe.iter();
    let nfe = nfe.map(|d| ("NF-e", &d.ch_nfe, &d.inf_unid_transp, &d.peri));
    let mdfe = city.inf_mdfe.iter();
    let mdfe = mdfe.map(|d| ("MDF-e", &d.ch_mdfe, &d.inf_unid_transp, &d.peri));
    cte.chain(nfe)
        .chain(mdfe)
        .map(|(kind, key, units, dangerous)| {
            let mut document = vec![Line::Number(format!("{kind}  {}", format::access_key(key)))];
            document.extend(dangerous.iter().map(dangerous_goods));
            vec![
                document,
                text(&city.x_mun),
                transport_units(units),
                cargo_units(units),
            ]
        })
        .collect()
}

fn dangerous_goods(p: &Peri) -> Line {
    let name = p.x_nome_ae.as_deref().unwrap_or_default();
    let class = labeled("classe", p.x_cla_risco.as_deref().unwrap_or_default());
    let group = labeled("grupo", p.gr_emb.as_deref().unwrap_or_default());
    let quantity = labeled("quantidade", &p.q_tot_prod);
    let parts = format::join(&[name, &class, &group, &quantity], ", ");
    Line::Note(format!("Produto perigoso ONU {}: {parts}", p.n_onu))
}

fn transport_units(units: &[UnidTransp]) -> CellLines {
    let unit = |u: &UnidTransp| {
        let kind = transport_unit(&u.tp_unid_transp);
        let seals = labeled("lacres", &u.lac_unid_transp.join(", "));
        Line::Text(format::join(&[kind, &u.id_unid_transp, &seals], " "))
    };
    units.iter().map(unit).collect()
}

fn cargo_units(units: &[UnidTransp]) -> CellLines {
    let units = units.iter().flat_map(|u| &u.inf_unid_carga);
    units
        .map(|u| {
            let kind = cargo_unit(&u.tp_unid_carga);
            let seals = labeled("lacres", &u.lac_unid_carga.join(", "));
            Line::Text(format::join(&[kind, &u.id_unid_carga, &seals], " "))
        })
        .collect()
}

fn insurance(seg: &Seg) -> Vec<CellLines> {
    let who = match &*seg.inf_resp.resp_seg {
        "1" => "Emitente",
        "2" => "Contratante",
        other => other,
    };
    let id = format::tax_id(seg.inf_resp.tax_id.as_deref().unwrap_or_default());
    let insurer = seg.inf_seg.as_ref().map(|s| {
        let id = format::tax_id(&s.cnpj);
        format::join(&[&s.x_seg, &id], " - ")
    });
    vec![
        text(format::join(&[who, &id], " - ")),
        text(insurer.unwrap_or_default()),
        text(seg.n_apol.as_deref().unwrap_or_default()),
        text(seg.n_aver.join(", ")),
    ]
}

fn transport_unit(kind: &str) -> &str {
    match kind {
        "1" => "Rodoviário Tração",
        "2" => "Rodoviário Reboque",
        "3" => "Navio",
        "4" => "Balsa",
        "5" => "Aeronave",
        "6" => "Vagão",
        "7" => "Outros",
        other => other,
    }
}

fn cargo_unit(kind: &str) -> &str {
    match kind {
        "1" => "Container",
        "2" => "ULD",
        "3" => "Pallet",
        "4" => "Outros",
        other => other,
    }
}

fn cargo_kind(kind: &str) -> &str {
    match kind {
        "01" => "Granel sólido",
        "02" => "Granel líquido",
        "03" => "Frigorificada",
        "04" => "Conteinerizada",
        "05" => "Carga geral",
        "06" => "Neogranel",
        "07" => "Perigosa (granel sólido)",
        "08" => "Perigosa (granel líquido)",
        "09" => "Perigosa (carga frigorificada)",
        "10" => "Perigosa (conteinerizada)",
        "11" => "Perigosa (carga geral)",
        "12" => "Granel pressurizada",
        other => other,
    }
}
