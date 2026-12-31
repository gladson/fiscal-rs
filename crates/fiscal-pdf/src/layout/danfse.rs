//! DANFSe em folha A4.
//!
//! As posições e os tamanhos são os da NT SE/CGNFS-e 008/2026. A NT manda usar uma página só:
//! a descrição do serviço e as informações complementares dividem o espaço que sobra dos
//! outros quadros. A nota municipal usa os mesmos quadros e pode continuar em outra folha.

use fiscal_core::newtypes::Cents;

use super::{fonts, new_canvas};
use crate::engine::canvas::{Canvas, TextStyle};
use crate::extract::nfse::{DanfseDoc, DanfseIbsCbs, DanfseIssqn, DanfseParty, DanfseRecipient};
use crate::format::{self, money};
use crate::{DanfseOptions, PdfError};

/// Borda da página. A NT aceita de 1,5 a 2 mm.
const BORDER: f32 = 2.0;
/// Início de cada uma das quatro colunas.
const COLUMNS: [f32; 4] = [3.0, 54.1, 105.1, 156.2];
const RIGHT: f32 = 207.0;
const WIDTH: f32 = RIGHT - COLUMNS[0];
const BOTTOM: f32 = 294.0;
const ROW: f32 = 6.45;
/// Quadro que só tem uma frase.
const NOTICE: f32 = 3.6;
const PAD: f32 = 0.8;

const TITLE: TextStyle = TextStyle::new(7.0).bold();
const LABEL: TextStyle = TextStyle::new(6.0).bold().shrink();
const TEXT: TextStyle = TextStyle::new(7.0);
const SMALL: TextStyle = TextStyle::new(6.0);
const HEADING: TextStyle = TextStyle::new(9.0).bold().center();

/// Cinza do fundo dos títulos e, na NT, da marca d'água.
const SHADE: f32 = 0.95;
const WATERMARK: f32 = 0.65;

/// Campo: coluna, quantas colunas ocupa, título e conteúdo.
struct Field(usize, usize, &'static str, String);

type Line = Vec<Field>;

/// Quadro com título.
enum Block {
    /// O título ocupa a primeira coluna da primeira linha.
    Fields(&'static str, Vec<Line>),
    /// Quadro suprimido, com o motivo.
    Notice(&'static str),
}

impl Block {
    fn height(&self) -> f32 {
        match self {
            Self::Fields(_, lines) => lines.len() as f32 * ROW,
            Self::Notice(_) => NOTICE,
        }
    }
}

pub(crate) fn render(doc: &DanfseDoc, options: &DanfseOptions) -> Result<Vec<u8>, PdfError> {
    let (canvas, logo) = new_canvas(fonts!(options), options.logo.as_deref())?;
    let mut danfse = Danfse {
        canvas,
        doc,
        options,
        logo,
        y: 0.0,
    };
    danfse.draw()?;
    let id = if doc.access_key.is_empty() {
        &doc.number
    } else {
        &doc.access_key
    };
    danfse.canvas.finish(&format!("DANFSe {id}"))
}

struct Danfse<'a> {
    canvas: Canvas,
    doc: &'a DanfseDoc,
    options: &'a DanfseOptions,
    logo: Option<usize>,
    y: f32,
}

impl Danfse<'_> {
    fn draw(&mut self) -> Result<(), PdfError> {
        self.start_page()?;
        for block in self.people() {
            self.block(&block);
        }
        let taxes = self.taxes();
        let stub = if self.options.receipt_stub {
            ROW + 1.0
        } else {
            0.0
        };
        let taxes_height: f32 = taxes.iter().map(Block::height).sum();

        self.service_header();
        let step = TEXT.line_height();
        let width = WIDTH - 2.0 * PAD;
        let approximate = self.canvas.wrap(&self.doc.approximate_taxes, width, TEXT);
        // Título das informações complementares e linha dos totais aproximados.
        let fixed = taxes_height + stub + 4.4 + approximate.len() as f32 * step + 1.0;
        let room = ((BOTTOM - self.y - fixed) / step).floor().max(0.0) as usize;
        let (description, info, rest) = self.share(room, width);

        let origin = COLUMNS[0] + PAD;
        self.y = self
            .canvas
            .draw_lines(origin, self.y, width, &description, TEXT)
            + 0.5;
        for block in &taxes {
            self.block(block);
        }
        self.rule();
        let title = "INFORMAÇÕES COMPLEMENTARES";
        self.canvas
            .draw_text(origin, self.y + 0.4, width, title, TITLE);
        self.y += 3.8;
        let after = self.canvas.draw_lines(origin, self.y, width, &info, TEXT);
        self.canvas
            .draw_lines(origin, after, width, &approximate, TEXT);
        if self.options.receipt_stub {
            self.stub();
        }
        self.continuation(rest)
    }

    /// Divide as linhas livres entre a descrição do serviço e as informações complementares.
    ///
    /// No padrão nacional, o que não couber termina em reticências, como a NT pede. Na nota
    /// municipal, vai para outra folha: é o terceiro valor.
    fn share(&self, room: usize, width: f32) -> (Vec<String>, Vec<String>, Vec<String>) {
        let doc = self.doc;
        let (description, info) = if doc.municipal {
            (
                doc.service.description.clone(),
                doc.additional_info.join("\n"),
            )
        } else {
            let info = doc.additional_info.join(" | ");
            (
                ellipsis(&doc.service.description, 1300),
                ellipsis(&info, 2000),
            )
        };
        let mut description = self.canvas.wrap(&description, width, TEXT);
        let mut info = self.canvas.wrap(&info, width, TEXT);
        if description.len() + info.len() <= room {
            return (description, info, Vec::new());
        }
        // Cada texto tem garantida a metade do espaço e usa o que o outro deixar.
        let for_info = info
            .len()
            .min((room / 2).max(room.saturating_sub(description.len())));
        let for_description = description.len().min(room - for_info);
        let mut rest = Vec::new();
        let cuts = [
            (&mut description, for_description, "DESCRIÇÃO DO SERVIÇO"),
            (&mut info, for_info, "INFORMAÇÕES COMPLEMENTARES"),
        ];
        for (lines, count, title) in cuts {
            if lines.len() <= count {
                continue;
            }
            if doc.municipal {
                // A última linha avisa que o texto continua.
                let left = lines.split_off(count.saturating_sub(1));
                rest.push(format!("{title} (CONTINUAÇÃO)"));
                rest.extend(left);
                lines.push("Continua na próxima folha".into());
            } else {
                lines.truncate(count);
                if let Some(last) = lines.last_mut() {
                    // `draw_text` corta a linha se as reticências não couberem.
                    last.push_str(" ...");
                }
            }
        }
        (description, info, rest)
    }

    fn continuation(&mut self, mut rest: Vec<String>) -> Result<(), PdfError> {
        let step = TEXT.line_height();
        while !rest.is_empty() {
            self.start_page()?;
            self.rule();
            let room = ((BOTTOM - self.y - 1.0) / step).floor() as usize;
            let next = rest.split_off(rest.len().min(room));
            let width = WIDTH - 2.0 * PAD;
            let origin = COLUMNS[0] + PAD;
            self.canvas
                .draw_lines(origin, self.y + 0.6, width, &rest, TEXT);
            rest = next;
        }
        Ok(())
    }

    fn start_page(&mut self) -> Result<(), PdfError> {
        let doc = self.doc;
        self.canvas.add_page(210.0, 297.0);
        let marks = [
            (doc.cancelled || self.options.cancelled, "CANCELADA"),
            (doc.replaced || self.options.replaced, "SUBSTITUÍDA"),
        ];
        let marks = marks.into_iter().filter(|(show, _)| *show);
        let extra = self.options.watermark.iter().cloned();
        let marks: Vec<String> = extra.chain(marks.map(|(_, text)| text.into())).collect();
        self.canvas.draw_watermark(&marks, WATERMARK);
        self.canvas
            .draw_border(BORDER, BORDER, 210.0 - 2.0 * BORDER, 297.0 - 2.0 * BORDER);
        self.header();
        self.identification()
    }

    fn header(&mut self) {
        let doc = self.doc;
        let (top, height) = (3.0, 11.6);
        let canvas = &mut self.canvas;
        canvas.fill_rect(COLUMNS[0], top, WIDTH, height, SHADE);
        match self.logo {
            Some(logo) => canvas.draw_image(logo, 4.9, 4.4, 40.0, 8.5),
            None => canvas.draw_text(4.9, 5.4, 44.0, "NFS-e", TextStyle::new(18.0).bold()),
        }
        let titles = if doc.municipal {
            ["NFS-e", "Nota Fiscal de Serviço Eletrônica"]
        } else {
            ["DANFSe v2.0", "Documento Auxiliar da NFS-e"]
        };
        let after = canvas.draw_lines(COLUMNS[1], top + 0.3, 101.9, &titles, HEADING);
        if doc.homologation {
            let notice = "NFS-e SEM VALIDADE JURÍDICA";
            canvas.draw_text(COLUMNS[1], after, 101.9, notice, HEADING.red());
        }
        let (x, w) = (COLUMNS[3], RIGHT - COLUMNS[3]);
        let city = self.options.city.as_ref().unwrap_or(&doc.city);
        let city = labeled("Município", city);
        canvas.draw_text(x, top + 0.4, w, &city, TextStyle::new(8.0).shrink());
        let environment = match (doc.municipal, doc.homologation) {
            (true, _) => "",
            (false, true) => "Homologação",
            (false, false) => "Produção",
        };
        let lines = [
            labeled("Ambiente Gerador", &doc.generator),
            labeled("Tipo de Ambiente", environment),
        ];
        canvas.draw_lines(x, top + 5.6, w, &lines, SMALL.shrink());
        self.y = top + height;
        self.rule();
    }

    fn identification(&mut self) -> Result<(), PdfError> {
        let doc = self.doc;
        let top = self.y;
        let key = if doc.municipal {
            let code = Field(0, 1, "CÓDIGO DE VERIFICAÇÃO", doc.verification_code.clone());
            let mut line = vec![code];
            if !doc.access_key.is_empty() {
                line.push(Field(
                    1,
                    2,
                    "CHAVE DE ACESSO NACIONAL",
                    doc.access_key.clone(),
                ));
            }
            line
        } else {
            vec![Field(
                0,
                3,
                "CHAVE DE ACESSO DA NFS-E",
                doc.access_key.clone(),
            )]
        };
        let date = |text: &String| format::iso_date_time(text);
        // A competência pode vir com hora.
        let competence = doc.competence.split('T').next().unwrap_or_default();
        let rps = |rps, dps| if doc.municipal { rps } else { dps };
        let mut lines = vec![
            key,
            vec![
                Field(0, 1, "NÚMERO DA NFS-E", doc.number.clone()),
                Field(1, 1, "COMPETÊNCIA DA NFS-E", format::iso_date(competence)),
                Field(
                    2,
                    1,
                    "DATA E HORA DA EMISSÃO DA NFS-E",
                    date(&doc.issued_at),
                ),
            ],
            vec![
                Field(
                    0,
                    1,
                    rps("NÚMERO DO RPS", "NÚMERO DA DPS"),
                    doc.dps_number.clone(),
                ),
                Field(
                    1,
                    1,
                    rps("SÉRIE DO RPS", "SÉRIE DA DPS"),
                    doc.dps_series.clone(),
                ),
                Field(
                    2,
                    1,
                    rps("DATA DA EMISSÃO DO RPS", "DATA E HORA DA EMISSÃO DA DPS"),
                    date(&doc.dps_issued_at),
                ),
            ],
        ];
        if !doc.municipal {
            lines.push(vec![
                Field(0, 1, "EMITENTE DA NFS-E", doc.issued_by.clone()),
                Field(1, 1, "SITUAÇÃO DA NFS-E", doc.status.clone()),
                Field(2, 1, "FINALIDADE", doc.purpose.clone()),
            ]);
            let shaded = top + 3.0 * 6.9;
            self.canvas.fill_rect(COLUMNS[0], shaded, 50.9, 6.9, SHADE);
        }
        for line in lines {
            for Field(column, span, label, value) in line {
                let (x, w) = extent(column, span);
                self.canvas
                    .draw_text(x + PAD, self.y + 0.5, w - PAD, label, TITLE.shrink());
                self.value(x, self.y + 3.4, w, &value);
            }
            self.y += 6.9;
        }
        let bottom = top + 4.0 * 6.9;
        self.y = bottom;
        self.qr_code(top)?;
        self.y = bottom + 0.2;
        Ok(())
    }

    fn qr_code(&mut self, top: f32) -> Result<(), PdfError> {
        let doc = self.doc;
        let url = self.options.consult_url.as_ref();
        let Some(url) = url.or(doc.consult_url.as_ref()) else {
            return Ok(());
        };
        // Com a margem clara, o código fica com mais que os 15,2 mm da NT.
        let size = 19.5;
        let x = 182.4 - size / 2.0;
        self.canvas.draw_qrcode(x, top, size, url)?;
        let text = if doc.municipal {
            "A autenticidade desta NFS-e pode ser verificada pela leitura deste código QR"
        } else {
            "A autenticidade desta NFS-e pode ser verificada pela leitura deste código QR ou pela \
             consulta da chave de acesso no portal nacional da NFS-e"
        };
        let (x, w) = (COLUMNS[3], RIGHT - COLUMNS[3] - PAD);
        let lines = self.canvas.wrap(text, w, SMALL);
        self.canvas.draw_lines(x, top + 19.6, w, &lines, SMALL);
        Ok(())
    }

    fn people(&self) -> Vec<Block> {
        let doc = self.doc;
        let mut provider = party(&doc.provider, true);
        if !doc.municipal || !doc.simples.is_empty() {
            provider.push(vec![
                Field(
                    0,
                    2,
                    "Simples Nacional na Data de Competência",
                    doc.simples.clone(),
                ),
                Field(
                    2,
                    2,
                    "Regime de Apuração Tributária pelo SN",
                    doc.simples_regime.clone(),
                ),
            ]);
        }
        let person = |title, data: &Option<DanfseParty>, missing| match data {
            Some(data) => Block::Fields(title, party(data, true)),
            None => Block::Notice(missing),
        };
        let mut blocks = vec![
            Block::Fields("PRESTADOR / FORNECEDOR", provider),
            person(
                "TOMADOR / ADQUIRENTE",
                &doc.customer,
                "TOMADOR/ADQUIRENTE DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
            ),
        ];
        match &doc.recipient {
            DanfseRecipient::Other(data) => {
                blocks.push(Block::Fields(
                    "DESTINATÁRIO DA OPERAÇÃO",
                    party(data, false),
                ));
            }
            DanfseRecipient::Customer => blocks.push(Block::Notice(
                "O DESTINATÁRIO É O PRÓPRIO TOMADOR/ADQUIRENTE DA OPERAÇÃO",
            )),
            DanfseRecipient::Unknown if doc.municipal => {}
            DanfseRecipient::Unknown => blocks.push(Block::Notice(
                "DESTINATÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
            )),
        }
        if doc.intermediary.is_some() || !doc.municipal {
            blocks.push(person(
                "INTERMEDIÁRIO DA OPERAÇÃO",
                &doc.intermediary,
                "INTERMEDIÁRIO DA OPERAÇÃO NÃO IDENTIFICADO NA NFS-e",
            ));
        }
        blocks
    }

    fn service_header(&mut self) {
        let s = &self.doc.service;
        self.block(&Block::Fields(
            "SERVIÇO PRESTADO",
            vec![vec![
                Field(
                    1,
                    1,
                    "Código de Tributação Nacional / Municipal",
                    s.code.clone(),
                ),
                Field(2, 1, "Código da NBS", s.nbs.clone()),
                Field(
                    3,
                    1,
                    "Local da Prestação / Sigla UF / País",
                    s.place.clone(),
                ),
            ]],
        ));
        let (x, w) = (COLUMNS[0] + PAD, WIDTH - 2.0 * PAD);
        if !s.code_description.is_empty() {
            let text = ellipsis(&s.code_description, 170);
            self.canvas.draw_text(x, self.y, w, &text, TEXT);
            self.y += 3.2;
        }
        self.canvas
            .draw_text(x, self.y, w, "Descrição do Serviço", LABEL);
        self.y += 2.7;
    }

    fn taxes(&self) -> Vec<Block> {
        let doc = self.doc;
        let mut blocks = vec![match &doc.issqn {
            Some(issqn) => Block::Fields("TRIBUTAÇÃO MUNICIPAL (ISSQN)", self.issqn(issqn)),
            None => Block::Notice("TRIBUTAÇÃO MUNICIPAL (ISSQN) - OPERAÇÃO NÃO SUJEITA AO ISSQN"),
        }];
        blocks.push(self.federal());
        match &doc.ibs_cbs {
            Some(tax) => blocks.push(ibs_cbs(tax)),
            None if doc.municipal => {}
            None => blocks.push(ibs_cbs(&DanfseIbsCbs::default())),
        }
        blocks.push(self.totals());
        blocks
    }

    fn issqn(&self, i: &DanfseIssqn) -> Vec<Line> {
        let discount = self.doc.totals.unconditional_discount;
        let mut lines = vec![vec![
            Field(1, 1, "Tipo de Tributação do ISSQN", i.kind.clone()),
            Field(
                2,
                2,
                "Município / Sigla UF / País de Incidência do ISSQN",
                i.place.clone(),
            ),
        ]];
        let optional = [
            vec![
                Field(
                    0,
                    1,
                    "Regime Especial de Tributação do ISSQN",
                    i.special_regime.clone(),
                ),
                Field(1, 1, "Tipo de Imunidade do ISSQN", i.immunity.clone()),
                Field(
                    2,
                    1,
                    "Suspensão da Exigibilidade do ISSQN",
                    i.suspension.clone(),
                ),
                Field(
                    3,
                    1,
                    "Número Processo Suspensão",
                    i.suspension_process.clone(),
                ),
            ],
            vec![
                Field(0, 1, "Benefício Municipal", i.benefit.clone()),
                Field(1, 1, "Cálculo do BM", reais(i.benefit_value)),
                Field(2, 1, "Total Deduções/Reduções", reais(i.deductions)),
                Field(3, 1, "Desconto Incondicionado", reais(discount)),
            ],
        ];
        let filled = |line: &Line| line.iter().any(|f| !f.3.is_empty());
        lines.extend(optional.into_iter().filter(filled));
        lines.push(vec![
            Field(0, 1, "BC ISSQN", reais(i.base)),
            Field(1, 1, "Alíquota Aplicada", percent(&i.rate)),
            Field(2, 1, "Retenção do ISSQN", i.withholding.clone()),
            Field(3, 1, "ISSQN Apurado", reais(i.value)),
        ]);
        lines
    }

    fn federal(&self) -> Block {
        let doc = self.doc;
        let f = &doc.federal;
        let mut lines = vec![vec![
            Field(1, 1, "IRRF", reais(f.irrf)),
            Field(
                2,
                1,
                "Contribuição Previdenciária - Retida",
                reais(f.social_security),
            ),
            Field(
                3,
                1,
                "Contribuições Sociais - Retidas",
                reais(f.contributions),
            ),
        ]];
        if doc.municipal {
            lines.push(vec![
                Field(0, 1, "PIS", reais(f.pis)),
                Field(1, 1, "COFINS", reais(f.cofins)),
            ]);
        } else if doc.competence.get(..4).is_none_or(|year| year <= "2026") {
            // PIS e COFINS acabam em 2026.
            lines.push(vec![
                Field(0, 1, "PIS - Débito Apuração Própria", reais(f.pis)),
                Field(1, 1, "COFINS - Débito Apuração Própria", reais(f.cofins)),
                Field(
                    2,
                    2,
                    "Descrição Contrib. Sociais - Retidas",
                    f.contributions_kind.clone(),
                ),
            ]);
        }
        Block::Fields("TRIBUTAÇÃO FEDERAL (EXCETO CBS)", lines)
    }

    fn totals(&self) -> Block {
        let t = &self.doc.totals;
        let mut second = vec![
            Field(
                0,
                1,
                "Total das Retenções (ISSQN / Federais)",
                reais(t.withholdings),
            ),
            Field(1, 1, "VALOR LÍQUIDO DA NFS-e", reais(t.net)),
        ];
        if !self.doc.municipal || t.ibs_cbs.is_some() {
            second.push(Field(2, 1, "Total do IBS/CBS", reais(t.ibs_cbs)));
            let label = "VALOR LÍQUIDO DA NFS-e + IBS/CBS";
            second.push(Field(3, 1, label, reais(t.net_with_ibs_cbs)));
        }
        Block::Fields(
            "VALOR TOTAL DA NFS-E",
            vec![
                vec![
                    Field(1, 1, "VALOR DA OPERAÇÃO / SERVIÇO", reais(t.service)),
                    Field(
                        2,
                        1,
                        "Desconto Incondicionado",
                        reais(t.unconditional_discount),
                    ),
                    Field(3, 1, "Desconto Condicionado", reais(t.conditional_discount)),
                ],
                second,
            ],
        )
    }

    fn rule(&mut self) {
        self.canvas
            .draw_line((COLUMNS[0], self.y), (RIGHT, self.y), None);
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Notice(text) => {
                self.canvas
                    .fill_rect(COLUMNS[0], self.y, WIDTH, NOTICE, SHADE);
                self.canvas
                    .draw_text(COLUMNS[0], self.y + 0.4, WIDTH, text, TITLE.center());
                self.rule();
                self.y += NOTICE;
            }
            Block::Fields(title, lines) => {
                let (x, w) = extent(0, 1);
                self.canvas.fill_rect(x, self.y, w, ROW, SHADE);
                self.canvas
                    .draw_text(x + PAD, self.y + 0.4, w - PAD, title, TITLE.shrink());
                self.rule();
                for line in lines {
                    for Field(column, span, label, value) in line {
                        self.field(*column, *span, label, value);
                    }
                    self.y += ROW;
                }
            }
        }
    }

    fn field(&mut self, column: usize, span: usize, label: &str, value: &str) {
        let (x, w) = extent(column, span);
        // Os títulos em maiúsculas são dos valores que a NT destaca.
        let highlighted = label.starts_with("VALOR");
        if label.ends_with("+ IBS/CBS") {
            self.canvas.fill_rect(x, self.y, w, ROW, SHADE);
        }
        let style = if highlighted { TITLE.shrink() } else { LABEL };
        self.canvas
            .draw_text(x + PAD, self.y + 0.4, w - PAD, label, style);
        self.value(x, self.y + 3.0, w, value);
    }

    /// Campo sem informação sai com um traço. Valor em reais nunca é cortado.
    fn value(&mut self, x: f32, y: f32, w: f32, value: &str) {
        let value = if value.is_empty() { "-" } else { value };
        let exact = value.starts_with("R$") || value.bytes().all(|b| b.is_ascii_alphanumeric());
        let style = if exact { TEXT.shrink() } else { TEXT };
        self.canvas
            .draw_text(x + PAD, y, w - 2.0 * PAD, value, style);
    }

    /// Canhoto, no pé da página.
    fn stub(&mut self) {
        let doc = self.doc;
        let top = BOTTOM - ROW;
        let id = if doc.access_key.is_empty() {
            &doc.verification_code
        } else {
            &doc.access_key
        };
        let fields = [
            (0, 1, "DATA CIENTIFICAÇÃO", String::new()),
            (1, 1, "IDENTIFICAÇÃO E ASSINATURA", String::new()),
            (
                2,
                2,
                "Nº NFS-e / CHAVE NFS-e",
                format::join(&[&doc.number, id], " / "),
            ),
        ];
        for (column, span, label, value) in fields {
            let (x, w) = extent(column, span);
            self.canvas.draw_rect(x, top, w, ROW);
            self.canvas
                .draw_text(x + PAD, top + 0.4, w - PAD, label, TITLE.shrink());
            self.canvas
                .draw_text(x + PAD, top + 3.2, w - 2.0 * PAD, &value, TEXT.shrink());
        }
    }
}

/// Posição e largura de um campo.
fn extent(column: usize, span: usize) -> (f32, f32) {
    let end = COLUMNS.get(column + span).copied().unwrap_or(RIGHT);
    (COLUMNS[column], end - COLUMNS[column])
}

fn party(p: &DanfseParty, with_registration: bool) -> Vec<Line> {
    let mut first = vec![Field(1, 1, "CNPJ / CPF / NIF", format::tax_id(&p.tax_id))];
    if with_registration {
        let label = "Indicador Municipal (Inscrição)";
        first.push(Field(2, 1, label, p.municipal_tax_id.clone()));
    }
    first.push(Field(3, 1, "Telefone", format::phone(&p.phone)));
    let city = format::join(&[&p.city, &p.state], " / ");
    let code = format::join(&[&p.city_code, &format::zip_code(&p.zip_code)], " / ");
    vec![
        first,
        vec![
            Field(0, 2, "Nome / Nome Empresarial", p.name.clone()),
            Field(2, 1, "Município / Sigla UF", city),
            Field(3, 1, "Código IBGE / CEP", code),
        ],
        vec![
            Field(0, 2, "Endereço", p.address.clone()),
            Field(2, 2, "E-mail", p.email.clone()),
        ],
    ]
}

fn ibs_cbs(t: &DanfseIbsCbs) -> Block {
    let several = |rates: &[&Option<String>]| {
        if rates.iter().all(|rate| rate.is_none()) {
            return String::new();
        }
        let rates: Vec<String> = rates
            .iter()
            .map(|rate| match rate {
                Some(_) => percent(rate),
                None => "-".into(),
            })
            .collect();
        rates.join(" / ")
    };
    let class = format::join(&[&t.cst, &t.c_class_trib], " / ");
    let operation = format::join(&[&t.operation, &t.place], " / ");
    Block::Fields(
        "TRIBUTAÇÃO IBS / CBS",
        vec![
            vec![
                Field(1, 1, "CST / cClassTrib", class),
                Field(
                    2,
                    2,
                    "Indicador de Operação / Código IBGE Incidência / Município Incidência / Sigla UF",
                    operation,
                ),
            ],
            vec![
                Field(
                    0,
                    1,
                    "Exclusões e Reduções da Base de Cálculo",
                    reais(t.exclusions),
                ),
                Field(
                    1,
                    1,
                    "Base de Cálculo Após Exclusões e Reduções",
                    reais(t.base),
                ),
                Field(
                    2,
                    1,
                    "Red. Alíquota IBS / Red. Alíquota CBS",
                    several(&[&t.state.reduction, &t.city.reduction, &t.cbs.reduction]),
                ),
                Field(
                    3,
                    1,
                    "Alíquota - IBS UF / IBS Mun",
                    several(&[&t.state.rate, &t.city.rate]),
                ),
            ],
            vec![
                Field(
                    0,
                    1,
                    "Alíq. Efetiva Municipal - IBS",
                    percent(&t.city.effective_rate),
                ),
                Field(1, 1, "Valor Apurado Municipal - IBS", reais(t.city.value)),
                Field(
                    2,
                    1,
                    "Alíq. Efetiva Estadual - IBS",
                    percent(&t.state.effective_rate),
                ),
                Field(3, 1, "Valor Apurado Estadual - IBS", reais(t.state.value)),
            ],
            vec![
                Field(0, 1, "Valor Total Apurado - IBS", reais(t.ibs_total)),
                Field(1, 1, "Alíquota - CBS", percent(&t.cbs.rate)),
                Field(
                    2,
                    1,
                    "Alíquota Efetiva - CBS",
                    percent(&t.cbs.effective_rate),
                ),
                Field(3, 1, "Valor Total Apurado - CBS", reais(t.cbs.value)),
            ],
        ],
    )
}

fn reais(value: Option<Cents>) -> String {
    value.map_or_else(String::new, |v| format!("R$ {}", money(v)))
}

fn percent(rate: &Option<String>) -> String {
    let rate = rate.as_deref();
    rate.map_or_else(String::new, |r| format!("{}%", format::decimal(r, 2)))
}

fn labeled(label: &str, value: &str) -> String {
    match value {
        "" => String::new(),
        value => format!("{label}: {value}"),
    }
}

/// Corta no limite de caracteres da NT, com reticências no fim.
fn ellipsis(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let cut: String = text.chars().take(limit - 3).collect();
    format!("{}...", cut.trim_end())
}
