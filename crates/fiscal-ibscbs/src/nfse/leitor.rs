//! Leitor do XML da NFS-e nacional 1.02.

use std::collections::HashMap;

use fiscal_core::newtypes::{Cents, Rate4};
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::ResolveResult;
use quick_xml::reader::NsReader;

use super::{
    Aliquota, ClassificacaoRegular, EnteGov, GrupoDps, IbsCbs, Operacao, Parcela, PorTributo,
    Total, TotalIbs, Valores,
};
use crate::conferencia::numero;
use crate::erro::{Erro, Result};

const NAMESPACE: &[u8] = b"http://www.sped.fazenda.gov.br/nfse";

/// O leiaute não passa de 12 níveis. O limite evita gastar memória com um XML malicioso.
const PROFUNDIDADE_MAXIMA: usize = 32;

/// Dados do IBS e da CBS lidos de uma NFS-e, prontos para [`conferir_nfse`].
///
/// [`conferir_nfse`]: super::conferir_nfse
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct NfseLida {
    /// O que a DPS dentro da nota declara, com o `vISSQN` e o `vLiq` da NFS-e.
    pub operacao: Operacao,
    /// Grupo `IBSCBS` calculado pelo Sistema Nacional.
    pub ibs_cbs: Option<IbsCbs>,
}

/// Lê os campos do IBS e da CBS do XML de uma NFS-e nacional 1.02, em texto ou bytes.
/// Devolve `None` quando nem a DPS nem a NFS-e têm o grupo `IBSCBS`.
///
/// **Ler não é validar.** A função não verifica a assinatura, não confere o XML no
/// esquema oficial, não consulta o Sistema Nacional e ignora os campos que não entram na
/// conta do IBS e da CBS. Um XML lido sem erro pode ser falso ou ter sido cancelado. Nem
/// o resultado de [`conferir_nfse`](super::conferir_nfse) é uma conferência fiscal
/// completa: veja [o que não é conferido](super#o-que-não-é-conferido).
///
/// Devolve erro se a raiz não for a `NFSe` 1.02, se faltar um campo obrigatório ou se um
/// campo usado estiver repetido ou fora do formato.
///
/// ```no_run
/// use fiscal_ibscbs::nfse::{conferir_dps, conferir_nfse, ler_nfse};
///
/// let xml = std::fs::read("nfse.xml").unwrap();
/// if let Some(nota) = ler_nfse(&xml)? {
///     let mut divergencias = conferir_dps(&nota.operacao);
///     divergencias.extend(conferir_nfse(&nota.operacao, nota.ibs_cbs.as_ref())?);
///     for d in &divergencias {
///         println!("{d}");
///     }
/// }
/// # Ok::<(), fiscal_ibscbs::Erro>(())
/// ```
pub fn ler_nfse(xml: impl AsRef<[u8]>) -> Result<Option<NfseLida>> {
    let campos = Campos::ler(xml.as_ref())?;
    let (da_dps, da_nota) = ("DPS/infDPS/IBSCBS", "IBSCBS");
    if !campos.existe(da_dps) {
        return if campos.existe(da_nota) {
            Err(Erro::CampoAusente(da_dps))
        } else {
            Ok(None)
        };
    }
    let ibs_cbs = if campos.existe(da_nota) {
        Some(campos.ibs_cbs()?)
    } else {
        None
    };
    Ok(Some(NfseLida {
        operacao: campos.operacao()?,
        ibs_cbs,
    }))
}

/// Elementos dentro de `infNFSe`, pelo caminho a partir dele.
#[derive(Default)]
struct Campos(HashMap<String, Elemento>);

#[derive(Default)]
struct Elemento {
    texto: String,
    vezes: usize,
}

impl Campos {
    fn ler(xml: &[u8]) -> Result<Self> {
        let invalido = |motivo: &str| Erro::XmlInvalido(motivo.into());
        let mut leitor = NsReader::from_reader(xml);
        leitor.config_mut().expand_empty_elements = true;
        let mut campos = Self::default();
        // Nomes abertos, da raiz até o elemento atual.
        let mut abertos: Vec<String> = Vec::new();
        let mut raiz_lida = false;
        loop {
            let (namespace, evento) = leitor
                .read_resolved_event()
                .map_err(|e| invalido(&e.to_string()))?;
            let da_nfse = matches!(namespace, ResolveResult::Bound(n) if n.as_ref() == NAMESPACE);
            match evento {
                Event::Start(e) => {
                    let mut nome = String::from_utf8_lossy(e.local_name().as_ref()).into_owned();
                    if abertos.is_empty() {
                        if raiz_lida || !da_nfse || nome != "NFSe" {
                            return Err(invalido("a raiz não é a NFSe nacional"));
                        }
                        conferir_versao(&e)?;
                        raiz_lida = true;
                    } else if !da_nfse {
                        // A assinatura e o que mais vier de fora não se confunde com a nota.
                        nome.insert(0, '?');
                    }
                    if abertos.len() >= PROFUNDIDADE_MAXIMA {
                        return Err(invalido("elementos demais, um dentro do outro"));
                    }
                    abertos.push(nome);
                    if let Some(caminho) = caminho(&abertos) {
                        campos.0.entry(caminho).or_default().vezes += 1;
                    }
                }
                Event::End(_) => {
                    abertos.pop();
                }
                Event::Text(t) => campos.escrever(&abertos, &t),
                Event::CData(t) => campos.escrever(&abertos, &t),
                // Nenhum campo lido tem entidade: o valor fica inválido.
                Event::GeneralRef(_) => campos.escrever(&abertos, b"&"),
                Event::DocType(_) => return Err(invalido("DTD não é permitido")),
                Event::Eof => break,
                _ => {}
            }
        }
        if !abertos.is_empty() || !campos.existe("") {
            return Err(invalido("o XML está incompleto"));
        }
        campos.unico("")?;
        Ok(campos)
    }

    fn escrever(&mut self, abertos: &[String], texto: &[u8]) {
        let elemento = caminho(abertos).and_then(|c| self.0.get_mut(&c));
        if let Some(elemento) = elemento {
            elemento.texto.push_str(&String::from_utf8_lossy(texto));
        }
    }

    fn existe(&self, caminho: &str) -> bool {
        self.0.contains_key(caminho)
    }

    fn unico(&self, caminho: &'static str) -> Result<Option<&str>> {
        match self.0.get(caminho) {
            Some(e) if e.vezes > 1 => {
                let nome = if caminho.is_empty() {
                    "infNFSe"
                } else {
                    caminho
                };
                Err(Erro::XmlInvalido(format!("{nome} está repetido")))
            }
            Some(e) => Ok(Some(e.texto.as_str())),
            None => Ok(None),
        }
    }

    fn texto(&self, caminho: &'static str) -> Result<&str> {
        self.unico(caminho)?.ok_or(Erro::CampoAusente(caminho))
    }

    /// `TSDec15V2`.
    fn valor(&self, caminho: &'static str) -> Result<Option<Cents>> {
        let texto = self.unico(caminho)?;
        texto
            .map(|t| numero(caminho, t, 15, 2).map(Cents))
            .transpose()
    }

    fn valor_ou_zero(&self, caminho: &'static str) -> Result<Cents> {
        Ok(self.valor(caminho)?.unwrap_or_default())
    }

    fn valor_obrigatorio(&self, caminho: &'static str) -> Result<Cents> {
        self.valor(caminho)?.ok_or(Erro::CampoAusente(caminho))
    }

    /// Percentual com duas casas.
    fn percentual(&self, caminho: &'static str) -> Result<Option<Rate4>> {
        let texto = self.unico(caminho)?;
        texto
            .map(|t| numero(caminho, t, 3, 2).map(|v| Rate4(v * 100)))
            .transpose()
    }

    fn percentual_obrigatorio(&self, caminho: &'static str) -> Result<Rate4> {
        self.percentual(caminho)?.ok_or(Erro::CampoAusente(caminho))
    }

    fn operacao(&self) -> Result<Operacao> {
        let data = "DPS/infDPS/dCompet";
        let texto = self.texto(data)?;
        let competencia = texto.parse().map_err(|_| fora_do_formato(data, texto))?;
        let mut op = Operacao::new(
            competencia,
            self.valor_obrigatorio("DPS/infDPS/valores/vServPrest/vServ")?,
            self.texto("DPS/infDPS/IBSCBS/valores/trib/CST")?,
            self.texto("DPS/infDPS/IBSCBS/valores/trib/cClassTrib")?,
        );
        let simples = "DPS/infDPS/prest/regTrib/opSimpNac";
        op.simples_nacional = match self.texto(simples)? {
            "1" => false,
            "2" | "3" => true,
            outro => return Err(fora_do_formato(simples, outro)),
        };
        op.c_trib_nac = self.texto("DPS/infDPS/serv/cServ/cTribNac")?.into();
        op.v_desc_incond = self.valor_ou_zero("DPS/infDPS/valores/vDescCondIncond/vDescIncond")?;
        op.v_calc_ajuste = self.valor_ou_zero(if op.locacao_de_imoveis() {
            "IBSCBS/valores/vCalcAjusteBCLocImoveis"
        } else {
            "IBSCBS/valores/vCalcAjusteBCIBSCBS"
        })?;
        // O único valor que pode ser negativo.
        let ajuste = "DPS/infDPS/valores/vAjusteBC/vAjusteBCIBSCBSComExt";
        if let Some(texto) = self.unico(ajuste)? {
            op.v_ajuste_com_ext = match texto.strip_prefix('-') {
                Some(positivo) => Cents(-numero(ajuste, positivo, 15, 2)?),
                None => Cents(numero(ajuste, texto, 15, 2)?),
            };
        }
        op.v_issqn = self.valor_ou_zero("valores/vISSQN")?;
        op.v_pis = self.valor_ou_zero("DPS/infDPS/valores/trib/tribFed/piscofins/vPis")?;
        op.v_cofins = self.valor_ou_zero("DPS/infDPS/valores/trib/tribFed/piscofins/vCofins")?;
        op.v_liq = self.valor_obrigatorio("valores/vLiq")?;
        let ente = "DPS/infDPS/IBSCBS/tpEnteGov";
        op.ente_gov = match self.unico(ente)? {
            None => None,
            Some("1") => Some(EnteGov::Uniao),
            Some("2") => Some(EnteGov::Estado),
            Some("3") => Some(EnteGov::DistritoFederal),
            Some("4") => Some(EnteGov::Municipio),
            Some(outro) => return Err(fora_do_formato(ente, outro)),
        };
        if self.existe("DPS/infDPS/IBSCBS/valores/trib/gIBSCBS") {
            op.g_ibs_cbs = Some(self.grupo_da_dps()?);
        }
        Ok(op)
    }

    fn grupo_da_dps(&self) -> Result<GrupoDps> {
        let regular = if self.existe("DPS/infDPS/IBSCBS/valores/trib/gIBSCBS/gTribRegular") {
            Some(ClassificacaoRegular {
                cst: self
                    .texto("DPS/infDPS/IBSCBS/valores/trib/gIBSCBS/gTribRegular/CSTReg")?
                    .into(),
                c_class_trib: self
                    .texto("DPS/infDPS/IBSCBS/valores/trib/gIBSCBS/gTribRegular/cClassTribReg")?
                    .into(),
            })
        } else {
            None
        };
        let diferimento = if self.existe("DPS/infDPS/IBSCBS/valores/trib/gIBSCBS/gDif") {
            let campos = PorTributo {
                ibs_uf: "DPS/infDPS/IBSCBS/valores/trib/gIBSCBS/gDif/pDifUF",
                ibs_mun: "DPS/infDPS/IBSCBS/valores/trib/gIBSCBS/gDif/pDifMun",
                cbs: "DPS/infDPS/IBSCBS/valores/trib/gIBSCBS/gDif/pDifCBS",
            };
            Some(campos.converter(|c| self.percentual_obrigatorio(c))?)
        } else {
            None
        };
        let c_cred_pres = self.unico("DPS/infDPS/IBSCBS/valores/trib/gIBSCBS/cCredPres")?;
        Ok(GrupoDps {
            c_cred_pres: c_cred_pres.map(Into::into),
            regular,
            diferimento,
        })
    }

    fn ibs_cbs(&self) -> Result<IbsCbs> {
        let valores = if self.existe("IBSCBS/valores") {
            let campos = PorTributo {
                ibs_uf: [
                    "IBSCBS/valores/uf/pIBSUF",
                    "IBSCBS/valores/uf/pRedAliqUF",
                    "IBSCBS/valores/uf/pAliqEfetUF",
                ],
                ibs_mun: [
                    "IBSCBS/valores/mun/pIBSMun",
                    "IBSCBS/valores/mun/pRedAliqMun",
                    "IBSCBS/valores/mun/pAliqEfetMun",
                ],
                cbs: [
                    "IBSCBS/valores/fed/pCBS",
                    "IBSCBS/valores/fed/pRedAliqCBS",
                    "IBSCBS/valores/fed/pAliqEfetCBS",
                ],
            };
            Some(Valores {
                v_bc: self.valor("IBSCBS/valores/vBC")?,
                aliquotas: campos.converter(|[nominal, reducao, efetiva]| {
                    Ok(Aliquota {
                        nominal: self.percentual_obrigatorio(nominal)?,
                        reducao: self.percentual(reducao)?,
                        efetiva: self.percentual_obrigatorio(efetiva)?,
                    })
                })?,
            })
        } else {
            None
        };
        let g_ibs = if self.existe("IBSCBS/totCIBS/gIBS") {
            Some(TotalIbs {
                v_ibs_tot: self.valor_obrigatorio("IBSCBS/totCIBS/gIBS/vIBSTot")?,
                uf: self.total([
                    "IBSCBS/totCIBS/gIBS/gIBSUFTot/vDifUF",
                    "IBSCBS/totCIBS/gIBS/gIBSUFTot/vIBSUF",
                ])?,
                mun: self.total([
                    "IBSCBS/totCIBS/gIBS/gIBSMunTot/vDifMun",
                    "IBSCBS/totCIBS/gIBS/gIBSMunTot/vIBSMun",
                ])?,
            })
        } else {
            None
        };
        let g_cbs = if self.existe("IBSCBS/totCIBS/gCBS") {
            Some(self.total(["IBSCBS/totCIBS/gCBS/vDifCBS", "IBSCBS/totCIBS/gCBS/vCBS"])?)
        } else {
            None
        };
        Ok(IbsCbs {
            p_redutor: self.percentual("IBSCBS/pRedutor")?,
            valores,
            v_tot_nf: self.valor_obrigatorio("IBSCBS/totCIBS/vTotNF")?,
            g_ibs,
            g_cbs,
            cred_pres_ibs: self.parcela(
                "IBSCBS/totCIBS/gIBS/gIBSCredPres",
                [
                    "IBSCBS/totCIBS/gIBS/gIBSCredPres/pCredPresIBS",
                    "IBSCBS/totCIBS/gIBS/gIBSCredPres/vCredPresIBS",
                ],
            )?,
            cred_pres_cbs: self.parcela(
                "IBSCBS/totCIBS/gCBS/gCBSCredPres",
                [
                    "IBSCBS/totCIBS/gCBS/gCBSCredPres/pCredPresCBS",
                    "IBSCBS/totCIBS/gCBS/gCBSCredPres/vCredPresCBS",
                ],
            )?,
            g_trib_regular: self.parcelas(
                "IBSCBS/totCIBS/gTribRegular",
                PorTributo {
                    ibs_uf: [
                        "IBSCBS/totCIBS/gTribRegular/pAliqEfeRegIBSUF",
                        "IBSCBS/totCIBS/gTribRegular/vTribRegIBSUF",
                    ],
                    ibs_mun: [
                        "IBSCBS/totCIBS/gTribRegular/pAliqEfeRegIBSMun",
                        "IBSCBS/totCIBS/gTribRegular/vTribRegIBSMun",
                    ],
                    cbs: [
                        "IBSCBS/totCIBS/gTribRegular/pAliqEfeRegCBS",
                        "IBSCBS/totCIBS/gTribRegular/vTribRegCBS",
                    ],
                },
            )?,
            g_trib_compra_gov: self.parcelas(
                "IBSCBS/totCIBS/gTribCompraGov",
                PorTributo {
                    ibs_uf: [
                        "IBSCBS/totCIBS/gTribCompraGov/pIBSUF",
                        "IBSCBS/totCIBS/gTribCompraGov/vIBSUF",
                    ],
                    ibs_mun: [
                        "IBSCBS/totCIBS/gTribCompraGov/pIBSMun",
                        "IBSCBS/totCIBS/gTribCompraGov/vIBSMun",
                    ],
                    cbs: [
                        "IBSCBS/totCIBS/gTribCompraGov/pCBS",
                        "IBSCBS/totCIBS/gTribCompraGov/vCBS",
                    ],
                },
            )?,
        })
    }

    fn total(&self, [v_dif, valor]: [&'static str; 2]) -> Result<Total> {
        Ok(Total {
            v_dif: self.valor(v_dif)?,
            valor: self.valor_obrigatorio(valor)?,
        })
    }

    fn parcela(&self, grupo: &str, [p, v]: [&'static str; 2]) -> Result<Option<Parcela>> {
        if !self.existe(grupo) {
            return Ok(None);
        }
        Ok(Some(Parcela {
            aliquota: self.percentual_obrigatorio(p)?,
            valor: self.valor_obrigatorio(v)?,
        }))
    }

    fn parcelas(
        &self,
        grupo: &'static str,
        campos: PorTributo<[&'static str; 2]>,
    ) -> Result<Option<PorTributo<Parcela>>> {
        if !self.existe(grupo) {
            return Ok(None);
        }
        let ler = |[p, v]: [&'static str; 2]| {
            Ok(Parcela {
                aliquota: self.percentual_obrigatorio(p)?,
                valor: self.valor_obrigatorio(v)?,
            })
        };
        campos.converter(ler).map(Some)
    }
}

/// Caminho a partir de `infNFSe`, que é o vazio. O que está fora dele não tem caminho.
fn caminho(abertos: &[String]) -> Option<String> {
    match abertos {
        [_, inf, resto @ ..] if inf == "infNFSe" => Some(resto.join("/")),
        _ => None,
    }
}

fn conferir_versao(raiz: &BytesStart<'_>) -> Result<()> {
    let versao = raiz
        .try_get_attribute("versao")
        .map_err(|e| Erro::XmlInvalido(e.to_string()))?;
    match versao {
        Some(v) if v.value.as_ref() == b"1.02" => Ok(()),
        Some(v) => Err(Erro::XmlInvalido(format!(
            "a versão é {:?}",
            String::from_utf8_lossy(&v.value)
        ))),
        None => Err(Erro::XmlInvalido("falta a versão".into())),
    }
}

fn fora_do_formato(campo: &'static str, valor: &str) -> Erro {
    Erro::XmlInvalido(format!("{campo} não segue o leiaute: {valor:?}"))
}
