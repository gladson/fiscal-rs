//! Regras dos campos da reforma que não dependem de conta de imposto.

use fiscal_core::types::{DFeReferenciadoData, InvoiceBuildData, InvoiceItemData, ReferenceDoc};
use fiscal_core::xml_builder::access_key::calculate_mod11;

use super::{AREAS_INCENTIVADAS, Codigo, Conferencia, Divergencia, TOLERANCIA};
use crate::calculo::dividir;
use crate::classificacao::{Documento, Grupo, Regra, classificar, indicador_operacao};
use crate::erro::{Erro, Result};
use fiscal_core::types::{SefazEnvironment, TaxRegime};

/// `tpRegimeIBSCBS` que não combina com o CRT (NT 2026.005, 2.1). A NT orienta o
/// preenchimento, mas não publicou código de rejeição.
pub const REGIME_DO_SIMPLES: &str = "fiscalbr:tpRegimeIBSCBS";
/// Falta ou sobra de `cAtivSN` (NT 2026.005, 2.2), sem código publicado.
pub const ATIVIDADE_DO_SIMPLES: &str = "fiscalbr:cAtivSN";
/// Grupos de IBS e CBS fora da tabela do Simples (NT 2026.005, 2.3), sem código
/// publicado.
pub const GRUPOS_DO_SIMPLES: &str = "fiscalbr:gTribSN";
/// Falta de campo obrigatório em `identProd` (NT 2025.002, LC02 a LC04), sem código
/// publicado.
pub const IDENTIFICACAO_DO_PRODUTO: &str = "fiscalbr:identProd";

/// NCM em que `indAutomotor` é obrigatório (LC04).
const NCM_COM_INDICADOR_AUTOMOTOR: [&str; 10] = [
    "86029000", "89019000", "89031900", "89032100", "89032200", "89032300", "89039300", "89039900",
    "89069000", "87116000",
];

/// Smartphone, que exige o IMEI (LC02).
const NCM_COM_IMEI: &str = "85171300";

/// CSOSN que o MEI pode usar na NF-e e na NFC-e (N12a-80 e N12a-81).
const CSOSN_DO_MEI: [&str; 4] = ["102", "300", "400", "900"];
const CSOSN_DO_MEI_NA_NFCE: [&str; 2] = ["102", "300"];
/// CFOP que o MEI pode usar com o CSOSN 102 e com o 900 (N12a-90).
const CFOP_DO_MEI_COM_102: [&str; 2] = ["5102", "6102"];
const CFOP_DO_MEI_COM_900: [&str; 32] = [
    "1202", "1904", "2202", "2904", "5202", "5904", "6202", "6904", "1501", "1503", "1504", "1505",
    "1506", "1553", "2501", "2503", "2504", "2505", "2506", "2553", "5501", "5502", "5504", "5505",
    "5551", "5933", "6501", "6502", "6504", "6505", "6551", "6933",
];
/// CFOP de devolução e de retorno que o MEI pode usar (I08-141).
const DEVOLUCAO_DO_MEI: [&str; 6] = ["1202", "1553", "2202", "2553", "5202", "6202"];

/// Tipo de nota de crédito ou de débito e os cClassTrib que ela aceita.
type Compativeis = (&'static str, &'static [&'static str]);
const CLASSES_DE_DEBITO: [Compativeis; 6] = [
    ("01", &["800002"]),
    ("02", &["811001"]),
    ("03", &["811002"]),
    ("05", &["800001"]),
    ("07", &["410030", "410029"]),
    ("08", &["811003"]),
];
const CLASSES_DE_CREDITO: [Compativeis; 2] = [("02", &["810001"]), ("05", &["800001"])];
/// cClassTrib, `tpNFDebito` e `tpNFCredito` em que ele pode ser usado (UB14-60).
const TIPO_DA_CLASSE: [(&str, &str, &str); 7] = [
    ("410030", "07", ""),
    ("800001", "05", "05"),
    ("800002", "01", ""),
    ("810001", "", "02"),
    ("811001", "02", ""),
    ("811002", "03", ""),
    ("811003", "08", ""),
];

/// Confere os campos da reforma que não são valores de IBS e CBS: tipo da nota de
/// crédito ou de débito, regime, Suframa, identificação adicional, contranota, `nDPI`,
/// valor líquido, ICMS previsto, documentos referenciados, pagamento antecipado, vínculo
/// com o pagamento e Simples Nacional.
///
/// Do MEI (CRT 4), confere também o CSOSN e o CFOP, pelas regras N12a-80 a N12a-91 da
/// NT 2024.001 v1.20 e I08-141 da NT 2025.002.
///
/// Uma lista vazia quer dizer que nenhuma divergência foi encontrada. O que falta nas
/// orientações das NTs, mas não tem rejeição publicada, sai com `rejeicao` igual a
/// `None` e um identificador deste crate: [`REGIME_DO_SIMPLES`],
/// [`ATIVIDADE_DO_SIMPLES`], [`GRUPOS_DO_SIMPLES`] ou [`IDENTIFICACAO_DO_PRODUTO`].
///
/// # O que não é conferido
///
/// - O que depende de outra nota ou do cadastro da SEFAZ, como o emitente e a situação
///   do documento referenciado, a chave igual à da própria nota e a entrada ou saída
///   exigida pela contranota (C27-10 confere só se há nota referenciada; C27-20, nada).
/// - Se `tpMeioPgto` existe (YC05-10). A tabela do IT 2026.001 não está neste crate.
/// - O dígito da inscrição na Suframa (C22-20), porque a NT não diz como calculá-lo.
/// - As regras com implementação futura, sem data: I11c-10, VC02-20 e VC03-20.
/// - `infPAA`, que só entra depois do XML pronto.
pub fn conferir_campos_nfe(nota: &InvoiceBuildData) -> Result<Vec<Divergencia>> {
    let mut c = Conferencia::nova(nota)?;
    c.conferir_tipo_da_nota();
    c.conferir_local_da_operacao();
    c.conferir_emitente();
    c.conferir_destinatario();
    c.conferir_vinculo_de_pagamento();
    for item in &nota.items {
        c.item = Some(item.item_number);
        c.conferir_grupos_de_imposto(item);
        c.conferir_classe_do_tipo(item);
        c.conferir_produto(item)?;
        c.conferir_identificacao(item);
        c.conferir_referencias(item);
        c.conferir_perda(item);
        c.conferir_pagamento_antecipado(item);
        c.conferir_mei(item);
        c.conferir_simples(item);
    }
    Ok(c.divergencias)
}

impl Conferencia<'_> {
    pub(super) fn debito(&self, tipos: &[&str]) -> bool {
        let tipo = self.nota.tp_nf_debito.as_deref();
        tipo.is_some_and(|t| tipos.contains(&t))
    }

    pub(super) fn credito(&self, tipos: &[&str]) -> bool {
        let tipo = self.nota.tp_nf_credito.as_deref();
        tipo.is_some_and(|t| tipos.contains(&t))
    }

    fn tp_oper_gov(&self, tipo: &str) -> bool {
        let compra = self.nota.compra_gov.as_ref();
        compra.is_some_and(|g| g.tp_oper_gov == tipo)
    }

    fn saida(&self) -> bool {
        self.nota.operation_type.unwrap_or(1) == 1
    }

    fn referencias(&self) -> &[ReferenceDoc] {
        self.nota.references.as_deref().unwrap_or_default()
    }

    /// Chaves de `NFref/refNFe`.
    fn notas_referenciadas(&self) -> impl Iterator<Item = &str> {
        self.referencias().iter().filter_map(|r| match r {
            ReferenceDoc::Nfe { access_key } => Some(access_key.as_str()),
            _ => None,
        })
    }

    fn sem_codigo(&mut self, regra: &'static str, motivo: impl Into<String>) {
        self.divergencias.push(Divergencia {
            item: self.item,
            regra,
            rejeicao: None,
            motivo: motivo.into(),
        });
    }

    /// Regras B25, B25.1 e B25.2, só da NF-e.
    fn conferir_tipo_da_nota(&mut self) {
        if self.nfce() {
            return;
        }
        let (debito, credito) = (self.finalidade == 6, self.finalidade == 5);
        self.apontar_se(
            self.nota.tp_nf_debito.is_some() && !debito,
            ("B25.1-10", 1139),
            "tpNFDebito só é permitido com finNFe 6",
        );
        self.apontar_se(
            self.nota.tp_nf_debito.is_none() && debito,
            ("B25.1-20", 1009),
            "a nota de débito exige tpNFDebito",
        );
        self.apontar_se(
            debito && self.debito(&["03", "08"]),
            ("B25.1-30", 1289),
            "os tipos de nota de débito 03 e 08 estão bloqueados",
        );
        self.apontar_se(
            self.nota.tp_nf_credito.is_some() && !credito,
            ("B25.2-10", 1163),
            "tpNFCredito só é permitido com finNFe 5",
        );
        self.apontar_se(
            self.nota.tp_nf_credito.is_none() && credito,
            ("B25.2-20", 1164),
            "a nota de crédito exige tpNFCredito",
        );
        self.apontar_se(
            self.credito(&["02"]) && self.data.year() < 2029,
            ("B25.2-30", 1145),
            "o tipo de nota de crédito 02 só vale a partir de 2029",
        );
        self.apontar_se(
            credito && self.saida(),
            ("B25-110", 1161),
            "a nota de crédito é de entrada (tpNF 0)",
        );
        self.apontar_se(
            debito && !self.saida(),
            ("B25-120", 1162),
            "a nota de débito é de saída (tpNF 1)",
        );

        let quantas = self.referencias().len();
        let sobre_outra_nota = self.finalidade == 2 || self.credito(&["01", "03", "04"]);
        self.apontar_se(
            sobre_outra_nota && quantas == 0,
            ("B25-30", 254),
            "a finalidade ou o tipo da nota exige NFref",
        );
        self.apontar_se(
            (sobre_outra_nota || self.finalidade == 4) && quantas > 1,
            ("B25-40", 255),
            "a finalidade ou o tipo da nota aceita só uma NFref",
        );
        self.apontar_se(
            self.credito(&["02"]) && quantas > 0,
            ("B25-65", 1027),
            "o tipo de nota de crédito 02 não aceita NFref",
        );
        let retorno = self.credito(&["03"]);
        let outro_modelo = self
            .notas_referenciadas()
            .any(|c| !(modelo(c) == "55" || retorno && modelo(c) == "65"));
        self.apontar_se(
            credito && outro_modelo,
            ("B25-100", 1003),
            "a nota de crédito só pode referenciar NF-e",
        );
        self.apontar_se(
            self.nota.pag_antecipado.is_some(),
            ("BC01-10", 1290),
            "gPagAntecipado do cabeçalho não é mais permitido, use o do item",
        );
    }

    /// Regras B25d-10 a B25d-30.
    fn conferir_local_da_operacao(&mut self) {
        let Some(local) = self.nota.c_ind_op.as_deref() else {
            return;
        };
        if self.nfce() {
            self.apontar(("B25d-10", 1099), "cIndOp não é permitido na NFC-e");
            return;
        }
        let aceito_na_nfe = indicador_operacao(local)
            .is_ok_and(|ind| ind.aceita(Documento::Nfe) && ind.vigente(self.data));
        if !aceito_na_nfe {
            self.apontar(
                ("B25d-20", 1102),
                format!("o cIndOp {local} não vale para a NF-e"),
            );
            return;
        }
        // Os dois códigos da NF-e são de bem retirado onde se encontra.
        self.apontar_se(
            self.nota.withdrawal.is_none(),
            ("B25d-30", 1110),
            "cIndOp 010104 ou 010105 exige o local de retirada",
        );
    }

    /// Regras C22-10 a C27-10 e a orientação sobre `tpRegimeIBSCBS`.
    fn conferir_emitente(&mut self) {
        let emitente = &self.nota.issuer;
        let municipio = emitente.city_code.0.as_str();
        self.apontar_se(
            emitente.isuf_emit.is_some()
                && !AREAS_INCENTIVADAS.iter().any(|a| a.contains(&municipio)),
            ("C22-10", 1185),
            "ISUFEmit só vale para emitente da Zona Franca ou de área de livre comércio",
        );
        self.conferir_adicional(
            &emitente.tax_id,
            emitente.id_adicional.as_deref(),
            [("C24-10", 1291), ("C24-20", 1292)],
            [("C25-10", 1293), ("C25-20", 1294)],
        );
        if let Some(tipo) = emitente.c_ind_op_cn.as_deref() {
            if self.nfce() {
                self.apontar(("C26-10", 1295), "gContranotaPR não é permitido na NFC-e");
            } else {
                self.apontar_se(
                    self.saida() || self.finalidade != 1,
                    ("C26-20", 1296),
                    "gContranotaPR só é permitido em nota normal de entrada",
                );
                self.apontar_se(
                    matches!(tipo, "1" | "2" | "3") && self.notas_referenciadas().next().is_none(),
                    ("C27-10", 1297),
                    "cIndOpCN 1, 2 ou 3 exige a NF-e de saída em NFref",
                );
            }
        }
        let incompativel = match emitente.tp_regime_ibs_cbs.as_deref() {
            Some("1") => !self.simples_sem_mei(),
            Some(_) => emitente.tax_regime != TaxRegime::Normal,
            None => false,
        };
        if incompativel {
            self.sem_codigo(
                REGIME_DO_SIMPLES,
                "tpRegimeIBSCBS 1 é do CRT 1 ou 2, 2, 3 e 4 são do CRT 3, e o MEI não o informa",
            );
        }
    }

    /// Regras E22-10 a E23-20.
    fn conferir_destinatario(&mut self) {
        if let Some(destino) = &self.nota.recipient {
            self.conferir_adicional(
                &destino.tax_id,
                destino.id_adicional.as_deref(),
                [("E22-10", 1299), ("E22-20", 1300)],
                [("E23-10", 1301), ("E23-20", 1302)],
            );
        }
    }

    /// Quem se identifica pelo CNPJ informa o CPF adicional, e vice-versa.
    fn conferir_adicional(
        &mut self,
        principal: &str,
        adicional: Option<&str>,
        [cpf_indevido, cpf_errado]: [Codigo; 2],
        [cnpj_indevido, cnpj_errado]: [Codigo; 2],
    ) {
        let Some(adicional) = adicional else {
            return;
        };
        let mesmo_tipo = principal.len() == adicional.len();
        let (indevido, errado, valido) = if adicional.len() == 11 {
            (cpf_indevido, cpf_errado, cpf_valido(adicional))
        } else {
            (cnpj_indevido, cnpj_errado, cnpj_valido(adicional))
        };
        self.apontar_se(
            mesmo_tipo,
            indevido,
            "o documento adicional não pode ser do mesmo tipo do principal",
        );
        self.apontar_se(!valido, errado, "o documento adicional é inválido");
    }

    /// Regra YC06-10.
    fn conferir_vinculo_de_pagamento(&mut self) {
        for (n_pag, pagamento) in (1..).zip(&self.nota.pgto_vinc) {
            if !cnpj_valido(&pagamento.cnpj_receb) {
                let motivo = format!("CNPJReceb inválido no pagamento {n_pag}");
                self.apontar(("YC06-10", 1274), motivo);
            }
        }
    }

    /// Regras B25-80, B25-90 e NB01.
    fn conferir_grupos_de_imposto(&mut self, item: &InvoiceItemData) {
        let previsto = item.v_icms_previsto.is_some();
        let antecipado = self.debito(&["06"]);
        let antecipado_gov = self.tp_oper_gov("4");
        if self.nfce() {
            self.apontar_se(
                previsto,
                ("NB01-10", 1280),
                "ICMSPrevistoPagtoAntecip não é permitido na NFC-e",
            );
        } else {
            self.apontar_se(
                previsto && !antecipado && !antecipado_gov,
                ("NB01-20", 1280),
                "ICMSPrevistoPagtoAntecip só é permitido em pagamento antecipado",
            );
            // A regra começa um mês antes na homologação.
            let mes = match self.nota.environment {
                SefazEnvironment::Homologation => 2,
                _ => 3,
            };
            self.apontar_se(
                !previsto
                    && (antecipado || antecipado_gov)
                    && (self.data.year(), self.data.month()) >= (2027, mes),
                ("NB01-30", 1281),
                "o pagamento antecipado exige ICMSPrevistoPagtoAntecip",
            );
        }

        let so_ibs_cbs = matches!(self.finalidade, 5 | 6) || self.tp_oper_gov("2");
        if !so_ibs_cbs {
            self.apontar_se(
                !tem_icms(item) && item.issqn.is_none(),
                ("B25-90", 1002),
                "o item não tem ICMS nem ISSQN",
            );
            return;
        }
        if self.nfce() || self.credito(&["03", "04", "06"]) || self.debito(&["07", "09"]) {
            return;
        }
        let pis_cofins_aceitos = antecipado && (self.data.year(), self.data.month()) <= (2027, 2);
        let grupos = [
            ("ICMS", tem_icms(item) && !(antecipado && previsto)),
            ("ISSQN", item.issqn.is_some()),
            ("IPI", item.ipi_cst.is_some() && !antecipado),
            ("II", item.ii_v_bc.is_some()),
            ("PIS e COFINS", !item.so_ibs_cbs && !pis_cofins_aceitos),
            ("impostoDevol", item.imposto_devol.is_some()),
        ];
        let vedados: Vec<_> = grupos.iter().filter(|g| g.1).map(|g| g.0).collect();
        if !vedados.is_empty() {
            let motivo = format!("a nota só de IBS e CBS não aceita {}", vedados.join(", "));
            self.apontar(("B25-80", 1001), motivo);
        }
    }

    /// Regras UB14-60 a UB14-80, só da NF-e.
    fn conferir_classe_do_tipo(&mut self, item: &InvoiceItemData) {
        let Some(classe) = item.ibs_cbs.as_ref().map(|d| d.c_class_trib.as_str()) else {
            return;
        };
        if self.nfce() {
            return;
        }
        let debito = self.nota.tp_nf_debito.as_deref().unwrap_or_default();
        let credito = self.nota.tp_nf_credito.as_deref().unwrap_or_default();
        let exclusiva = TIPO_DA_CLASSE.iter().find(|t| t.0 == classe);
        let fora = exclusiva.is_some_and(|(_, do_debito, do_credito)| {
            let aceita = |tipo: &str, aceito: &str| !tipo.is_empty() && tipo == aceito;
            !aceita(debito, do_debito) && !aceita(credito, do_credito)
        });
        self.apontar_se(
            fora,
            ("UB14-60", 1202),
            "o cClassTrib é exclusivo de outro tipo de nota de crédito ou de débito",
        );
        let recusada = |tabela: &[Compativeis], tipo: &str| {
            let linha = tabela.iter().find(|t| t.0 == tipo);
            linha.is_some_and(|(_, classes)| !classes.contains(&classe))
        };
        self.apontar_se(
            recusada(&CLASSES_DE_DEBITO, debito),
            ("UB14-70", 1200),
            "o tipo de nota de débito não aceita o cClassTrib",
        );
        self.apontar_se(
            recusada(&CLASSES_DE_CREDITO, credito),
            ("UB14-80", 1201),
            "o tipo de nota de crédito não aceita o cClassTrib",
        );
    }

    /// Regras I07 (`nDPI`) e I11c-20 (valor líquido).
    fn conferir_produto(&mut self, item: &InvoiceItemData) -> Result<()> {
        if let Some(numero) = item.n_dpi.as_deref() {
            if self.nfce() {
                self.apontar(("I07-10", 1303), "nDPI não é permitido na NFC-e");
            } else {
                self.apontar_se(
                    !(numero.len() == 15 && digito_confere(numero)),
                    ("I07-20", 1304),
                    "o dígito verificador do nDPI não confere",
                );
                self.apontar_se(
                    item.ii_v_bc.is_none(),
                    ("I07-30", 1305),
                    "nDPI exige o grupo do Imposto de Importação",
                );
            }
        }
        if let Some(liquido) = item.valor_liquido.as_ref().filter(|_| self.finalidade == 1) {
            let unitario = unitario(&liquido.v_un_com_liq)?;
            // Quatro casas, como a quantidade sai no XML.
            let quantidade = (item.quantity * 10_000.0).round() as i128;
            let bruto = unitario
                .checked_mul(quantidade)
                .ok_or(Erro::ValorExcedido("vProdLiq"))?;
            let esperado = i64::try_from(dividir(bruto, 1_000_000_000_000))
                .map_err(|_| Erro::ValorExcedido("vProdLiq"))?;
            let informado = liquido.v_prod_liq.0;
            self.comparar(
                ("I11c-20", 1279),
                "vProdLiq",
                informado,
                esperado,
                TOLERANCIA,
            );
        }
        Ok(())
    }

    /// Campos de `identProd` que a NT manda preencher.
    fn conferir_identificacao(&mut self, item: &InvoiceItemData) {
        let ident = item.ident_prod.as_ref();
        let tipo = ident.and_then(|i| i.tp_ident_prod.as_deref());
        let credito = item
            .ibs_cbs
            .as_ref()
            .and_then(|d| d.g_cred_pres_oper.as_ref());
        if item.ncm == NCM_COM_IMEI && tipo != Some("04") {
            self.sem_codigo(
                IDENTIFICACAO_DO_PRODUTO,
                "o NCM 85171300 exige tpIdentProd 04 (IMEI)",
            );
        } else if tipo.is_none() && credito.is_some_and(|g| g.c_cred_pres == "04") {
            self.sem_codigo(IDENTIFICACAO_DO_PRODUTO, "cCredPres 04 exige tpIdentProd");
        }
        let dispensa_codigo = matches!(tipo, None | Some("91" | "99"));
        if !dispensa_codigo && ident.is_some_and(|i| i.c_ident_prod.is_empty()) {
            self.sem_codigo(
                IDENTIFICACAO_DO_PRODUTO,
                "tpIdentProd diferente de 91 e 99 exige cIdentProd",
            );
        }
        let automotor = ident.and_then(|i| i.ind_automotor);
        if NCM_COM_INDICADOR_AUTOMOTOR.contains(&item.ncm.as_str())
            && automotor.is_none()
            && item.veic_prod.is_none()
        {
            self.sem_codigo(IDENTIFICACAO_DO_PRODUTO, "o NCM exige indAutomotor");
        }
    }

    /// Regras VC01 a VC03 que dá para conferir sem consultar a outra nota.
    fn conferir_referencias(&mut self, item: &InvoiceItemData) {
        let docs: Vec<_> = documentos(item).collect();
        let sem_referencia = self.nfce() || self.nota.print_format.as_deref() == Some("6");
        if sem_referencia {
            self.apontar_se(
                !docs.is_empty(),
                ("VC01-10", 708),
                "a NFC-e e o DANFE simplificado tipo 2 não aceitam DFeReferenciado",
            );
            return;
        }
        self.apontar_se(
            !docs.is_empty() && !self.referencias().is_empty(),
            ("VC01-20", 1010),
            "use NFref ou DFeReferenciado, não os dois",
        );
        let usado = item.ind_bem_movel_usado == Some(true) || item.bem_capital_usado.is_some();
        let estorno = item
            .ibs_cbs
            .as_ref()
            .is_some_and(|d| d.g_estorno_cred.is_some());
        let exigido = self.debito(&["03", "04", "09"])
            || self.credito(&["06"])
            || (usado && self.saida())
            || estorno;
        self.apontar_se(
            exigido && docs.is_empty(),
            ("VC01-30", 1038),
            "o item exige DFeReferenciado",
        );
        self.apontar_se(
            self.finalidade == 5 && !docs.is_empty() && !self.credito(&["06"]),
            ("VC01-40", 1042),
            "a nota de crédito só aceita DFeReferenciado no tipo 06",
        );
        self.apontar_se(
            self.finalidade == 4
                && docs.is_empty()
                && self.notas_referenciadas().next().is_none()
                && !matches!(item.cfop.as_str(), "5921" | "6921"),
            ("VC01-50", 321),
            "a devolução exige o documento de origem, na nota ou no item",
        );
        let perda = self.debito(&["07"]);
        self.apontar_se(
            docs.len() > 1 && !perda,
            ("VC01-60", 1326),
            "só a nota de perda em estoque aceita mais de um DFeReferenciado",
        );
        // O código numérico zerado, aceito em bem usado, não fecha o dígito.
        let sigilosa = |chave: &str| usado && chave.get(35..43) == Some("00000000");
        self.apontar_se(
            docs.iter().any(|d| {
                let chave = d.chave_acesso.as_str();
                !(sigilosa(chave) && chave.len() == 44 || chave_valida(chave))
            }),
            ("VC02-03", 1329),
            "a chave de acesso do DFeReferenciado é inválida",
        );
        let chaves_diferentes = docs
            .windows(2)
            .any(|d| d[0].chave_acesso != d[1].chave_acesso);
        self.apontar_se(
            chaves_diferentes && !(self.debito(&["03", "07"]) || self.finalidade == 4),
            ("VC02-30", 1130),
            "o item referencia documentos diferentes",
        );
        self.apontar_se(
            self.saida()
                && !matches!(self.finalidade, 2 | 4)
                && !self.debito(&["03", "04"])
                && docs
                    .iter()
                    .any(|d| matches!(modelo(&d.chave_acesso), "65" | "59")),
            ("VC02-40", 679),
            "a nota de saída não pode referenciar NFC-e nem CF-e",
        );
        self.apontar_se(
            self.debito(&["03"]) && docs.iter().any(|d| d.n_item.is_some()),
            ("VC03-10", 1039),
            "o tipo de nota de débito 03 não aceita nItem em DFeReferenciado",
        );
    }

    /// Regras de `indRefPerda` (VC01-70 e VC04), só da NF-e.
    fn conferir_perda(&mut self, item: &InvoiceItemData) {
        if self.nfce() {
            return;
        }
        if !self.debito(&["07"]) {
            self.apontar_se(
                documentos(item).any(|d| d.ind_ref_perda.is_some()),
                ("VC04-10", 1331),
                "indRefPerda só é permitido na nota de perda em estoque",
            );
            return;
        }
        let classe = item.ibs_cbs.as_ref().map(|d| d.c_class_trib.as_str());
        let so_icms = classe == Some("410029");
        let estorna = |tributo: &str| {
            documentos(item)
                .any(|d| matches!(d.ind_ref_perda.as_deref(), Some(i) if i == tributo || i == "3"))
        };
        let (ibs_cbs, icms) = (estorna("1"), estorna("2"));
        let estorno = item
            .ibs_cbs
            .as_ref()
            .is_some_and(|d| d.g_estorno_cred.is_some());
        self.apontar_se(
            estorno && !ibs_cbs,
            ("VC01-70", 1327),
            "gEstornoCred exige um DFeReferenciado com indRefPerda 1 ou 3",
        );
        self.apontar_se(
            documentos(item).any(|d| d.ind_ref_perda.is_none()),
            ("VC04-20", 1332),
            "a nota de perda em estoque exige indRefPerda",
        );
        self.apontar_se(
            ibs_cbs && classe.is_none(),
            ("VC04-30", 1333),
            "indRefPerda 1 ou 3 exige o grupo IBSCBS",
        );
        self.apontar_se(
            ibs_cbs && so_icms,
            ("VC04-32", 1334),
            "indRefPerda 1 ou 3 não combina com o cClassTrib 410029",
        );
        self.apontar_se(
            icms && !tem_icms(item),
            ("VC04-40", 1335),
            "indRefPerda 2 ou 3 exige o grupo ICMS",
        );
        self.apontar_se(
            classe.is_some() && !so_icms && !ibs_cbs,
            ("VC04-50", 1336),
            "o grupo IBSCBS exige um indRefPerda 1 ou 3",
        );
        self.apontar_se(
            tem_icms(item) && !icms,
            ("VC04-60", 1337),
            "o grupo ICMS exige um indRefPerda 2 ou 3",
        );
    }

    /// Regras VD01 e VD03.
    fn conferir_pagamento_antecipado(&mut self, item: &InvoiceItemData) {
        let Some(chaves) = item.pag_antecipado.as_ref().map(|p| &p.ref_nfe) else {
            return;
        };
        if self.nfce() {
            self.apontar(("VD01-10", 1146), "gPagAntecipado não é permitido na NFC-e");
            return;
        }
        self.apontar_se(
            self.nota.pag_antecipado.is_some(),
            ("VD01-20", 1338),
            "gPagAntecipado está no item e no cabeçalho",
        );
        let repetida = (1..chaves.len()).any(|i| chaves[..i].contains(&chaves[i]));
        self.apontar_se(
            repetida,
            ("VD03-05", 1339),
            "gPagAntecipado repete uma chave de acesso",
        );
        self.apontar_se(
            chaves.iter().any(|c| !chave_valida(c)),
            ("VD03-10", 1340),
            "gPagAntecipado tem uma chave de acesso inválida",
        );
        self.apontar_se(
            chaves.iter().any(|c| modelo(c) != "55"),
            ("VD03-20", 1341),
            "gPagAntecipado só pode referenciar NF-e",
        );
    }

    /// CRT 1 ou 2, os do Simples Nacional que têm campos próprios na reforma.
    fn simples_sem_mei(&self) -> bool {
        matches!(
            self.nota.issuer.tax_regime,
            TaxRegime::SimplesNacional | TaxRegime::SimplesExcess
        )
    }

    /// Devolução e retorno por recusa, em que os grupos vêm da nota de origem.
    fn espelha_outra_nota(&self) -> bool {
        self.finalidade == 4 || self.credito(&["03", "06"]) || self.debito(&["09"])
    }

    /// CSOSN, CFOP e grupo `IBSCBS` do MEI. As regras de CSOSN e CFOP não valem para o
    /// exterior (`idDest` 3).
    fn conferir_mei(&mut self, item: &InvoiceItemData) {
        if self.nota.issuer.tax_regime != TaxRegime::Mei {
            return;
        }
        if item.ibs_cbs.is_some() && !self.espelha_outra_nota() {
            self.sem_codigo(GRUPOS_DO_SIMPLES, "o MEI não informa o grupo IBSCBS");
        }
        if self.nota.destination_indicator.as_deref() == Some("3") {
            return;
        }
        let nfce = self.nfce();
        let cfop = item.cfop.as_str();
        self.apontar_se(
            !nfce && self.espelha_outra_nota() && !DEVOLUCAO_DO_MEI.contains(&cfop),
            ("I08-141", 1179),
            "o CFOP não vale para devolução ou retorno emitido por MEI",
        );
        if tem_icms(item) && item.v_icms_previsto.is_none() {
            // Sem CSOSN informado, o XML sai com o 102.
            let csosn = match item.icms_cst.as_str() {
                "" => "102",
                informado => informado,
            };
            let (aceitos, regra): (&[&str], _) = if nfce {
                (&CSOSN_DO_MEI_NA_NFCE, "N12a-81")
            } else {
                (&CSOSN_DO_MEI, "N12a-80")
            };
            if !aceitos.contains(&csosn) {
                let motivo = format!("o MEI só pode usar CSOSN {}", aceitos.join(", "));
                self.apontar((regra, 782), motivo);
            }
            let fora = match csosn {
                "102" => !CFOP_DO_MEI_COM_102.contains(&cfop),
                "900" => !CFOP_DO_MEI_COM_900.contains(&cfop),
                _ => false,
            };
            if fora && !nfce {
                let motivo = format!("o MEI não pode usar o CFOP {cfop} com o CSOSN {csosn}");
                self.apontar(("N12a-90", 337), motivo);
            }
        }
        self.apontar_se(
            nfce && cfop != "5102",
            ("N12a-91", 337),
            "na NFC-e, o MEI só pode usar o CFOP 5102",
        );
    }

    /// Tabela de preenchimento do Simples Nacional (NT 2026.005, 2.2 e 2.3), a partir de
    /// 2027. Nas notas que espelham outra, o grupo vem da nota de origem.
    fn conferir_simples(&mut self, item: &InvoiceItemData) {
        if self.data.year() < 2027 {
            return;
        }
        let emitente = &self.nota.issuer;
        let regime = emitente.tp_regime_ibs_cbs.as_deref();
        let pendente =
            emitente.tax_regime == TaxRegime::Normal && matches!(regime, Some("2" | "3" | "4"));
        let pede_atividade = pendente || self.simples_sem_mei();
        if pede_atividade != item.c_ativ_sn.is_some() {
            let motivo = if pede_atividade {
                "o Simples Nacional exige cAtivSN no item"
            } else {
                "cAtivSN só é do CRT 1 ou 2 ou de quem tem a opção pendente"
            };
            self.sem_codigo(ATIVIDADE_DO_SIMPLES, motivo);
        }

        // O grupo do MEI já foi conferido em `conferir_mei`.
        let mei = emitente.tax_regime == TaxRegime::Mei;
        let dispensado = mei || self.espelha_outra_nota();
        let Some(d) = item.ibs_cbs.as_ref().filter(|_| !dispensado) else {
            return;
        };
        // (gTribSN, gIBSSN)
        let (grupo, com_ibs) = match (emitente.tax_regime, regime) {
            _ if d.cst == "620" => (false, false),
            (TaxRegime::SimplesNacional, None) | (TaxRegime::Normal, Some("2")) => (true, true),
            (TaxRegime::SimplesExcess, None) | (TaxRegime::Normal, Some("3")) => (true, false),
            _ => (false, false),
        };
        let informado = d.g_trib_sn.as_ref();
        let ibs_informado = informado.is_some_and(|g| g.g_ibs_sn.is_some());
        let tributado = classificar(&d.cst, &d.c_class_trib, self.data)
            .is_ok_and(|c| c.regra(Grupo::IbsCbs) == Regra::Exige);
        if informado.is_some() && !grupo {
            self.sem_codigo(GRUPOS_DO_SIMPLES, "o regime ou o CST não permite gTribSN");
        } else if informado.is_none() && grupo && tributado {
            self.sem_codigo(GRUPOS_DO_SIMPLES, "o regime do emitente exige gTribSN");
        } else if informado.is_some() && ibs_informado != com_ibs {
            let motivo = if com_ibs {
                "o regime do emitente exige gIBSSN"
            } else {
                "com excesso de sublimite, gTribSN leva só gCBSSN"
            };
            self.sem_codigo(GRUPOS_DO_SIMPLES, motivo);
        }
        if emitente.tax_regime == TaxRegime::SimplesNacional
            && regime.is_none()
            && d.g_ibs_cbs.is_some()
        {
            self.sem_codigo(
                GRUPOS_DO_SIMPLES,
                "o optante do Simples sem regime regular não informa gIBSCBS",
            );
        }
    }
}

/// Todos os `DFeReferenciado` do item, na ordem do XML.
fn documentos(item: &InvoiceItemData) -> impl Iterator<Item = &DFeReferenciadoData> {
    item.dfe_referenciado.iter().chain(&item.dfe_referenciados)
}

/// Se o grupo ICMS sai no XML do item.
fn tem_icms(item: &InvoiceItemData) -> bool {
    item.v_icms_previsto.is_some() || (item.issqn.is_none() && !item.so_ibs_cbs)
}

/// Modelo do documento na chave de acesso.
fn modelo(chave: &str) -> &str {
    chave.get(20..22).unwrap_or_default()
}

/// Confere o último dígito pelo módulo 11 da chave de acesso.
fn digito_confere(codigo: &str) -> bool {
    let alfanumerico = |b: u8| b.is_ascii_digit() || b.is_ascii_uppercase();
    codigo.len() > 1
        && codigo.bytes().all(alfanumerico)
        && codigo.split_at(codigo.len() - 1).1
            == calculate_mod11(&codigo[..codigo.len() - 1]).to_string()
}

/// Tamanho, UF, mês e dígito verificador.
fn chave_valida(chave: &str) -> bool {
    let uf = |uf: &str| {
        fiscal_core::state_codes::STATE_IBGE_CODES
            .values()
            .any(|c| *c == uf)
    };
    let mes = |mes: &str| mes.parse().is_ok_and(|m: u8| (1..=12).contains(&m));
    chave.len() == 44
        && digito_confere(chave)
        && chave.get(..2).is_some_and(uf)
        && chave.get(4..6).is_some_and(mes)
}

/// CNPJ numérico ou alfanumérico, com os dois dígitos verificadores.
fn cnpj_valido(cnpj: &str) -> bool {
    cnpj.len() == 14
        && cnpj.bytes().any(|b| b != b'0')
        && digito_confere(cnpj)
        && digito_confere(&cnpj[..13])
}

fn cpf_valido(cpf: &str) -> bool {
    let digitos: Vec<u32> = cpf.chars().filter_map(|c| c.to_digit(10)).collect();
    let digito = |ate: usize| {
        let soma: u32 = digitos[..ate]
            .iter()
            .rev()
            .zip(2..)
            .map(|(d, p)| d * p)
            .sum();
        soma * 10 % 11 % 10
    };
    cpf.len() == 11
        && digitos.len() == 11
        && digitos.iter().any(|d| *d != digitos[0])
        && digito(9) == digitos[9]
        && digito(10) == digitos[10]
}

/// `vUnComLiq` com 10 casas.
fn unitario(texto: &str) -> Result<i128> {
    let (inteiro, casas) = texto.split_once('.').unwrap_or((texto, ""));
    let digitos = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let valido = (1..=11).contains(&inteiro.len())
        && casas.len() <= 10
        && !texto.ends_with('.')
        && digitos(inteiro)
        && digitos(casas);
    valido
        .then(|| format!("{inteiro}{casas:0<10}").parse().ok())
        .flatten()
        .ok_or_else(|| Erro::NumeroInvalido {
            campo: "vUnComLiq",
            valor: texto.into(),
        })
}
