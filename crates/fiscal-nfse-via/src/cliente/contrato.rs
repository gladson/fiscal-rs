use serde_json::{Map, Value};

use crate::error::{Notificacao, Result, ViaError};

/// Rotas e nomes de campos da API, todos em um só lugar.
///
/// **Pendente de confirmação no Swagger**, que exige certificado de cliente e
/// ainda não foi lido. [`Contrato::provisorio`] junta três tipos de informação:
///
/// | Origem | O que vem dela |
/// |--------|----------------|
/// | Anexo II v1.0 e v1.1, já substituídos | rotas `/nfsev`, `/cancelamento`, `/substituicao`, `/Consulta/protocolo` e `/Consulta/chaveacesso`; texto da nota validada; campos `notaFiscalViaXmlGZipBase64` e `eventoViaXmlGZipBase64` |
/// | Anexos V e VI v1.02, de **outras** APIs do mesmo sistema | prefixo `/recepcao`; `sucesso`, `dados`, `notificacoes`, `tipoNotificacao`, `codigo` e `mensagem` |
/// | Passo a passo v1.0, já substituído | prefixo `/concessionarias`, deduzido do endereço do Swagger de consultas |
/// | **Suposição** | campos `cnpj` e `chaveAcesso` na raiz do pedido; `dados.protocolo` e `dados.descricao` na resposta; nomes dos parâmetros das consultas |
///
/// Os campos do JSON são JSON Pointers (RFC 6901): `/cnpj` fica na raiz e
/// `/cabecalho/cnpj` fica dentro de `cabecalho`. Se o Swagger mostrar outro
/// formato, basta trocar os valores aqui.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contrato {
    /// Rota de envio da nota.
    pub rota_nota: String,
    /// Rota de envio do cancelamento.
    pub rota_cancelamento: String,
    /// Rota de envio da substituição.
    pub rota_substituicao: String,
    /// Rota da consulta por protocolo. `{valor}` dá lugar ao protocolo.
    pub rota_consulta_protocolo: String,
    /// Rota da consulta por chave da nota ou identificador do evento, no lugar
    /// de `{valor}`.
    pub rota_consulta_chave: String,
    /// CNPJ da concessionária no pedido.
    pub pedido_cnpj: String,
    /// Chave de acesso no pedido.
    pub pedido_chave: String,
    /// XML da nota no pedido.
    pub pedido_nota: String,
    /// XML do evento no pedido.
    pub pedido_evento: String,
    /// Indicador de sucesso na resposta.
    pub resposta_sucesso: String,
    /// Protocolo de recepção na resposta.
    pub resposta_protocolo: String,
    /// Dados da resposta. Vazio significa que não há registro.
    pub resposta_dados: String,
    /// Texto da situação do documento, na consulta.
    pub resposta_situacao: String,
    /// Texto que indica documento validado. Só ele confirma a validação.
    pub situacao_validada: String,
    /// Lista de mensagens na resposta.
    pub resposta_notificacoes: String,
    /// Tipo, dentro de cada mensagem: 0 é erro e 1 é alerta.
    pub notificacao_tipo: String,
    /// Código, dentro de cada mensagem.
    pub notificacao_codigo: String,
    /// Texto, dentro de cada mensagem.
    pub notificacao_mensagem: String,
}

impl Contrato {
    /// O que se sabe hoje, sem confirmação no Swagger.
    pub fn provisorio() -> Self {
        Self {
            rota_nota: "/recepcao/nfsev".into(),
            rota_cancelamento: "/recepcao/cancelamento".into(),
            rota_substituicao: "/recepcao/substituicao".into(),
            rota_consulta_protocolo: "/concessionarias/Consulta/protocolo?protocolo={valor}".into(),
            rota_consulta_chave: "/concessionarias/Consulta/chaveacesso?chaveAcesso={valor}".into(),
            pedido_cnpj: "/cnpj".into(),
            pedido_chave: "/chaveAcesso".into(),
            pedido_nota: "/notaFiscalViaXmlGZipBase64".into(),
            pedido_evento: "/eventoViaXmlGZipBase64".into(),
            resposta_sucesso: "/sucesso".into(),
            resposta_protocolo: "/dados/protocolo".into(),
            resposta_dados: "/dados".into(),
            resposta_situacao: "/dados/descricao".into(),
            situacao_validada: "Documento validado com sucesso no Ambiente Nacional da NFS-e Via"
                .into(),
            resposta_notificacoes: "/notificacoes".into(),
            notificacao_tipo: "/tipoNotificacao".into(),
            notificacao_codigo: "/codigo".into(),
            notificacao_mensagem: "/mensagem".into(),
        }
    }

    pub(super) fn sucesso(&self, corpo: &Value) -> Option<bool> {
        corpo.pointer(&self.resposta_sucesso)?.as_bool()
    }

    fn lista<'a>(&self, corpo: &'a Value) -> &'a [Value] {
        corpo
            .pointer(&self.resposta_notificacoes)
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// A resposta não traz dados de nenhum documento.
    pub(super) fn sem_dados(&self, corpo: &Value) -> bool {
        match corpo.pointer(&self.resposta_dados) {
            None | Some(Value::Null) => true,
            Some(Value::Array(a)) => a.is_empty(),
            Some(Value::Object(o)) => o.is_empty(),
            Some(_) => false,
        }
    }

    /// Há mensagens, e todas são alertas. No Anexo V é assim que o sistema
    /// informa que não encontrou nada, com `sucesso` falso.
    pub(super) fn so_alertas(&self, corpo: &Value) -> bool {
        let lista = self.lista(corpo);
        let alerta = |n: &Value| texto(n, &self.notificacao_tipo).as_deref() == Some("1");
        !lista.is_empty() && lista.iter().all(alerta)
    }

    pub(super) fn validado(&self, corpo: &Value) -> bool {
        let limpo = |s: &str| s.trim().trim_end_matches('.').to_owned();
        texto(corpo, &self.resposta_situacao)
            .is_some_and(|t| limpo(&t) == limpo(&self.situacao_validada))
    }

    pub(super) fn notificacoes(&self, corpo: &Value) -> Vec<Notificacao> {
        self.lista(corpo)
            .iter()
            .map(|n| Notificacao {
                codigo: texto(n, &self.notificacao_codigo).unwrap_or_default(),
                mensagem: texto(n, &self.notificacao_mensagem).unwrap_or_default(),
            })
            .collect()
    }
}

/// Texto ou número no caminho indicado, sem aceitar vazio.
pub(super) fn texto(valor: &Value, caminho: &str) -> Option<String> {
    let texto = match valor.pointer(caminho)? {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!texto.is_empty()).then_some(texto)
}

/// Monta o JSON do pedido, criando os objetos que faltam no caminho.
pub(super) fn montar(campos: &[(&str, &str)]) -> Result<String> {
    let invalido = || ViaError::entrada("Contrato", "caminho de campo do pedido inválido");
    let mut raiz = Map::new();
    for (caminho, valor) in campos {
        let mut partes: Vec<&str> = caminho
            .strip_prefix('/')
            .ok_or_else(invalido)?
            .split('/')
            .collect();
        let ultimo = partes
            .pop()
            .filter(|p| !p.is_empty())
            .ok_or_else(invalido)?;
        let mut objeto = &mut raiz;
        for parte in partes {
            objeto = objeto
                .entry(parte)
                .or_insert_with(|| Value::Object(Map::new()))
                .as_object_mut()
                .ok_or_else(invalido)?;
        }
        if objeto.insert(ultimo.into(), (*valor).into()).is_some() {
            return Err(invalido());
        }
    }
    Ok(Value::Object(raiz).to_string())
}

#[cfg(test)]
mod tests {
    use super::montar;

    #[test]
    fn campos_podem_ficar_na_raiz_ou_em_objetos() {
        assert_eq!(
            montar(&[
                ("/cabecalho/cnpj", "1"),
                ("/cabecalho/chave", "2"),
                ("/xml", "3")
            ])
            .unwrap(),
            r#"{"cabecalho":{"chave":"2","cnpj":"1"},"xml":"3"}"#
        );
    }

    #[test]
    fn caminhos_invalidos_ou_repetidos_sao_recusados() {
        for campos in [
            &[("cnpj", "1")][..],
            &[("", "1")],
            &[("/", "1")],
            &[("/a", "1"), ("/a", "2")],
            &[("/a", "1"), ("/a/b", "2")],
        ] {
            assert!(montar(campos).is_err(), "aceitou {campos:?}");
        }
    }
}
