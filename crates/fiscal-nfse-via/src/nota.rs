use fiscal_core::FiscalDateTime;
use fiscal_core::newtypes::{Cents, Rate};
use serde::{Deserialize, Serialize};

use crate::chave::{AnoMes, ChaveAcesso, ComponentesChave};
use crate::documento::Cnpj;
use crate::error::{Result, ViaError};

/// Declara um campo de valores fixos: cada opção tem o código do leiaute, usado
/// no XML e na serialização.
macro_rules! codigos {
    ($(#[$doc:meta])* $nome:ident { $($(#[$item:meta])* $opcao:ident = $codigo:literal,)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $nome {
            $($(#[$item])* #[serde(rename = $codigo)] $opcao,)+
        }

        impl $nome {
            /// Código do leiaute.
            pub fn codigo(self) -> &'static str {
                match self {
                    $(Self::$opcao => $codigo,)+
                }
            }
        }
    };
}
pub(crate) use codigos;

codigos! {
    /// Ambiente (`tpAmb`).
    Ambiente {
        /// Produção.
        Producao = "1",
        /// Homologação.
        Homologacao = "2",
    }
}

codigos! {
    /// Situação da nota (`cStat`).
    Situacao {
        /// NFS-e Via gerada.
        Gerada = "100",
        /// NFS-e Via de substituição gerada.
        Substituicao = "101",
        /// NFS-e Via de decisão judicial.
        DecisaoJudicial = "102",
    }
}

codigos! {
    /// Motivo da substituição (`cMotivo`). O leiaute também cita o motivo 05,
    /// que o XSD 1.01 não aceita.
    MotivoSubstituicao {
        /// Inclusão retroativa de imunidade ou isenção.
        InclusaoImunidadeIsencao = "03",
        /// Exclusão retroativa de imunidade ou isenção.
        ExclusaoImunidadeIsencao = "04",
        /// Alteração de parâmetros do cadastro do trecho.
        CadastroTrecho = "06",
        /// Erro na identificação do veículo.
        ErroVeiculo = "07",
        /// Outros. Exige a descrição do motivo.
        Outros = "99",
    }
}

codigos! {
    /// Categoria do veículo (`categVeic`).
    CategoriaVeiculo {
        /// Tipo não informado na nota de origem.
        NaoInformada = "00",
        /// Automóvel, caminhonete e furgão, 2 eixos.
        Categoria01 = "01",
        /// Caminhão leve, ônibus, caminhão-trator e furgão, 2 eixos.
        Categoria02 = "02",
        /// Automóvel e caminhonete com semirreboque, 3 eixos.
        Categoria03 = "03",
        /// Caminhão, caminhão-trator (com ou sem semirreboque) e ônibus, 3 eixos.
        Categoria04 = "04",
        /// Automóvel e caminhonete com reboque, 4 eixos.
        Categoria05 = "05",
        /// Caminhão com reboque ou semirreboque, 4 eixos.
        Categoria06 = "06",
        /// Caminhão com reboque ou semirreboque, 5 eixos.
        Categoria07 = "07",
        /// Caminhão com reboque ou semirreboque, 6 eixos.
        Categoria08 = "08",
        /// Caminhão com reboque ou semirreboque, 7 eixos.
        Categoria09 = "09",
        /// Caminhão com reboque ou semirreboque, 8 eixos.
        Categoria10 = "10",
        /// Motocicletas, motonetas e bicicletas motorizadas.
        Motocicleta = "11",
        /// Veículo com gratuidade.
        Gratuidade = "12",
        /// Cobrança especial.
        CobrancaEspecial = "99",
    }
}

codigos! {
    /// Modalidade da passagem (`modPassagem`).
    ModalidadePassagem {
        /// Fluxo livre.
        FluxoLivre = "1",
        /// Manual.
        Manual = "2",
        /// Automático.
        Automatico = "3",
        /// Semiautomático.
        SemiAutomatico = "4",
        /// Outros.
        Outros = "5",
    }
}

codigos! {
    /// Modalidade de pagamento (`modPagamento`).
    ModalidadePagamento {
        /// Débito.
        Debito = "1",
        /// Crédito.
        Credito = "2",
        /// Dinheiro.
        Dinheiro = "3",
        /// Eletrônico.
        Eletronico = "4",
        /// Pagamento posterior.
        Posterior = "5",
        /// Sem cobrança.
        SemCobranca = "6",
    }
}

codigos! {
    /// Situação tributária do PIS/COFINS (`CST`). O leiaute também cita os
    /// códigos 03, 04 e 05, que o XSD 1.01 não aceita.
    CstPisCofins {
        /// Nenhum.
        Nenhum = "00",
        /// Tributável com alíquota básica.
        AliquotaBasica = "01",
        /// Tributável com alíquota diferenciada.
        AliquotaDiferenciada = "02",
        /// Tributável a alíquota zero.
        AliquotaZero = "06",
        /// Descrito no leiaute como "Operação Tributável da Contribuição".
        TributavelDaContribuicao = "07",
        /// Sem incidência da contribuição.
        SemIncidencia = "08",
        /// Com suspensão da contribuição.
        Suspensao = "09",
        /// Operação sem cobrança.
        SemCobranca = "49",
        /// Anulação.
        Anulacao = "98",
    }
}

/// Quilômetro da via, em milionésimos: `Quilometro(10_500_000)` é o km 10,5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Quilometro(pub u64);

/// NFS-e Via, leiaute 1.01. Os campos seguem os nomes e a ordem do leiaute.
///
/// Valores em dinheiro são centavos ([`Cents`]) e alíquotas são centésimos de
/// ponto percentual ([`Rate`]): `Rate(175)` é 1,75%.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NfseVia {
    /// Ambiente.
    pub tp_amb: Ambiente,
    /// Versão do aplicativo emissor, com até 20 caracteres.
    pub ver_aplic: String,
    /// Situação da nota.
    pub c_stat: Situacao,
    /// Data e hora de emissão.
    pub dh_emi: FiscalDateTime,
    /// Data e hora da passagem do veículo.
    pub dh_compet: FiscalDateTime,
    /// Nota substituída, quando houver.
    pub subst: Option<Substituicao>,
    /// Concessionária.
    pub fornec: Fornecedor,
    /// Serviço prestado.
    pub serv: Servico,
    /// Valores e tributos.
    pub valores: Valores,
}

/// Dados da nota substituída (`subst`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Substituicao {
    /// Chave da nota substituída.
    pub ch_substda: ChaveAcesso,
    /// Motivo.
    pub c_motivo: MotivoSubstituicao,
    /// Descrição do motivo, de 15 a 255 caracteres.
    pub x_motivo: Option<String>,
}

/// Concessionária que presta o serviço (`fornec`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fornecedor {
    /// CNPJ.
    pub cnpj: Cnpj,
    /// Nome empresarial, com até 150 caracteres.
    pub x_nome: Option<String>,
    /// Código IBGE do município do endereço.
    pub c_mun: String,
}

/// Serviço de exploração de via (`serv`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Servico {
    /// Código do trecho de concessão, com 7 dígitos.
    pub c_loc_oper: String,
    /// Nome do trecho no cadastro.
    pub x_loc_oper: String,
    /// Código da praça de pedágio, com 7 dígitos.
    pub c_praca_emi: String,
    /// Nome da praça.
    pub x_praca_emi: String,
    /// Quilômetro da praça.
    pub km_praca_emi: Quilometro,
    /// Código IBGE do município da praça.
    pub c_loc_emi: String,
    /// Nome do município da praça.
    pub x_loc_emi: String,
    /// Número sequencial da nota, com até 13 dígitos.
    pub n_nfse_via: u64,
    /// Série da praça, equipamento ou pista, com 3 caracteres.
    pub serie: String,
    /// Passagem do veículo.
    pub expl_via: ExploracaoVia,
}

/// Passagem do veículo (`explVia`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExploracaoVia {
    /// Categoria do veículo.
    pub categ_veic: CategoriaVeiculo,
    /// Sentido da passagem: ângulo de 0 a 359 a partir do norte.
    pub sentido: u16,
    /// Placa, com até 10 caracteres.
    pub placa: String,
    /// Código de acesso gerado pela concessionária, com 17 caracteres.
    pub cod_acesso_ped: String,
    /// Modalidade da passagem.
    pub mod_passagem: ModalidadePassagem,
    /// Código do contrato, com 4 caracteres.
    pub cod_contrato: String,
    /// Texto livre, com até 2000 caracteres.
    pub x_inf_comp: Option<String>,
}

/// Valores do serviço e tributos (`valores`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Valores {
    /// Valor do serviço.
    pub v_serv: Cents,
    /// Modalidade de pagamento.
    pub mod_pagamento: ModalidadePagamento,
    /// Desconto incondicionado.
    pub v_desc_incond: Option<Cents>,
    /// Desconto condicionado.
    pub v_desc_cond: Option<Cents>,
    /// ISSQN.
    pub issqn: Issqn,
    /// PIS e COFINS.
    pub piscofins: Option<PisCofins>,
    /// IBS e CBS.
    pub ibscbs: Option<IbsCbs>,
}

/// ISSQN (`issqn`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issqn {
    /// Base de cálculo.
    pub v_bc: Cents,
    /// Alíquota efetiva.
    pub p_aliq: Rate,
    /// Valor do ISSQN.
    pub v_issqn: Cents,
}

/// PIS e COFINS (`piscofins`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PisCofins {
    /// Situação tributária.
    pub cst: CstPisCofins,
    /// Base de cálculo.
    pub v_bc_pis_cofins: Option<Cents>,
    /// Alíquota do PIS.
    pub p_aliq_pis: Option<Rate>,
    /// Alíquota da COFINS.
    pub p_aliq_cofins: Option<Rate>,
    /// Valor do PIS.
    pub v_pis: Option<Cents>,
    /// Valor da COFINS.
    pub v_cofins: Option<Cents>,
}

/// IBS e CBS (`ibscbs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IbsCbs {
    /// Base de cálculo.
    pub v_bc: Cents,
    /// Valor líquido.
    pub v_liq: Cents,
    /// Valor total da nota, com IBS e CBS.
    pub v_tot_nf: Cents,
    /// Valor total do IBS.
    pub v_ibs_tot: Cents,
    /// Alíquota efetiva do IBS estadual.
    pub p_aliq_efet_uf: Rate,
    /// Valor do IBS estadual.
    pub v_ibs_uf: Cents,
    /// Alíquota efetiva do IBS municipal.
    pub p_aliq_efet_mun: Rate,
    /// Valor do IBS municipal.
    pub v_ibs_mun: Cents,
    /// Alíquota da CBS (`gCBS/pAliq`).
    pub p_aliq_cbs: Rate,
    /// Valor da CBS.
    pub v_cbs: Cents,
}

impl NfseVia {
    /// Partes da chave de acesso desta nota. Faltam na nota, e por isso são
    /// pedidos aqui, o ambiente gerador e o código numérico.
    pub fn componentes_chave(&self, amb_ger: u8, codigo_numerico: u32) -> Result<ComponentesChave> {
        let fora = |_| ViaError::entrada("dhEmi", "esperado ano de 2000 a 2099");
        Ok(ComponentesChave {
            trecho: self.serv.c_loc_oper.clone(),
            amb_ger,
            cnpj: self.fornec.cnpj.clone(),
            numero: self.serv.n_nfse_via,
            serie: self.serv.serie.clone(),
            ano_mes: AnoMes::new(
                u16::try_from(self.dh_emi.year()).map_err(fora)?,
                self.dh_emi.month().unsigned_abs(),
            )?,
            codigo_numerico,
        })
    }
}
