use serde_json::{Map, Value};

use super::erro::{Erro, Mensagem, Result};

/// Rotas e nomes de campos das APIs nacionais, todos em um só lugar.
///
/// **Pendente de confirmação no Swagger oficial**, que exige certificado de
/// cliente e não foi lido. [`Contrato::provisorio`] junta dois tipos de
/// informação:
///
/// | Origem | O que vem dela |
/// |--------|----------------|
/// | Manual do Emissor Público v1.0 (17/03/2025) | rotas `/nfse`, `/nfse/{chaveAcesso}`, `/dps/{id}`, `/nfse/{chaveAcesso}/eventos` e a consulta do evento por tipo e sequência |
/// | Manual das APIs do ADN v1.2 (09/12/2026) | rotas `/DFe/{NSU}`, `/DFe/PrimeiroNSU/{data}` e `/NFSe/{ChaveAcesso}/Eventos`; `cnpjConsulta` e `cpfConsulta`; `Erros`, `Alertas`, `Codigo`, `Descricao` e `TipoConsulta` |
/// | **Não oficial**: cópias do Swagger e clientes publicados por terceiros | todos os outros nomes de campos, o parâmetro `lote` e os textos de `StatusProcessamento` |
///
/// Os campos do JSON são caminhos: `/chaveAcesso` fica na raiz e
/// `/dados/chaveAcesso` fica dentro de `dados`. Na leitura, maiúsculas e
/// minúsculas não fazem diferença, porque a Sefin e o ADN não usam o mesmo
/// padrão. Se o Swagger mostrar outro formato, basta trocar os valores aqui.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contrato {
    /// Sefin: envio da DPS.
    pub rota_emissao: String,
    /// Sefin: consulta da NFS-e. `{chave}` dá lugar à chave de acesso.
    pub rota_nfse: String,
    /// Sefin: consulta da DPS. `{id}` dá lugar ao identificador.
    pub rota_dps: String,
    /// Sefin: envio do pedido de registro de evento, com `{chave}`.
    pub rota_eventos: String,
    /// Sefin: consulta de um evento, com `{chave}`, `{tipo}` e `{sequencia}`.
    pub rota_evento: String,
    /// Sefin/ADN: download do DANFSE em PDF, com `{chave}`.
    pub rota_danfse: String,
    /// Parâmetros municipais: dados do convênio, com `{cMun}`.
    pub rota_param_convenio: String,
    /// Parâmetros municipais: alíquota vigente, com `{cMun}` e `{cTribNac}`.
    pub rota_param_aliquota: String,
    /// Parâmetros municipais: histórico de alíquotas, com `{cMun}` e `{cTribNac}`.
    pub rota_param_historico_aliquota: String,
    /// Parâmetros municipais: regimes especiais, com `{cMun}` e `{cTribNac}`.
    pub rota_param_regimes_especiais: String,
    /// Parâmetros municipais: regras de retenções, com `{cMun}`.
    pub rota_param_retencoes: String,
    /// Parâmetros municipais: benefícios municipais, com `{cMun}`.
    pub rota_param_beneficios: String,
    /// ADN: distribuição de documentos, com `{nsu}`.
    pub rota_dfe: String,
    /// ADN: primeiro NSU de um dia, com `{data}` em AAAA-MM-DD.
    pub rota_primeiro_nsu: String,
    /// ADN: eventos de uma NFS-e, com `{chave}`.
    pub rota_eventos_adn: String,
    /// ADN: parâmetro com o CNPJ consultado.
    pub parametro_cnpj: String,
    /// ADN: parâmetro com o CPF consultado.
    pub parametro_cpf: String,
    /// ADN: parâmetro que pede vários documentos ou um só.
    pub parametro_lote: String,
    /// XML da DPS no pedido.
    pub pedido_dps: String,
    /// XML do pedido de registro de evento no pedido.
    pub pedido_evento: String,
    /// XML da NFS-e na resposta.
    pub resposta_nfse: String,
    /// XML do evento na resposta.
    pub resposta_evento: String,
    /// Chave de acesso na resposta e em cada documento do ADN.
    pub resposta_chave: String,
    /// Identificador da DPS na resposta.
    pub resposta_id_dps: String,
    /// Avisos na resposta.
    pub resposta_alertas: String,
    /// Lista de erros na resposta.
    pub resposta_erros: String,
    /// Erro único na resposta.
    pub resposta_erro: String,
    /// Código, dentro de cada mensagem.
    pub mensagem_codigo: String,
    /// Texto, dentro de cada mensagem.
    pub mensagem_descricao: String,
    /// Detalhe, dentro de cada mensagem.
    pub mensagem_complemento: String,
    /// ADN: situação do processamento.
    pub adn_situacao: String,
    /// ADN: situação que indica documentos encontrados.
    pub adn_localizados: String,
    /// ADN: situação que indica que não há documento.
    pub adn_sem_documentos: String,
    /// ADN: como a consulta foi autorizada.
    pub adn_tipo_consulta: String,
    /// ADN: lista de documentos.
    pub adn_documentos: String,
    /// ADN: primeiro NSU do dia.
    pub adn_primeiro_nsu: String,
    /// NSU, dentro de cada documento.
    pub documento_nsu: String,
    /// Tipo do documento, dentro de cada documento.
    pub documento_tipo: String,
    /// Tipo do evento, dentro de cada documento.
    pub documento_tipo_evento: String,
    /// XML, dentro de cada documento.
    pub documento_xml: String,
    /// Data de geração do NSU, dentro de cada documento.
    pub documento_data: String,
}

impl Contrato {
    /// O que se sabe hoje, sem confirmação no Swagger oficial.
    pub fn provisorio() -> Self {
        Self {
            rota_emissao: "/nfse".into(),
            rota_nfse: "/nfse/{chave}".into(),
            rota_dps: "/dps/{id}".into(),
            rota_eventos: "/nfse/{chave}/eventos".into(),
            rota_evento: "/nfse/{chave}/eventos/{tipo}/{sequencia}".into(),
            rota_danfse: "/danfse/{chave}".into(),
            rota_param_convenio: "/parametros_municipais/{cMun}/convenio".into(),
            rota_param_aliquota: "/parametros_municipais/{cMun}/{cTribNac}/aliquota".into(),
            rota_param_historico_aliquota:
                "/parametros_municipais/{cMun}/{cTribNac}/historicoaliquota".into(),
            rota_param_regimes_especiais:
                "/parametros_municipais/{cMun}/{cTribNac}/regimesespeciais".into(),
            rota_param_retencoes: "/parametros_municipais/{cMun}/retencoes".into(),
            rota_param_beneficios: "/parametros_municipais/{cMun}/beneficios".into(),
            rota_dfe: "/DFe/{nsu}".into(),
            rota_primeiro_nsu: "/DFe/PrimeiroNSU/{data}".into(),
            rota_eventos_adn: "/NFSe/{chave}/Eventos".into(),
            parametro_cnpj: "cnpjConsulta".into(),
            parametro_cpf: "cpfConsulta".into(),
            parametro_lote: "lote".into(),
            pedido_dps: "/dpsXmlGZipB64".into(),
            pedido_evento: "/pedidoRegistroEventoXmlGZipB64".into(),
            resposta_nfse: "/nfseXmlGZipB64".into(),
            resposta_evento: "/eventoXmlGZipB64".into(),
            resposta_chave: "/chaveAcesso".into(),
            resposta_id_dps: "/idDps".into(),
            resposta_alertas: "/alertas".into(),
            resposta_erros: "/erros".into(),
            resposta_erro: "/erro".into(),
            mensagem_codigo: "/codigo".into(),
            mensagem_descricao: "/descricao".into(),
            mensagem_complemento: "/complemento".into(),
            adn_situacao: "/StatusProcessamento".into(),
            adn_localizados: "DOCUMENTOS_LOCALIZADOS".into(),
            adn_sem_documentos: "NENHUM_DOCUMENTO_LOCALIZADO".into(),
            adn_tipo_consulta: "/TipoConsulta".into(),
            adn_documentos: "/LoteDFe".into(),
            adn_primeiro_nsu: "/PrimeiroNSU".into(),
            documento_nsu: "/NSU".into(),
            documento_tipo: "/TipoDocumento".into(),
            documento_tipo_evento: "/TipoEvento".into(),
            documento_xml: "/ArquivoXml".into(),
            documento_data: "/DataHoraGeracao".into(),
        }
    }

    /// Erros da resposta: a lista, o erro único ou os dois.
    pub(super) fn erros(&self, corpo: &Value) -> Vec<Mensagem> {
        let mut erros = self.mensagens(corpo, &self.resposta_erros);
        if self.resposta_erro != self.resposta_erros {
            erros.extend(self.mensagens(corpo, &self.resposta_erro));
        }
        erros
    }

    pub(super) fn alertas(&self, corpo: &Value) -> Vec<Mensagem> {
        self.mensagens(corpo, &self.resposta_alertas)
    }

    /// Lê uma mensagem só ou uma lista delas, sem as vazias.
    fn mensagens(&self, corpo: &Value, caminho: &str) -> Vec<Mensagem> {
        let lista = match achar(corpo, caminho) {
            Some(Value::Array(lista)) => lista.as_slice(),
            Some(unica) => std::slice::from_ref(unica),
            None => &[],
        };
        lista
            .iter()
            .map(|m| Mensagem {
                codigo: texto(m, &self.mensagem_codigo).unwrap_or_default(),
                descricao: texto(m, &self.mensagem_descricao).unwrap_or_default(),
                complemento: texto(m, &self.mensagem_complemento),
            })
            .filter(|m| !m.codigo.is_empty() || !m.descricao.is_empty())
            .collect()
    }
}

/// Valor no caminho indicado. Prefere o nome exato e aceita outra caixa.
pub(super) fn achar<'a>(valor: &'a Value, caminho: &str) -> Option<&'a Value> {
    caminho
        .strip_prefix('/')?
        .split('/')
        .try_fold(valor, |valor, nome| {
            let campos = valor.as_object()?;
            campos.get(nome).or_else(|| {
                let igual = |c: &&String| c.eq_ignore_ascii_case(nome);
                campos.keys().find(igual).map(|c| &campos[c])
            })
        })
}

/// Texto ou número no caminho indicado, sem aceitar vazio.
pub(super) fn texto(valor: &Value, caminho: &str) -> Option<String> {
    let texto = match achar(valor, caminho)? {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!texto.is_empty()).then_some(texto)
}

/// Monta o JSON do pedido, criando os objetos do caminho.
pub(super) fn montar(caminho: &str, valor: String) -> Result<Value> {
    let invalido = || Erro::entrada("Contrato", "caminho de campo do pedido inválido");
    let nomes = caminho.strip_prefix('/').ok_or_else(invalido)?;
    nomes
        .rsplit('/')
        .try_fold(Value::String(valor), |valor, nome| {
            if nome.is_empty() {
                return Err(invalido());
            }
            Ok(Value::Object(Map::from_iter([(nome.to_owned(), valor)])))
        })
}

/// Troca cada `{nome}` da rota pelo valor. Os valores já chegam conferidos.
pub(super) fn preencher(rota: &str, valores: &[(&str, &str)]) -> Result<String> {
    let mut pronta = rota.to_owned();
    for (nome, valor) in valores {
        let marca = format!("{{{nome}}}");
        if !pronta.contains(&marca) {
            return Err(Erro::entrada(
                "Contrato",
                format!("a rota deve conter {marca}"),
            ));
        }
        pronta = pronta.replace(&marca, valor);
    }
    Ok(pronta)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn pedido_pode_ficar_na_raiz_ou_em_objetos() {
        assert_eq!(montar("/xml", "1".into()).unwrap(), json!({"xml": "1"}));
        assert_eq!(
            montar("/a/b", "1".into()).unwrap(),
            json!({"a": {"b": "1"}})
        );
        for caminho in ["", "xml", "/", "/a//b"] {
            assert!(montar(caminho, "1".into()).is_err(), "aceitou {caminho}");
        }
    }

    #[test]
    fn leitura_prefere_o_nome_exato_e_aceita_outra_caixa() {
        let corpo = json!({"IDDPS": "outro", "idDps": "exato", "Dados": {"Chave": 7}});
        assert_eq!(texto(&corpo, "/idDps").as_deref(), Some("exato"));
        assert_eq!(texto(&corpo, "/dados/chave").as_deref(), Some("7"));
        assert_eq!(texto(&corpo, "/dados"), None);
        assert_eq!(texto(&json!({"a": " "}), "/a"), None);
    }

    #[test]
    fn erro_unico_e_lista_sao_lidos() {
        let c = Contrato::provisorio();
        for corpo in [
            json!({"erros": [{"Codigo": "E1", "Descricao": "x"}]}),
            json!({"Erros": [{"codigo": "E1", "descricao": "x"}, {}]}),
            json!({"erro": {"codigo": "E1", "descricao": "x"}}),
            json!({"erro": [{"codigo": "E1", "descricao": "x", "complemento": ""}]}),
        ] {
            let esperado = Mensagem {
                codigo: "E1".into(),
                descricao: "x".into(),
                complemento: None,
            };
            assert_eq!(c.erros(&corpo), [esperado], "{corpo}");
        }
        for corpo in [json!({}), json!({"erros": []}), json!({"erro": null})] {
            assert!(c.erros(&corpo).is_empty(), "{corpo}");
        }
    }

    #[test]
    fn rota_sem_o_lugar_do_valor_e_recusada() {
        let rota = preencher("/a/{x}/{y}", &[("x", "1"), ("y", "2")]);
        assert_eq!(rota.unwrap(), "/a/1/2");
        assert!(preencher("/a", &[("x", "1")]).is_err());
    }
}
