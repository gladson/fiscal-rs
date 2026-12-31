//! NFS-e Municipal (ABRASF 1.00..2.04, EloTech, São Paulo PMSP e Simpliss) para o Node.js.
//!
//! Segue o padrão tipado do pacote: `#[napi(object)]` + `deny_unknown_fields` +
//! `Retorno<T>` / `Falha` com erro estruturado. Valores monetários são sempre
//! inteiros em centavos (`i64`), sem ponto flutuante.

use fiscal_nfse_mun::capabilities::{AutenticacaoSuportada, ProviderCapabilities};
use fiscal_nfse_mun::catalog::{
    DestinoNfse, InfoMunicipio, listar_municipios_mapeados, obter_info_municipio, resolve_municipio,
};
use fiscal_nfse_mun::error::MunError;
use fiscal_nfse_mun::model::{
    Ambiente, CancelInput, ConstrucaoCivil, ConsultaFaixaInput, ConsultaListaOutput,
    ConsultaLoteOutput, ConsultaPeriodoInput, ConsultaRpsInput, EmitInput, EmitOutput, Emitente,
    Endereco, IbsCbsMunicipal, Intermediario, LinkParams, LoteInput, LoteOutput, MensagemRetorno,
    Rps, Servico, SituacaoLote, SituacaoLoteOutput, Status, SubstituirInput, TipoConsultaPeriodo,
    Tomador,
};
use fiscal_nfse_mun::provider::{CredenciaisProvedor, MunicipalProvider, ProviderCtx};
use fiscal_nfse_mun::registry::{resolve, resolve_por_nome};
use napi::Env;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::retorno::{Falha, Retorno, ler};

// ── Catálogo IBGE ───────────────────────────────────────────────────────────

/// Destino operacional de emissão para um município IBGE.
#[napi(object)]
pub struct NfseMunicipalDestino {
    /// `'padrao_nacional'`, `'nacional_municipal'` ou `'municipal'`.
    #[napi(ts_type = "'padrao_nacional' | 'nacional_municipal' | 'municipal'")]
    pub tipo: String,
    /// Nome canônico do provedor (quando não é Padrão Nacional central).
    pub provedor: Option<String>,
    /// Versão do padrão/protocolo ou leiaute DPS.
    pub versao: Option<String>,
    /// URL de produção.
    pub endpoint_producao: Option<String>,
    /// URL de homologação.
    pub endpoint_homologacao: Option<String>,
    /// `true` quando o provedor espera alíquota dividida por 100 (ex.: Giss, São Paulo).
    pub aliquota_dividir_100: Option<bool>,
    /// Observação operacional opcional.
    pub observacao: Option<String>,
}

/// Informações completas de um município mapeado no catálogo IBGE.
#[napi(object)]
pub struct NfseMunicipalInfoMunicipio {
    /// Código IBGE de 7 dígitos.
    pub ibge: String,
    /// Nome do município.
    pub nome: String,
    /// Sigla da UF.
    pub uf: String,
    /// Destino operacional.
    pub destino: NfseMunicipalDestino,
}

/// Resolve o destino de emissão de NFS-e para um código IBGE (7 dígitos).
/// Devolve `null` quando o município não está no catálogo.
#[napi(ts_return_type = "NfseMunicipalDestino | null")]
pub fn resolver_municipio_nfse(codigo_ibge: String) -> Retorno<Option<NfseMunicipalDestino>> {
    if let Err(e) = validar_ibge(&codigo_ibge) {
        return Retorno(Err(e));
    }
    Retorno(Ok(resolve_municipio(&codigo_ibge).map(Into::into)))
}

/// Retorna as informações do município e provedor NFS-e para o código IBGE informado.
/// Devolve `null` quando o município não está no catálogo.
#[napi(ts_return_type = "NfseMunicipalInfoMunicipio | null")]
pub fn obter_info_provedor_nfse(
    codigo_ibge: String,
) -> Retorno<Option<NfseMunicipalInfoMunicipio>> {
    if let Err(e) = validar_ibge(&codigo_ibge) {
        return Retorno(Err(e));
    }
    Retorno(Ok(obter_info_municipio(&codigo_ibge).map(Into::into)))
}

/// Lista todos os municípios mapeados no catálogo declarativo de NFS-e.
#[napi]
pub fn listar_municipios_nfse_suportados() -> Vec<NfseMunicipalInfoMunicipio> {
    listar_municipios_mapeados()
        .into_iter()
        .map(Into::into)
        .collect()
}

// ── Capacidades e Configuração ──────────────────────────────────────────────

/// Métodos de autenticação suportados por um provedor municipal.
#[napi(object)]
pub struct NfseMunicipalAutenticacao {
    pub mtls: bool,
    pub usuario_senha: bool,
    pub token: bool,
}

/// Operações suportadas pelo provedor selecionado.
#[napi(object)]
pub struct NfseMunicipalCapabilities {
    pub provedor: String,
    pub versao: String,
    pub emitir_unitario: bool,
    pub emitir_lote_sincrono: bool,
    pub emitir_lote_assincrono: bool,
    pub cancelar: bool,
    pub substituir: bool,
    pub consultar_por_numero: bool,
    pub consultar_lote: bool,
    pub consultar_situacao_lote: bool,
    pub consultar_por_rps: bool,
    pub consultar_por_faixa: bool,
    pub consultar_por_periodo: bool,
    pub gerar_link: bool,
    pub consultar_link: bool,
    pub autenticacao: NfseMunicipalAutenticacao,
}

/// Credenciais opcionais do provedor municipal.
#[napi(object)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalCredenciais {
    pub usuario: Option<String>,
    pub senha: Option<String>,
    pub frase_secreta: Option<String>,
    pub chave_acesso: Option<String>,
    pub token: Option<String>,
}

/// Configuração do [`NfseMunicipalClient`].
#[napi(object)]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalConfiguracao {
    /// Código IBGE do município (7 dígitos).
    pub codigo_municipio: String,
    /// Código TOM/SIAFI do município (opcional; usado por provedores como IPM).
    pub codigo_tom: Option<String>,
    /// Ambiente: `'1'` produção, `'2'` homologação.
    #[napi(ts_type = "'1' | '2'")]
    pub ambiente: String,
    /// Versão do layout quando aplicável (ex.: SP: `1` ou `2`).
    pub versao: Option<u32>,
    /// Inscrição municipal do prestador.
    pub inscricao_municipal: Option<String>,
    /// CNPJ do prestador.
    pub cnpj: Option<String>,
    /// Credenciais opcionais (usuário/senha/token/chave).
    #[serde(default, deserialize_with = "credenciais_sem_eco")]
    pub credenciais: Option<NfseMunicipalCredenciais>,
    /// Nome do provedor (ex.: `'Fiorilli'`), só para município fora do catálogo. Exige
    /// `endpointOverride`.
    pub provedor: Option<String>,
    /// Sobrescrita explícita da URL do webservice.
    pub endpoint_override: Option<String>,
    /// Autoridades certificadoras adicionais em PEM.
    pub ca_adicional_pem: Option<String>,
}

// ── Modelo de Entrada ───────────────────────────────────────────────────────

/// Endereço de emitente ou tomador.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalEndereco {
    pub logradouro: String,
    pub numero: String,
    pub complemento: Option<String>,
    pub bairro: String,
    pub c_mun: String,
    pub uf: String,
    pub cep: String,
}

/// Prestador (emitente) do serviço.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalEmitente {
    pub cnpj: String,
    pub im: Option<String>,
    pub razao_social: String,
    pub c_mun: String,
    pub uf: String,
    pub endereco: Option<NfseMunicipalEndereco>,
    pub optante_simples: Option<bool>,
}

/// Tomador do serviço.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalTomador {
    pub doc: Option<String>,
    pub razao_social: Option<String>,
    pub email: Option<String>,
    pub endereco: Option<NfseMunicipalEndereco>,
    pub im: Option<String>,
}

/// Intermediário do serviço.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalIntermediario {
    pub doc: String,
    pub razao_social: Option<String>,
    pub im: Option<String>,
    pub c_mun: Option<String>,
    pub iss_retido: Option<bool>,
}

/// Dados de obra de construção civil.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalConstrucaoCivil {
    pub codigo_obra: Option<String>,
    pub art: Option<String>,
    pub cib: Option<String>,
}

/// Grupo opcional IBS/CBS para layouts municipais adaptados à Reforma.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalIbsCbs {
    pub fin_nfse: Option<String>,
    pub ind_final: Option<String>,
    pub c_ind_op: Option<String>,
    pub ind_dest: Option<String>,
    pub cst: Option<String>,
    pub c_class_trib: Option<String>,
}

/// Dados do serviço prestado (valores sempre em centavos inteiros).
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalServico {
    pub valor_centavos: i64,
    pub valor_deducoes_centavos: Option<i64>,
    pub aliquota_iss: Option<String>,
    pub iss_retido: Option<bool>,
    pub item_lista_servico: String,
    pub cod_tributacao_municipio: Option<String>,
    pub cnae: Option<String>,
    pub discriminacao: String,
    pub c_mun_prestacao: Option<String>,
    pub valor_pis_centavos: Option<i64>,
    pub valor_cofins_centavos: Option<i64>,
    pub valor_inss_centavos: Option<i64>,
    pub valor_ir_centavos: Option<i64>,
    pub valor_csll_centavos: Option<i64>,
    pub outras_retencoes_centavos: Option<i64>,
    pub desconto_incondicionado_centavos: Option<i64>,
    pub desconto_condicionado_centavos: Option<i64>,
    pub exigibilidade_iss: Option<u32>,
    pub responsavel_retencao: Option<u32>,
    pub municipio_incidencia: Option<String>,
    pub numero_processo: Option<String>,
    pub construcao_civil: Option<NfseMunicipalConstrucaoCivil>,
    pub nbs: Option<String>,
    pub c_class_trib: Option<String>,
    pub c_ind_op: Option<String>,
    pub ibscbs: Option<NfseMunicipalIbsCbs>,
}

/// RPS (Recibo Provisório de Serviços).
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalRps {
    pub numero: i64,
    pub serie: String,
    pub tipo: Option<u32>,
    pub data_emissao: String,
    pub competencia: Option<String>,
    pub tomador: NfseMunicipalTomador,
    pub servico: NfseMunicipalServico,
    pub natureza_operacao: Option<String>,
    pub regime_especial_tributacao: Option<String>,
    pub incentivador_cultural: Option<bool>,
    pub intermediario: Option<NfseMunicipalIntermediario>,
    pub outras_informacoes: Option<String>,
}

/// Entrada de emissão unitária.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalEmitInput {
    pub emitente: NfseMunicipalEmitente,
    pub rps: NfseMunicipalRps,
}

/// Entrada de emissão em lote.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalLoteInput {
    pub numero_lote: i64,
    pub emitente: NfseMunicipalEmitente,
    pub rps: Vec<NfseMunicipalRps>,
    pub modo_sincrono: Option<bool>,
}

/// Entrada de cancelamento.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalCancelInput {
    pub numero_nfse: String,
    pub codigo_verificacao: Option<String>,
    pub motivo: String,
    pub codigo_motivo: Option<String>,
}

/// Entrada de substituição de NFS-e.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalSubstituirInput {
    pub cancelamento: NfseMunicipalCancelInput,
    pub rps_substituto: NfseMunicipalEmitInput,
}

/// Entrada de consulta por RPS.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalConsultaRpsInput {
    pub numero: i64,
    pub serie: String,
    pub tipo: Option<u32>,
}

/// Entrada de consulta por faixa numérica.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalConsultaFaixaInput {
    pub numero_inicial: i64,
    pub numero_final: Option<i64>,
    pub pagina: Option<u32>,
}

/// Entrada de consulta por período.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalConsultaPeriodoInput {
    pub data_inicial: String,
    pub data_final: String,
    pub pagina: Option<u32>,
    #[napi(ts_type = "'prestado' | 'tomado'")]
    pub tipo_servico: Option<String>,
}

/// Parâmetros para montagem determinística do link da NFS-e.
#[napi(object)]
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NfseMunicipalLinkParams {
    pub numero_nfse: String,
    pub codigo_verificacao: Option<String>,
    pub cnpj_prestador: String,
    pub inscricao_municipal: Option<String>,
    pub codigo_municipio: String,
}

// ── Modelo de Saída ─────────────────────────────────────────────────────────

/// Mensagem estruturada de erro ou alerta devolvida pelo provedor.
#[napi(object)]
pub struct NfseMunicipalMensagem {
    pub codigo: String,
    pub mensagem: String,
    pub correcao: Option<String>,
}

/// Resultado de emissão, consulta ou cancelamento unitário.
#[napi(object)]
pub struct NfseMunicipalEmitOutput {
    #[napi(ts_type = "'autorizado' | 'rejeitado' | 'processando' | 'cancelado'")]
    pub status: String,
    pub numero_nfse: Option<String>,
    pub codigo_verificacao: Option<String>,
    pub protocolo: Option<String>,
    pub data_emissao: Option<String>,
    pub xml: Option<String>,
    pub motivo: Option<String>,
    pub link: Option<String>,
    pub raw: String,
}

/// Resultado de emissão em lote.
#[napi(object)]
pub struct NfseMunicipalLoteOutput {
    #[napi(ts_type = "'autorizado' | 'rejeitado' | 'processando' | 'cancelado'")]
    pub status: String,
    pub numero_lote: Option<String>,
    pub protocolo: Option<String>,
    pub data_recebimento: Option<String>,
    pub notas: Vec<NfseMunicipalEmitOutput>,
    pub mensagens: Vec<NfseMunicipalMensagem>,
    pub alertas: Vec<NfseMunicipalMensagem>,
    pub raw: String,
}

/// Resultado de consulta de lote por protocolo.
#[napi(object)]
pub struct NfseMunicipalConsultaLoteOutput {
    #[napi(
        ts_type = "'nao_recebido' | 'nao_processado' | 'processado_com_erro' | 'processado_com_sucesso' | 'desconhecida'"
    )]
    pub situacao: String,
    pub notas: Vec<NfseMunicipalEmitOutput>,
    pub mensagens: Vec<NfseMunicipalMensagem>,
    pub alertas: Vec<NfseMunicipalMensagem>,
    pub raw: String,
}

/// Resultado de consulta da situação de um lote.
#[napi(object)]
pub struct NfseMunicipalSituacaoLoteOutput {
    #[napi(
        ts_type = "'nao_recebido' | 'nao_processado' | 'processado_com_erro' | 'processado_com_sucesso' | 'desconhecida'"
    )]
    pub situacao: String,
    pub mensagens: Vec<NfseMunicipalMensagem>,
    pub raw: String,
}

/// Resultado paginado de consultas por faixa ou período.
#[napi(object)]
pub struct NfseMunicipalConsultaListaOutput {
    pub notas: Vec<NfseMunicipalEmitOutput>,
    pub proxima_pagina: Option<u32>,
    pub mensagens: Vec<NfseMunicipalMensagem>,
    pub raw: String,
}

/// Propriedades dos erros de NFS-e Municipal, além das de `Error`.
#[napi(object)]
pub struct NfseMunicipalErro {
    #[napi(
        ts_type = "'MUNICIPIO_NAO_SUPORTADO' | 'NAO_IMPLEMENTADO' | 'CREDENCIAIS_AUSENTES' | 'ENTRADA_INVALIDA' | 'XML' | 'ASSINATURA' | 'TRANSPORTE' | 'ENVIO_INCERTO' | 'REJEICAO'"
    )]
    pub code: String,
    pub message: String,
    pub campo: Option<String>,
    pub identificador: Option<String>,
    pub http: Option<u32>,
    pub mensagens: Option<Vec<NfseMunicipalMensagem>>,
}

// ── Cliente Municipal ───────────────────────────────────────────────────────

/// Cliente de NFS-e Municipal (ABRASF 1.00..2.04, São Paulo PMSP e Simpliss).
#[napi]
pub struct NfseMunicipalClient {
    provider: &'static dyn MunicipalProvider,
    ctx: ProviderCtx,
}

#[napi]
impl NfseMunicipalClient {
    /// Prepara o cliente municipal para o município IBGE informado em `configuracao`.
    #[napi(constructor)]
    pub fn new(
        env: Env,
        pfx_buffer: Buffer,
        passphrase: String,
        #[napi(ts_arg_type = "NfseMunicipalConfiguracao")] configuracao: Value,
    ) -> napi::Result<Self> {
        criar_cliente_municipal(&pfx_buffer, &passphrase, configuracao)
            .map_err(|e| e.para_js(env.raw()))
    }

    /// Retorna as capacidades e métodos de autenticação suportados pelo provedor.
    #[napi]
    pub fn capabilities(&self) -> NfseMunicipalCapabilities {
        caps_para_js(self.provider)
    }

    /// Emite uma NFS-e unitária a partir do RPS.
    #[napi(ts_return_type = "Promise<NfseMunicipalEmitOutput>")]
    pub async fn emitir(
        &self,
        #[napi(ts_arg_type = "NfseMunicipalEmitInput")] input: Value,
    ) -> Retorno<NfseMunicipalEmitOutput> {
        let exec = async || {
            let dados: NfseMunicipalEmitInput = ler("input", input)?;
            let req = dados.para_crate()?;
            let res = self.provider.emitir(&req, &self.ctx).await?;
            Ok(res.into())
        };
        Retorno(exec().await)
    }

    /// Emite um lote de RPS (síncrono ou assíncrono).
    #[napi(ts_return_type = "Promise<NfseMunicipalLoteOutput>")]
    pub async fn emitir_lote(
        &self,
        #[napi(ts_arg_type = "NfseMunicipalLoteInput")] input: Value,
    ) -> Retorno<NfseMunicipalLoteOutput> {
        let exec = async || {
            let dados: NfseMunicipalLoteInput = ler("input", input)?;
            let req = dados.para_crate()?;
            let res = self.provider.emitir_lote(&req, &self.ctx).await?;
            Ok(res.into())
        };
        Retorno(exec().await)
    }

    /// Consulta uma NFS-e por número/chave.
    #[napi(ts_return_type = "Promise<NfseMunicipalEmitOutput>")]
    pub async fn consultar(&self, numero_nfse: String) -> Retorno<NfseMunicipalEmitOutput> {
        let res = self.provider.consultar(&numero_nfse, &self.ctx).await;
        Retorno(res.map(Into::into).map_err(Into::into))
    }

    /// Consulta um lote enviado pelo protocolo.
    #[napi(ts_return_type = "Promise<NfseMunicipalConsultaLoteOutput>")]
    pub async fn consultar_lote(
        &self,
        protocolo: String,
    ) -> Retorno<NfseMunicipalConsultaLoteOutput> {
        let res = self.provider.consultar_lote(&protocolo, &self.ctx).await;
        Retorno(res.map(Into::into).map_err(Into::into))
    }

    /// Consulta a situação de processamento de um lote pelo protocolo.
    #[napi(ts_return_type = "Promise<NfseMunicipalSituacaoLoteOutput>")]
    pub async fn consultar_situacao_lote(
        &self,
        protocolo: String,
    ) -> Retorno<NfseMunicipalSituacaoLoteOutput> {
        let res = self
            .provider
            .consultar_situacao_lote(&protocolo, &self.ctx)
            .await;
        Retorno(res.map(Into::into).map_err(Into::into))
    }

    /// Consulta uma NFS-e pela identificação do RPS.
    #[napi(ts_return_type = "Promise<NfseMunicipalEmitOutput>")]
    pub async fn consultar_por_rps(
        &self,
        #[napi(ts_arg_type = "NfseMunicipalConsultaRpsInput")] input: Value,
    ) -> Retorno<NfseMunicipalEmitOutput> {
        let exec = async || {
            let dados: NfseMunicipalConsultaRpsInput = ler("input", input)?;
            let req = ConsultaRpsInput {
                numero: dados.numero,
                serie: dados.serie,
                tipo: u8::try_from(dados.tipo.unwrap_or(1))
                    .map_err(|_| Falha::entrada("tipo", "esperado inteiro 0..255"))?,
            };
            let res = self.provider.consultar_por_rps(&req, &self.ctx).await?;
            Ok(res.into())
        };
        Retorno(exec().await)
    }

    /// Consulta NFS-e por faixa numérica.
    #[napi(ts_return_type = "Promise<NfseMunicipalConsultaListaOutput>")]
    pub async fn consultar_por_faixa(
        &self,
        #[napi(ts_arg_type = "NfseMunicipalConsultaFaixaInput")] input: Value,
    ) -> Retorno<NfseMunicipalConsultaListaOutput> {
        let exec = async || {
            let dados: NfseMunicipalConsultaFaixaInput = ler("input", input)?;
            let numero_inicial = u64::try_from(dados.numero_inicial)
                .map_err(|_| Falha::entrada("numeroInicial", "esperado inteiro não negativo"))?;
            let numero_final = dados
                .numero_final
                .map(|v| {
                    u64::try_from(v)
                        .map_err(|_| Falha::entrada("numeroFinal", "esperado inteiro não negativo"))
                })
                .transpose()?;
            let req = ConsultaFaixaInput {
                numero_inicial,
                numero_final,
                pagina: dados.pagina.unwrap_or(1),
            };
            let res = self.provider.consultar_por_faixa(&req, &self.ctx).await?;
            Ok(res.into())
        };
        Retorno(exec().await)
    }

    /// Consulta NFS-e por período (serviços prestados ou tomados).
    #[napi(ts_return_type = "Promise<NfseMunicipalConsultaListaOutput>")]
    pub async fn consultar_por_periodo(
        &self,
        #[napi(ts_arg_type = "NfseMunicipalConsultaPeriodoInput")] input: Value,
    ) -> Retorno<NfseMunicipalConsultaListaOutput> {
        let exec = async || {
            let dados: NfseMunicipalConsultaPeriodoInput = ler("input", input)?;
            let tipo_servico = match dados.tipo_servico.as_deref().unwrap_or("prestado") {
                "prestado" => TipoConsultaPeriodo::Prestado,
                "tomado" => TipoConsultaPeriodo::Tomado,
                _ => {
                    return Err(Falha::entrada(
                        "tipoServico",
                        "esperado 'prestado' ou 'tomado'",
                    ));
                }
            };
            let req = ConsultaPeriodoInput {
                data_inicial: dados.data_inicial,
                data_final: dados.data_final,
                pagina: dados.pagina.unwrap_or(1),
                tipo_servico,
            };
            let res = self.provider.consultar_por_periodo(&req, &self.ctx).await?;
            Ok(res.into())
        };
        Retorno(exec().await)
    }

    /// Cancela uma NFS-e.
    #[napi(ts_return_type = "Promise<NfseMunicipalEmitOutput>")]
    pub async fn cancelar(
        &self,
        #[napi(ts_arg_type = "NfseMunicipalCancelInput")] input: Value,
    ) -> Retorno<NfseMunicipalEmitOutput> {
        let exec = async || {
            let dados: NfseMunicipalCancelInput = ler("input", input)?;
            let req = dados.para_crate();
            let res = self.provider.cancelar(&req, &self.ctx).await?;
            Ok(res.into())
        };
        Retorno(exec().await)
    }

    /// Substitui uma NFS-e existente por um novo RPS.
    #[napi(ts_return_type = "Promise<NfseMunicipalEmitOutput>")]
    pub async fn substituir(
        &self,
        #[napi(ts_arg_type = "NfseMunicipalSubstituirInput")] input: Value,
    ) -> Retorno<NfseMunicipalEmitOutput> {
        let exec = async || {
            let dados: NfseMunicipalSubstituirInput = ler("input", input)?;
            let req = SubstituirInput {
                cancelamento: dados.cancelamento.para_crate(),
                rps_substituto: dados.rps_substituto.para_crate()?,
            };
            let res = self.provider.substituir(&req, &self.ctx).await?;
            Ok(res.into())
        };
        Retorno(exec().await)
    }

    /// Monta de forma determinística a URL de visualização da NFS-e, quando suportada.
    #[napi(ts_return_type = "string | null")]
    pub fn gerar_link(
        &self,
        #[napi(ts_arg_type = "NfseMunicipalLinkParams")] params: Value,
    ) -> Retorno<Option<String>> {
        let exec = || {
            let p: NfseMunicipalLinkParams = ler("params", params)?;
            let req = LinkParams {
                numero_nfse: p.numero_nfse,
                codigo_verificacao: p.codigo_verificacao,
                cnpj_prestador: p.cnpj_prestador,
                inscricao_municipal: p.inscricao_municipal,
                codigo_municipio: p.codigo_municipio,
            };
            Ok(self.provider.gerar_link(&req))
        };
        Retorno(exec())
    }
}

// ── Conversões ──────────────────────────────────────────────────────────────

fn validar_ibge(codigo: &str) -> Result<(), Falha> {
    if codigo.len() == 7 && codigo.bytes().all(|b| b.is_ascii_digit()) {
        Ok(())
    } else {
        Err(Falha::entrada("codigoIbge", "esperados 7 dígitos IBGE"))
    }
}

/// Lê as credenciais sem repetir o valor recebido na mensagem de erro.
fn credenciais_sem_eco<'de, D: Deserializer<'de>>(
    entrada: D,
) -> Result<Option<NfseMunicipalCredenciais>, D::Error> {
    let valor = Value::deserialize(entrada)?;
    if valor.is_null() {
        return Ok(None);
    }
    serde_json::from_value(valor).map(Some).map_err(|_| {
        D::Error::custom(
            "esperado objeto com usuario, senha, fraseSecreta, chaveAcesso ou token, em texto",
        )
    })
}

/// Provedor do município, ou o indicado em `provedor` quando o município não está no catálogo.
fn escolher_provedor(
    cfg: &NfseMunicipalConfiguracao,
) -> Result<&'static dyn MunicipalProvider, Falha> {
    let do_municipio = resolve(&cfg.codigo_municipio);
    let Some(nome) = cfg.provedor.as_deref() else {
        return do_municipio
            .ok_or_else(|| MunError::MunicipioNaoSuportado(cfg.codigo_municipio.clone()).into());
    };
    let indicado = resolve_por_nome(nome)
        .ok_or_else(|| Falha::entrada("provedor", "provedor municipal desconhecido"))?;
    if resolve_municipio(&cfg.codigo_municipio).is_some() {
        return match do_municipio {
            Some(p) if p.nome() == indicado.nome() => Ok(p),
            _ => Err(Falha::entrada(
                "provedor",
                "o catálogo indica outro destino para este município",
            )),
        };
    }
    if cfg
        .endpoint_override
        .as_deref()
        .is_none_or(|u| u.trim().is_empty())
    {
        return Err(Falha::entrada(
            "endpointOverride",
            "obrigatório quando o município não está no catálogo",
        ));
    }
    Ok(indicado)
}

fn criar_cliente_municipal(
    pfx: &[u8],
    passphrase: &str,
    configuracao: Value,
) -> Result<NfseMunicipalClient, Falha> {
    let cfg: NfseMunicipalConfiguracao = ler("", configuracao)?;
    validar_ibge(&cfg.codigo_municipio)?;
    let ambiente = match cfg.ambiente.as_str() {
        "1" => Ambiente::Producao,
        "2" => Ambiente::Homologacao,
        _ => return Err(Falha::entrada("ambiente", "esperado '1' ou '2'")),
    };
    let provider = escolher_provedor(&cfg)?;
    let mut ctx = ProviderCtx::novo(ambiente, pfx.to_vec(), passphrase);
    ctx.versao = u8::try_from(cfg.versao.unwrap_or(1))
        .map_err(|_| Falha::entrada("versao", "esperado inteiro 1..255"))?;
    ctx.inscricao_municipal = cfg.inscricao_municipal;
    ctx.cnpj = cfg.cnpj;
    ctx.codigo_municipio = Some(cfg.codigo_municipio);
    ctx.codigo_tom = cfg.codigo_tom;
    ctx.endpoint_override = cfg.endpoint_override;
    ctx.ca_adicional_pem = cfg.ca_adicional_pem;
    ctx.credenciais = cfg.credenciais.map(|c| CredenciaisProvedor {
        usuario: c.usuario,
        senha: c.senha,
        frase_secreta: c.frase_secreta,
        chave_acesso: c.chave_acesso,
        token: c.token,
    });
    // Valida certificado/CA imediatamente na construção.
    let _ = ctx.http_client()?;
    Ok(NfseMunicipalClient { provider, ctx })
}

fn caps_para_js(provider: &'static dyn MunicipalProvider) -> NfseMunicipalCapabilities {
    let c: ProviderCapabilities = provider.capabilities();
    let a: AutenticacaoSuportada = c.autenticacao;
    NfseMunicipalCapabilities {
        provedor: provider.nome().to_owned(),
        versao: provider.versao().to_owned(),
        emitir_unitario: c.emitir_unitario,
        emitir_lote_sincrono: c.emitir_lote_sincrono,
        emitir_lote_assincrono: c.emitir_lote_assincrono,
        cancelar: c.cancelar,
        substituir: c.substituir,
        consultar_por_numero: c.consultar_por_numero,
        consultar_lote: c.consultar_lote,
        consultar_situacao_lote: c.consultar_situacao_lote,
        consultar_por_rps: c.consultar_por_rps,
        consultar_por_faixa: c.consultar_por_faixa,
        consultar_por_periodo: c.consultar_por_periodo,
        gerar_link: c.gerar_link,
        consultar_link: c.consultar_link,
        autenticacao: NfseMunicipalAutenticacao {
            mtls: a.mtls,
            usuario_senha: a.usuario_senha,
            token: a.token,
        },
    }
}

impl NfseMunicipalEndereco {
    fn para_crate(self) -> Endereco {
        Endereco {
            logradouro: self.logradouro,
            numero: self.numero,
            complemento: self.complemento,
            bairro: self.bairro,
            c_mun: self.c_mun,
            uf: self.uf,
            cep: self.cep,
        }
    }
}

impl NfseMunicipalEmitente {
    fn para_crate(self) -> Emitente {
        Emitente {
            cnpj: self.cnpj,
            im: self.im,
            razao_social: self.razao_social,
            c_mun: self.c_mun,
            uf: self.uf,
            endereco: self.endereco.map(NfseMunicipalEndereco::para_crate),
            optante_simples: self.optante_simples.unwrap_or(false),
        }
    }
}

impl NfseMunicipalTomador {
    fn para_crate(self) -> Tomador {
        Tomador {
            doc: self.doc,
            razao_social: self.razao_social,
            email: self.email,
            endereco: self.endereco.map(NfseMunicipalEndereco::para_crate),
            im: self.im,
        }
    }
}

impl NfseMunicipalIntermediario {
    fn para_crate(self) -> Intermediario {
        Intermediario {
            doc: self.doc,
            razao_social: self.razao_social,
            im: self.im,
            c_mun: self.c_mun,
            iss_retido: self.iss_retido.unwrap_or(false),
        }
    }
}

impl NfseMunicipalServico {
    fn para_crate(self) -> Result<Servico, Falha> {
        let exigibilidade_iss = self
            .exigibilidade_iss
            .map(|v| {
                u8::try_from(v)
                    .map_err(|_| Falha::entrada("exigibilidadeIss", "esperado inteiro 1..7"))
            })
            .transpose()?;
        let responsavel_retencao = self
            .responsavel_retencao
            .map(|v| {
                u8::try_from(v)
                    .map_err(|_| Falha::entrada("responsavelRetencao", "esperado inteiro 1..2"))
            })
            .transpose()?;
        Ok(Servico {
            valor_centavos: self.valor_centavos,
            valor_deducoes_centavos: self.valor_deducoes_centavos.unwrap_or(0),
            aliquota_iss: self.aliquota_iss,
            iss_retido: self.iss_retido.unwrap_or(false),
            item_lista_servico: self.item_lista_servico,
            cod_tributacao_municipio: self.cod_tributacao_municipio,
            cnae: self.cnae,
            discriminacao: self.discriminacao,
            c_mun_prestacao: self.c_mun_prestacao,
            valor_pis_centavos: self.valor_pis_centavos.unwrap_or(0),
            valor_cofins_centavos: self.valor_cofins_centavos.unwrap_or(0),
            valor_inss_centavos: self.valor_inss_centavos.unwrap_or(0),
            valor_ir_centavos: self.valor_ir_centavos.unwrap_or(0),
            valor_csll_centavos: self.valor_csll_centavos.unwrap_or(0),
            outras_retencoes_centavos: self.outras_retencoes_centavos.unwrap_or(0),
            desconto_incondicionado_centavos: self.desconto_incondicionado_centavos.unwrap_or(0),
            desconto_condicionado_centavos: self.desconto_condicionado_centavos.unwrap_or(0),
            exigibilidade_iss,
            responsavel_retencao,
            municipio_incidencia: self.municipio_incidencia,
            numero_processo: self.numero_processo,
            construcao_civil: self.construcao_civil.map(|c| ConstrucaoCivil {
                codigo_obra: c.codigo_obra,
                art: c.art,
                cib: c.cib,
            }),
            nbs: self.nbs,
            c_class_trib: self.c_class_trib,
            c_ind_op: self.c_ind_op,
            ibscbs: self.ibscbs.map(|i| IbsCbsMunicipal {
                fin_nfse: i.fin_nfse,
                ind_final: i.ind_final,
                c_ind_op: i.c_ind_op,
                ind_dest: i.ind_dest,
                cst: i.cst,
                c_class_trib: i.c_class_trib,
            }),
        })
    }
}

impl NfseMunicipalRps {
    fn para_crate(self) -> Result<Rps, Falha> {
        let tipo = u8::try_from(self.tipo.unwrap_or(1))
            .map_err(|_| Falha::entrada("tipo", "esperado inteiro 1..3"))?;
        Ok(Rps {
            numero: self.numero,
            serie: self.serie,
            tipo,
            data_emissao: self.data_emissao,
            competencia: self.competencia,
            tomador: self.tomador.para_crate(),
            servico: self.servico.para_crate()?,
            natureza_operacao: self.natureza_operacao,
            regime_especial_tributacao: self.regime_especial_tributacao,
            incentivador_cultural: self.incentivador_cultural.unwrap_or(false),
            intermediario: self
                .intermediario
                .map(NfseMunicipalIntermediario::para_crate),
            outras_informacoes: self.outras_informacoes,
        })
    }
}

impl NfseMunicipalEmitInput {
    fn para_crate(self) -> Result<EmitInput, Falha> {
        Ok(EmitInput {
            emitente: self.emitente.para_crate(),
            rps: self.rps.para_crate()?,
        })
    }
}

impl NfseMunicipalLoteInput {
    fn para_crate(self) -> Result<LoteInput, Falha> {
        let numero_lote = u64::try_from(self.numero_lote)
            .map_err(|_| Falha::entrada("numeroLote", "esperado inteiro não negativo"))?;
        let rps = self
            .rps
            .into_iter()
            .map(NfseMunicipalRps::para_crate)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(LoteInput {
            numero_lote,
            emitente: self.emitente.para_crate(),
            rps,
            modo_sincrono: self.modo_sincrono.unwrap_or(false),
        })
    }
}

impl NfseMunicipalCancelInput {
    fn para_crate(self) -> CancelInput {
        CancelInput {
            numero_nfse: self.numero_nfse,
            codigo_verificacao: self.codigo_verificacao,
            motivo: self.motivo,
            codigo_motivo: self.codigo_motivo,
        }
    }
}

impl From<DestinoNfse> for NfseMunicipalDestino {
    fn from(d: DestinoNfse) -> Self {
        match d {
            DestinoNfse::PadraoNacional => Self {
                tipo: "padrao_nacional".into(),
                provedor: None,
                versao: None,
                endpoint_producao: None,
                endpoint_homologacao: None,
                aliquota_dividir_100: None,
                observacao: None,
            },
            DestinoNfse::NacionalMunicipal(b) => Self {
                tipo: "nacional_municipal".into(),
                provedor: Some(b.provedor),
                versao: Some(b.versao_dps),
                endpoint_producao: Some(b.endpoint_producao),
                endpoint_homologacao: Some(b.endpoint_homologacao),
                aliquota_dividir_100: None,
                observacao: None,
            },
            DestinoNfse::Municipal(b) => Self {
                tipo: "municipal".into(),
                provedor: Some(b.provedor),
                versao: Some(b.versao),
                endpoint_producao: Some(b.endpoint_producao),
                endpoint_homologacao: Some(b.endpoint_homologacao),
                aliquota_dividir_100: Some(b.aliquota_dividir_100),
                observacao: b.observacao,
            },
        }
    }
}

impl From<InfoMunicipio> for NfseMunicipalInfoMunicipio {
    fn from(info: InfoMunicipio) -> Self {
        Self {
            ibge: info.ibge,
            nome: info.nome,
            uf: info.uf,
            destino: info.destino.into(),
        }
    }
}

fn status_str(s: Status) -> String {
    match s {
        Status::Autorizado => "autorizado",
        Status::Rejeitado => "rejeitado",
        Status::Processando => "processando",
        Status::Cancelado => "cancelado",
    }
    .into()
}

fn situacao_str(s: SituacaoLote) -> String {
    match s {
        SituacaoLote::NaoRecebido => "nao_recebido",
        SituacaoLote::NaoProcessado => "nao_processado",
        SituacaoLote::ProcessadoComErro => "processado_com_erro",
        SituacaoLote::ProcessadoComSucesso => "processado_com_sucesso",
        SituacaoLote::Desconhecida(_) => "desconhecida",
    }
    .into()
}

impl From<MensagemRetorno> for NfseMunicipalMensagem {
    fn from(m: MensagemRetorno) -> Self {
        Self {
            codigo: m.codigo,
            mensagem: m.mensagem,
            correcao: m.correcao,
        }
    }
}

impl From<EmitOutput> for NfseMunicipalEmitOutput {
    fn from(o: EmitOutput) -> Self {
        Self {
            status: status_str(o.status),
            numero_nfse: o.numero_nfse,
            codigo_verificacao: o.codigo_verificacao,
            protocolo: o.protocolo,
            data_emissao: o.data_emissao,
            xml: o.xml,
            motivo: o.motivo,
            link: o.link,
            raw: o.raw,
        }
    }
}

impl From<LoteOutput> for NfseMunicipalLoteOutput {
    fn from(o: LoteOutput) -> Self {
        Self {
            status: status_str(o.status),
            numero_lote: o.numero_lote,
            protocolo: o.protocolo,
            data_recebimento: o.data_recebimento,
            notas: o.notas.into_iter().map(Into::into).collect(),
            mensagens: o.mensagens.into_iter().map(Into::into).collect(),
            alertas: o.alertas.into_iter().map(Into::into).collect(),
            raw: o.raw,
        }
    }
}

impl From<ConsultaLoteOutput> for NfseMunicipalConsultaLoteOutput {
    fn from(o: ConsultaLoteOutput) -> Self {
        Self {
            situacao: situacao_str(o.situacao),
            notas: o.notas.into_iter().map(Into::into).collect(),
            mensagens: o.mensagens.into_iter().map(Into::into).collect(),
            alertas: o.alertas.into_iter().map(Into::into).collect(),
            raw: o.raw,
        }
    }
}

impl From<SituacaoLoteOutput> for NfseMunicipalSituacaoLoteOutput {
    fn from(o: SituacaoLoteOutput) -> Self {
        Self {
            situacao: situacao_str(o.situacao),
            mensagens: o.mensagens.into_iter().map(Into::into).collect(),
            raw: o.raw,
        }
    }
}

impl From<ConsultaListaOutput> for NfseMunicipalConsultaListaOutput {
    fn from(o: ConsultaListaOutput) -> Self {
        Self {
            notas: o.notas.into_iter().map(Into::into).collect(),
            proxima_pagina: o.proxima_pagina,
            mensagens: o.mensagens.into_iter().map(Into::into).collect(),
            raw: o.raw,
        }
    }
}

impl From<MunError> for Falha {
    fn from(erro: MunError) -> Self {
        let msg = erro.to_string();
        match erro {
            MunError::MunicipioNaoSuportado(_) => Self::nova("MUNICIPIO_NAO_SUPORTADO", msg),
            MunError::NaoImplementado(_) => Self::nova("NAO_IMPLEMENTADO", msg),
            MunError::CredenciaisAusentes(_) => Self::nova("CREDENCIAIS_AUSENTES", msg),
            MunError::Validacao(_) => Self::nova("ENTRADA_INVALIDA", msg),
            MunError::Xml(_) => Self::nova("XML", msg),
            MunError::Assinatura(_) => Self::nova("ASSINATURA", msg),
            MunError::Transporte(_) => Self::nova("TRANSPORTE", msg),
            MunError::EnvioIncerto { identificador, .. } => {
                Self::nova("ENVIO_INCERTO", msg).com("identificador", identificador)
            }
            MunError::Rejeicao {
                http, mensagens, ..
            } => {
                let lista: Vec<Value> = mensagens
                    .into_iter()
                    .map(|m| {
                        let mut obj = json!({"codigo": m.codigo, "mensagem": m.mensagem});
                        if let Some(c) = m.correcao {
                            obj["correcao"] = c.into();
                        }
                        obj
                    })
                    .collect();
                Self::nova("REJEICAO", msg)
                    .com("http", http)
                    .com("mensagens", lista)
            }
        }
    }
}
