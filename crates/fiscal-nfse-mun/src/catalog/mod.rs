//! Catálogo declarativo de roteamento IBGE → destino NFS-e.
//!
//! Separa explicitamente os três modelos operacionais existentes no Brasil:
//! 1. [`DestinoNfse::PadraoNacional`] — municípios aderentes ao Ambiente Nacional (Sefin/ADN via `fiscal-nfse`).
//! 2. [`DestinoNfse::NacionalMunicipal`] — municípios que adotam o leiaute DPS Nacional em endpoint municipal próprio.
//! 3. [`DestinoNfse::Municipal`] — municípios com provedor ABRASF ou sistema próprio (via `fiscal-nfse-mun`).

use serde::{Deserialize, Serialize};

/// Ligação de município que opera o leiaute DPS Nacional em endpoint municipal próprio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NacionalMunicipalBinding {
    /// Nome do provedor da plataforma municipal (ex.: `"Simpliss"`).
    pub provedor: String,
    /// Versão do leiaute DPS aceito (ex.: `"1.01"` ou `"1.02"`).
    pub versao_dps: String,
    /// URL base de produção.
    pub endpoint_producao: String,
    /// URL base de homologação.
    pub endpoint_homologacao: String,
}

/// Ligação de município que opera em webservice municipal ABRASF ou próprio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MunicipalBinding {
    /// Identificador canônico do provedor (ex.: `"SAOPAULO"`, `"ISSNet"`, `"Giss"`, `"DSF"`, `"WebISS"`, `"Simpliss"`).
    pub provedor: String,
    /// Versão do padrão/protocolo (ex.: `"2.04"`, `"2.03"`, `"2.02"`, `"v1/v2"`).
    pub versao: String,
    /// URL de produção do webservice.
    pub endpoint_producao: String,
    /// URL de homologação do webservice.
    pub endpoint_homologacao: String,
    /// Quando `true`, o provedor exige alíquota em fração decimal (`0.0200` em vez de `2.00`).
    pub aliquota_dividir_100: bool,
    /// Observação operacional opcional sobre o município/provedor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observacao: Option<String>,
}

/// Destino operacional de emissão de NFS-e para um código IBGE.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum DestinoNfse {
    /// Emissão direta pelo Sistema Nacional (Sefin/ADN — `fiscal-nfse`).
    PadraoNacional,
    /// Leiaute DPS Nacional transmitido para endpoint municipal próprio.
    NacionalMunicipal(NacionalMunicipalBinding),
    /// Provedor municipal ABRASF ou sistema próprio (`fiscal-nfse-mun`).
    Municipal(MunicipalBinding),
}

/// Registro completo de um município mapeado no catálogo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfoMunicipio {
    /// Código IBGE de 7 dígitos.
    pub ibge: String,
    /// Nome oficial do município.
    pub nome: String,
    /// Sigla da UF.
    pub uf: String,
    /// Destino operacional de emissão.
    pub destino: DestinoNfse,
}

struct RegistroStatic {
    ibge: &'static str,
    nome: &'static str,
    uf: &'static str,
    destino: DestinoStatic,
}

enum DestinoStatic {
    PadraoNacional,
    NacionalMunicipal {
        provedor: &'static str,
        versao_dps: &'static str,
        producao: &'static str,
        homologacao: &'static str,
    },
    Municipal {
        provedor: &'static str,
        versao: &'static str,
        producao: &'static str,
        homologacao: &'static str,
        aliquota_dividir_100: bool,
        observacao: Option<&'static str>,
    },
}

impl RegistroStatic {
    fn to_info(&self) -> InfoMunicipio {
        InfoMunicipio {
            ibge: self.ibge.to_owned(),
            nome: self.nome.to_owned(),
            uf: self.uf.to_owned(),
            destino: self.destino.to_destino(),
        }
    }
}

impl DestinoStatic {
    fn to_destino(&self) -> DestinoNfse {
        match *self {
            Self::PadraoNacional => DestinoNfse::PadraoNacional,
            Self::NacionalMunicipal {
                provedor,
                versao_dps,
                producao,
                homologacao,
            } => DestinoNfse::NacionalMunicipal(NacionalMunicipalBinding {
                provedor: provedor.to_owned(),
                versao_dps: versao_dps.to_owned(),
                endpoint_producao: producao.to_owned(),
                endpoint_homologacao: homologacao.to_owned(),
            }),
            Self::Municipal {
                provedor,
                versao,
                producao,
                homologacao,
                aliquota_dividir_100,
                observacao,
            } => DestinoNfse::Municipal(MunicipalBinding {
                provedor: provedor.to_owned(),
                versao: versao.to_owned(),
                endpoint_producao: producao.to_owned(),
                endpoint_homologacao: homologacao.to_owned(),
                aliquota_dividir_100,
                observacao: observacao.map(str::to_owned),
            }),
        }
    }
}

/// Catálogo declarativo de municípios brasileiros mapeados (todas as 27 capitais
/// e principais polos de serviços cobertos pelos provedores Tier 1, Tier 2, Tier 3 e Padrão Nacional).
static CATALOGO: &[RegistroStatic] = &[
    // ── Padrão Nacional (14 capitais aderentes + grandes polos) ─────────────
    RegistroStatic {
        ibge: "3304557",
        nome: "Rio de Janeiro",
        uf: "RJ",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "3106200",
        nome: "Belo Horizonte",
        uf: "MG",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "4106902",
        nome: "Curitiba",
        uf: "PR",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "2304400",
        nome: "Fortaleza",
        uf: "CE",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "1302603",
        nome: "Manaus",
        uf: "AM",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "2611606",
        nome: "Recife",
        uf: "PE",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "4314902",
        nome: "Porto Alegre",
        uf: "RS",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "2111300",
        nome: "São Luís",
        uf: "MA",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "2408102",
        nome: "Natal",
        uf: "RN",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "4205407",
        nome: "Florianópolis",
        uf: "SC",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "3205300",
        nome: "Vitória",
        uf: "ES",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "5103403",
        nome: "Cuiabá",
        uf: "MT",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "1200401",
        nome: "Rio Branco",
        uf: "AC",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "1400100",
        nome: "Boa Vista",
        uf: "RR",
        destino: DestinoStatic::PadraoNacional,
    },
    // Grandes polos no Padrão Nacional
    RegistroStatic {
        ibge: "3549904",
        nome: "São José dos Campos",
        uf: "SP",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "4113700",
        nome: "Londrina",
        uf: "PR",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "4209102",
        nome: "Joinville",
        uf: "SC",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "3170206",
        nome: "Uberlândia",
        uf: "MG",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "3303302",
        nome: "Niterói",
        uf: "RJ",
        destino: DestinoStatic::PadraoNacional,
    },
    RegistroStatic {
        ibge: "3548500",
        nome: "Santos",
        uf: "SP",
        destino: DestinoStatic::PadraoNacional,
    },
    // ── São Paulo (PMSP próprio v1/v2) ──────────────────────────────────────
    RegistroStatic {
        ibge: "3550308",
        nome: "São Paulo",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "SAOPAULO",
            versao: "v1/v2",
            producao: "https://nfews.prefeitura.sp.gov.br/lotenfe.asmx",
            homologacao: "https://nfews.prefeitura.sp.gov.br/lotenfe.asmx",
            aliquota_dividir_100: true,
            observacao: Some(
                "PMSP próprio: TesteEnvioLoteRPS em homologação, EnvioLoteRPS em produção.",
            ),
        },
    },
    // ── Simpliss — Leiaute DPS Nacional em endpoint municipal próprio ───────
    RegistroStatic {
        ibge: "3547304",
        nome: "Santana de Parnaíba",
        uf: "SP",
        destino: DestinoStatic::NacionalMunicipal {
            provedor: "Simpliss",
            versao_dps: "1.02",
            producao: "https://santanadeparnaiba.simplissweb.com.br/v2/nfsen",
            homologacao: "https://homologacaoabrasf.simplissweb.com.br/v2/nfsen",
        },
    },
    // ── Simpliss — ABRASF 2.03 ──────────────────────────────────────────────
    RegistroStatic {
        ibge: "3541406",
        nome: "Presidente Prudente",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "Simpliss",
            versao: "2.03",
            producao: "https://ws-presidenteprudente.simplissweb.com.br/nfseservice.svc",
            homologacao: "https://wshomologacao.simplissweb.com.br/nfseservice.svc",
            aliquota_dividir_100: false,
            observacao: Some("SimplISS ABRASF 2.03."),
        },
    },
    // ── ISSNet — ABRASF 2.04 ────────────────────────────────────────────────
    RegistroStatic {
        ibge: "5300108",
        nome: "Brasília",
        uf: "DF",
        destino: DestinoStatic::Municipal {
            provedor: "ISSNet",
            versao: "2.04",
            producao: "https://nfse.issnetonline.com.br/abrasf204/df/nfse.asmx",
            homologacao: "https://www.issnetonline.com.br/homologaabrasf/webservicenfse204/nfse.asmx",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    RegistroStatic {
        ibge: "5208707",
        nome: "Goiânia",
        uf: "GO",
        destino: DestinoStatic::Municipal {
            provedor: "ISSNet",
            versao: "2.04",
            producao: "https://nfse.issnetonline.com.br/abrasf204/goiania/nfse.asmx",
            homologacao: "https://www.issnetonline.com.br/homologaabrasf/webservicenfse204/nfse.asmx",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    RegistroStatic {
        ibge: "1600303",
        nome: "Macapá",
        uf: "AP",
        destino: DestinoStatic::Municipal {
            provedor: "ISSNet",
            versao: "2.04",
            producao: "https://nfse.issnetonline.com.br/abrasf204/macapa/nfse.asmx",
            homologacao: "https://www.issnetonline.com.br/homologaabrasf/webservicenfse204/nfse.asmx",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    RegistroStatic {
        ibge: "3543402",
        nome: "Ribeirão Preto",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "ISSNet",
            versao: "2.04",
            producao: "https://nfse.issnetonline.com.br/abrasf204/ribeiraopreto/nfse.asmx",
            homologacao: "https://www.issnetonline.com.br/homologaabrasf/webservicenfse204/nfse.asmx",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    // ── Giss — ABRASF 2.04 (quirk aliquota_dividir_100 = true) ──────────────
    RegistroStatic {
        ibge: "2704302",
        nome: "Maceió",
        uf: "AL",
        destino: DestinoStatic::Municipal {
            provedor: "Giss",
            versao: "2.04",
            producao: "https://ws-maceio.giss.com.br/service-ws/nf/nfse-ws",
            homologacao: "https://v2-ws-homologacao.giss.com.br/service-ws/nf/nfse-ws",
            aliquota_dividir_100: true,
            observacao: Some("Giss ABRASF 2.04: alíquota em fração decimal (Dividir100)."),
        },
    },
    RegistroStatic {
        ibge: "3518800",
        nome: "Guarulhos",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "Giss",
            versao: "2.04",
            producao: "https://ws-guarulhos.giss.com.br/service-ws/nf/nfse-ws",
            homologacao: "https://v2-ws-homologacao.giss.com.br/service-ws/nf/nfse-ws",
            aliquota_dividir_100: true,
            observacao: Some("Giss ABRASF 2.04: alíquota em fração decimal (Dividir100)."),
        },
    },
    RegistroStatic {
        ibge: "3547809",
        nome: "Santo André",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "Giss",
            versao: "2.04",
            producao: "https://ws-santoandre.giss.com.br/service-ws/nf/nfse-ws",
            homologacao: "https://v2-ws-homologacao.giss.com.br/service-ws/nf/nfse-ws",
            aliquota_dividir_100: true,
            observacao: Some("Giss ABRASF 2.04: alíquota em fração decimal (Dividir100)."),
        },
    },
    RegistroStatic {
        ibge: "3513801",
        nome: "Caraguatatuba",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "Giss",
            versao: "2.04",
            producao: "https://ws-caraguatatuba.giss.com.br/service-ws/nf/nfse-ws",
            homologacao: "https://v2-ws-homologacao.giss.com.br/service-ws/nf/nfse-ws",
            aliquota_dividir_100: true,
            observacao: Some("Migrado para Giss ABRASF 2.04 (alíquota Dividir100)."),
        },
    },
    // ── DSF — ABRASF 2.03 ───────────────────────────────────────────────────
    RegistroStatic {
        ibge: "3552205",
        nome: "Sorocaba",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "DSF",
            versao: "2.03",
            producao: "https://notafiscal.sorocaba.sp.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            homologacao: "https://homolsod.dsfweb.com.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    RegistroStatic {
        ibge: "1501402",
        nome: "Belém",
        uf: "PA",
        destino: DestinoStatic::Municipal {
            provedor: "DSF",
            versao: "2.03",
            producao: "https://notafiscal.belem.pa.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            homologacao: "https://homolbel.dsfweb.com.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    RegistroStatic {
        ibge: "3509502",
        nome: "Campinas",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "DSF",
            versao: "2.03",
            producao: "https://novanfse.campinas.sp.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            homologacao: "https://homol-rps.ima.sp.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    RegistroStatic {
        ibge: "5002704",
        nome: "Campo Grande",
        uf: "MS",
        destino: DestinoStatic::Municipal {
            provedor: "DSF",
            versao: "2.03",
            producao: "https://nfse.pmcg.ms.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            homologacao: "https://homol-nfse.pmcg.ms.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    RegistroStatic {
        ibge: "2211001",
        nome: "Teresina",
        uf: "PI",
        destino: DestinoStatic::Municipal {
            provedor: "DSF",
            versao: "2.03",
            producao: "https://nfse.pmt.pi.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            homologacao: "https://homolthe.dsfweb.com.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    RegistroStatic {
        ibge: "2507507",
        nome: "João Pessoa",
        uf: "PB",
        destino: DestinoStatic::Municipal {
            provedor: "DSF",
            versao: "2.03",
            producao: "https://nfse.joaopessoa.pb.gov.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            homologacao: "https://homoljpa.dsfweb.com.br/notafiscal-abrasfv203-ws/NotaFiscalSoap",
            aliquota_dividir_100: false,
            observacao: None,
        },
    },
    // ── WebISS — ABRASF 2.02 ────────────────────────────────────────────────
    RegistroStatic {
        ibge: "2800308",
        nome: "Aracaju",
        uf: "SE",
        destino: DestinoStatic::Municipal {
            provedor: "WebISS",
            versao: "2.02",
            producao: "https://aracajuse.webiss.com.br/ws/nfse.asmx",
            homologacao: "https://homologacao.webiss.com.br/ws/nfse.asmx",
            aliquota_dividir_100: false,
            observacao: Some("WebISS ABRASF 2.02."),
        },
    },
    RegistroStatic {
        ibge: "1721000",
        nome: "Palmas",
        uf: "TO",
        destino: DestinoStatic::Municipal {
            provedor: "WebISS",
            versao: "2.02",
            producao: "https://palmasto.webiss.com.br/ws/nfse.asmx",
            homologacao: "https://homologacao.webiss.com.br/ws/nfse.asmx",
            aliquota_dividir_100: false,
            observacao: Some("WebISS ABRASF 2.02."),
        },
    },
    // ── Betha — ABRASF 2.02 ─────────────────────────────────────────────────
    // Provedor e endpoint publicados pela Diretoria de Fiscalização Tributária de Lages.
    // Um município pode migrar para o Padrão Nacional depois de entrar aqui. Se o endereço mudar,
    // `ProviderCtx::endpoint_override` sempre é aceito e vale mais que o do catálogo.
    RegistroStatic {
        ibge: "4209300",
        nome: "Lages",
        uf: "SC",
        destino: DestinoStatic::Municipal {
            provedor: "Betha",
            versao: "2.02",
            producao: "https://nota-eletronica.betha.cloud/rps/ws",
            homologacao: "https://nota-eletronica.betha.cloud/rps/ws",
            aliquota_dividir_100: false,
            observacao: Some(
                "Endereço único da Betha: o contribuinte ativa a homologação no portal dela.",
            ),
        },
    },
    // ── IPM — Atende.Net XML próprio (NTE 35/2021 v2.9 / NTE 122/2025 v1.7) ─
    RegistroStatic {
        ibge: "4104808",
        nome: "Cascavel",
        uf: "PR",
        destino: DestinoStatic::Municipal {
            provedor: "IPM",
            versao: "2.9",
            producao: "https://cascavel.atende.net/?pg=rest&service=WNERestServiceNFSe",
            homologacao: "https://cascavel.atende.net/?pg=rest&service=WNERestServiceNFSe",
            aliquota_dividir_100: false,
            observacao: Some(
                "IPM Atende.Net (TOM 7493): homologação via tag <nfse_teste>1</nfse_teste>.",
            ),
        },
    },
    RegistroStatic {
        ibge: "4214805",
        nome: "Rio do Sul",
        uf: "SC",
        destino: DestinoStatic::Municipal {
            provedor: "IPM",
            versao: "2.9",
            producao: "https://riodosul.atende.net/?pg=rest&service=WNERestServiceNFSe",
            homologacao: "https://riodosul.atende.net/?pg=rest&service=WNERestServiceNFSe",
            aliquota_dividir_100: false,
            observacao: Some(
                "IPM Atende.Net (TOM 8291): homologação via tag <nfse_teste>1</nfse_teste>.",
            ),
        },
    },
    RegistroStatic {
        ibge: "4218202",
        nome: "Timbó",
        uf: "SC",
        destino: DestinoStatic::Municipal {
            provedor: "IPM",
            versao: "2.9",
            producao: "https://timbo.atende.net/?pg=rest&service=WNERestServiceNFSe",
            homologacao: "https://timbo.atende.net/?pg=rest&service=WNERestServiceNFSe",
            aliquota_dividir_100: false,
            observacao: Some(
                "IPM Atende.Net (TOM 8357): homologação via tag <nfse_teste>1</nfse_teste>.",
            ),
        },
    },
    // ── EL (E&L Produções de Software) — ABRASF 2.04 JAX-WS ─────────────────
    RegistroStatic {
        ibge: "1100205",
        nome: "Porto Velho",
        uf: "RO",
        destino: DestinoStatic::Municipal {
            provedor: "EL",
            versao: "2.04",
            producao: "https://nfse-backend.portovelho.ro.gov.br/producao/NfseWSService",
            homologacao: "",
            aliquota_dividir_100: false,
            observacao: Some(
                "EL ABRASF 2.04 (WSDL oficial em produção); sem URL pública de homologação — informe endpoint_override em homologação.",
            ),
        },
    },
    // ── ISSSalvador — ABRASF 1.00 customizado SEFAZ Salvador ────────────────
    RegistroStatic {
        ibge: "2927408",
        nome: "Salvador",
        uf: "BA",
        destino: DestinoStatic::Municipal {
            provedor: "ISSSalvador",
            versao: "1.00",
            producao: "https://nfse.salvador.ba.gov.br/rps",
            homologacao: "https://notahml.salvador.ba.gov.br/rps",
            aliquota_dividir_100: true,
            observacao: Some(
                "Nota Salvador ABRASF 1.00 (WCF por serviço); cancelamento somente por processo administrativo.",
            ),
        },
    },
    // ── GINFES — ABRASF 1.00 / V3 (ServiceGinfesImpl) ───────────────────────
    RegistroStatic {
        ibge: "3548708",
        nome: "São Bernardo do Campo",
        uf: "SP",
        destino: DestinoStatic::Municipal {
            provedor: "GINFES",
            versao: "1.00",
            producao: "https://producao.ginfes.com.br/ServiceGinfesImpl",
            homologacao: "https://homologacao.ginfes.com.br/ServiceGinfesImpl",
            aliquota_dividir_100: true,
            observacao: Some("Ginfes ABRASF 1.00 / V3 (ServiceGinfesImpl)."),
        },
    },
];

/// Resolve o destino de emissão de NFS-e para um código IBGE de 7 dígitos.
pub fn resolve_municipio(ibge: &str) -> Option<DestinoNfse> {
    CATALOGO
        .iter()
        .find(|r| r.ibge == ibge)
        .map(|r| r.destino.to_destino())
}

/// Retorna as informações completas do município mapeado no catálogo.
pub fn obter_info_municipio(ibge: &str) -> Option<InfoMunicipio> {
    CATALOGO
        .iter()
        .find(|r| r.ibge == ibge)
        .map(RegistroStatic::to_info)
}

/// Lista todos os municípios presentes no catálogo declarativo.
pub fn listar_municipios_mapeados() -> Vec<InfoMunicipio> {
    CATALOGO.iter().map(RegistroStatic::to_info).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_capitais_padrao_nacional() {
        for ibge in [
            "3304557", "3106200", "4106902", "2304400", "1302603", "2611606", "4314902", "2111300",
            "2408102", "4205407", "3205300", "5103403", "1200401", "1400100",
        ] {
            assert_eq!(
                resolve_municipio(ibge),
                Some(DestinoNfse::PadraoNacional),
                "capital {ibge} deve resolver para PadraoNacional"
            );
        }
    }

    #[test]
    fn resolve_municipais_tier1_e_nacional_municipal() {
        assert!(matches!(
            resolve_municipio("3547304"),
            Some(DestinoNfse::NacionalMunicipal(b)) if b.provedor == "Simpliss"
        ));
        assert!(matches!(
            resolve_municipio("5300108"),
            Some(DestinoNfse::Municipal(b)) if b.provedor == "ISSNet" && b.versao == "2.04"
        ));
        assert!(matches!(
            resolve_municipio("3513801"),
            Some(DestinoNfse::Municipal(b)) if b.provedor == "Giss" && b.aliquota_dividir_100
        ));
        assert!(matches!(
            resolve_municipio("3518800"),
            Some(DestinoNfse::Municipal(b)) if b.provedor == "Giss" && b.aliquota_dividir_100
        ));
        assert!(matches!(
            resolve_municipio("2800308"),
            Some(DestinoNfse::Municipal(b)) if b.provedor == "WebISS" && b.versao == "2.02"
        ));
        assert!(matches!(
            resolve_municipio("3552205"),
            Some(DestinoNfse::Municipal(b)) if b.provedor == "DSF" && b.versao == "2.03"
        ));
    }

    #[test]
    fn resolve_municipais_tier3() {
        for ibge in ["4104808", "4214805", "4218202"] {
            assert!(
                matches!(
                    resolve_municipio(ibge),
                    Some(DestinoNfse::Municipal(b)) if b.provedor == "IPM"
                ),
                "IBGE {ibge} deve resolver para IPM"
            );
        }
        assert!(matches!(
            resolve_municipio("1100205"),
            Some(DestinoNfse::Municipal(b)) if b.provedor == "EL" && b.versao == "2.04"
        ));
        assert!(matches!(
            resolve_municipio("2927408"),
            Some(DestinoNfse::Municipal(b))
                if b.provedor == "ISSSalvador" && b.versao == "1.00" && b.aliquota_dividir_100
        ));
        assert!(matches!(
            resolve_municipio("3548708"),
            Some(DestinoNfse::Municipal(b))
                if b.provedor == "GINFES" && b.versao == "1.00" && b.aliquota_dividir_100
        ));
    }

    #[test]
    fn catalogo_nao_tem_ibges_duplicados() {
        let lista = listar_municipios_mapeados();
        let mut vistos = std::collections::HashSet::new();
        for item in &lista {
            assert_eq!(item.ibge.len(), 7, "IBGE inválido: {}", item.ibge);
            assert!(
                vistos.insert(item.ibge.as_str()),
                "IBGE duplicado no catálogo: {}",
                item.ibge
            );
        }
    }
}
