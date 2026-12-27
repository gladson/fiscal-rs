use serde_json::{Map, Value};

use crate::error::{Notificacao, Result, ViaError};

/// Rotas e nomes de campos da API, todos em um só lugar.
///
/// **Pendente de confirmação no Swagger**, que exige certificado de cliente e
/// ainda não foi lido. [`Contrato::provisorio`] junta três tipos de informação:
///
/// | Origem | O que vem dela |
/// |--------|----------------|
/// | Anexo II v1.0 e v1.1, já substituídos | rotas `/nfsev`, `/cancelamento` e `/substituicao`; campos `notaFiscalViaXmlGZipBase64` e `eventoViaXmlGZipBase64` |
/// | Anexos V e VI v1.02, de **outras** APIs do mesmo sistema | prefixo `/recepcao`; `sucesso`, `dados`, `notificacoes`, `codigo` e `mensagem` |
/// | **Suposição** | campos `cnpj` e `chaveAcesso` na raiz do pedido; `dados.protocolo` na resposta |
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
    /// Lista de mensagens na resposta.
    pub resposta_notificacoes: String,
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
            pedido_cnpj: "/cnpj".into(),
            pedido_chave: "/chaveAcesso".into(),
            pedido_nota: "/notaFiscalViaXmlGZipBase64".into(),
            pedido_evento: "/eventoViaXmlGZipBase64".into(),
            resposta_sucesso: "/sucesso".into(),
            resposta_protocolo: "/dados/protocolo".into(),
            resposta_notificacoes: "/notificacoes".into(),
            notificacao_codigo: "/codigo".into(),
            notificacao_mensagem: "/mensagem".into(),
        }
    }

    pub(super) fn sucesso(&self, corpo: &Value) -> Option<bool> {
        corpo.pointer(&self.resposta_sucesso)?.as_bool()
    }

    pub(super) fn notificacoes(&self, corpo: &Value) -> Vec<Notificacao> {
        let lista = corpo.pointer(&self.resposta_notificacoes);
        lista
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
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
