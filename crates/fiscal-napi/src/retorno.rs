//! Leitura dos dados que chegam do JavaScript e erros com propriedades, usados
//! pela NFS-e Nacional e pela NFS-e Via.

use napi::bindgen_prelude::{JsObjectValue, Object, ToNapiValue};
use napi::{JsError, JsValue, sys};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Erro que vira um `Error` do JavaScript com propriedades.
pub struct Falha {
    code: &'static str,
    message: String,
    propriedades: Vec<(&'static str, Value)>,
}

impl Falha {
    /// Erro com o tipo e o texto informados.
    pub fn nova(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            propriedades: Vec::new(),
        }
    }

    /// Dado com formato errado. `campo` fica vazio quando o problema é o objeto
    /// inteiro.
    pub fn entrada(campo: &str, motivo: impl std::fmt::Display) -> Self {
        const CODE: &str = "ENTRADA_INVALIDA";
        if campo.is_empty() {
            return Self::nova(CODE, format!("dados inválidos: {motivo}"));
        }
        Self::nova(CODE, format!("campo {campo} inválido: {motivo}")).com("campo", campo)
    }

    /// Acrescenta uma propriedade ao `Error`.
    pub fn com(mut self, nome: &'static str, valor: impl Into<Value>) -> Self {
        self.propriedades.push((nome, valor.into()));
        self
    }

    /// Mensagem textual da falha.
    pub fn mensagem(&self) -> &str {
        &self.message
    }

    /// Cria o `Error`. Só pode ser chamada na thread do JavaScript.
    pub(crate) fn para_js(self, env: sys::napi_env) -> napi::Error {
        let montar = || -> napi::Result<napi::Error> {
            let erro = napi::Error::new(self.code.to_owned(), self.message);
            // SAFETY: `env` é o da chamada em curso, na thread do JavaScript, e
            // `into_value` devolve um objeto dele.
            let mut objeto = unsafe {
                let valor = JsError::from(erro).into_value(env);
                Object::from_raw(env, valor)
            };
            for (nome, valor) in self.propriedades {
                objeto.set_named_property(nome, valor)?;
            }
            Ok(napi::Error::from(objeto.to_unknown()))
        };
        montar().unwrap_or_else(|e| e)
    }
}

/// Resultado de uma função exportada. Diferente de `napi::Result`, leva ao
/// JavaScript um erro com propriedades, inclusive nas funções assíncronas.
pub struct Retorno<T>(pub Result<T, Falha>);

impl<T: ToNapiValue> ToNapiValue for Retorno<T> {
    unsafe fn to_napi_value(env: sys::napi_env, valor: Self) -> napi::Result<sys::napi_value> {
        match valor.0 {
            // SAFETY: repassa o `env` recebido.
            Ok(v) => unsafe { T::to_napi_value(env, v) },
            Err(e) => Err(e.para_js(env)),
        }
    }
}

/// Lê um valor vindo do JavaScript. O erro diz em qual campo está o problema.
pub fn ler<T: DeserializeOwned>(nome: &str, valor: Value) -> Result<T, Falha> {
    serde_path_to_error::deserialize(valor).map_err(|e| {
        let campo = match e.path().to_string() {
            p if p == "." => nome.to_owned(),
            p => camel(&p),
        };
        Falha::entrada(&campo, e.into_inner())
    })
}

/// Passa pelo tipo `T`, do `index.d.ts`, e chega ao tipo `U`, do crate.
pub fn converter<T: DeserializeOwned + Serialize, U: DeserializeOwned>(
    valor: Value,
) -> Result<U, Falha> {
    let conferido: T = ler("", valor)?;
    ler("", para_json(conferido)?)
}

/// Passa um valor do Rust para JSON.
pub fn para_json(valor: impl Serialize) -> Result<Value, Falha> {
    serde_json::to_value(valor).map_err(|e| Falha::entrada("", e))
}

/// `v_bc_pis_cofins` vira `vBcPisCofins`.
pub fn camel(nome: &str) -> String {
    let mut maiuscula = false;
    let mut saida = String::with_capacity(nome.len());
    for c in nome.chars() {
        if c == '_' {
            maiuscula = true;
        } else if std::mem::take(&mut maiuscula) {
            saida.push(c.to_ascii_uppercase());
        } else {
            saida.push(c);
        }
    }
    saida
}
