//! Erro estruturado da leitura de arquivos INI fiscais.

use std::fmt;

/// Falha ao ler ou converter um arquivo INI fiscal.
///
/// Aponta a seção, a chave e a linha que causaram o problema, para que o sistema de
/// origem possa corrigir o arquivo sem procurar.
///
/// ```
/// let erro = fiscal_ini::IniError::da_chave("Produto003", "vProd", 84, "valor decimal inválido");
/// assert_eq!(
///     erro.to_string(),
///     "[Produto003].vProd (linha 84): valor decimal inválido"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct IniError {
    /// Nome da seção, como está no arquivo. Vazio quando o problema é anterior à
    /// primeira seção.
    pub secao: String,
    /// Nome da chave, quando o problema é de uma chave.
    pub chave: Option<String>,
    /// Linha do arquivo, a partir de 1. Zero quando nada no arquivo corresponde ao
    /// problema, como na falta de uma seção obrigatória.
    pub linha: usize,
    /// O que está errado.
    pub motivo: String,
}

impl IniError {
    /// Erro de uma chave.
    pub fn da_chave(
        secao: impl Into<String>,
        chave: impl Into<String>,
        linha: usize,
        motivo: impl Into<String>,
    ) -> Self {
        Self {
            secao: secao.into(),
            chave: Some(chave.into()),
            linha,
            motivo: motivo.into(),
        }
    }

    /// Erro de uma seção inteira.
    pub fn da_secao(secao: impl Into<String>, linha: usize, motivo: impl Into<String>) -> Self {
        Self {
            secao: secao.into(),
            chave: None,
            linha,
            motivo: motivo.into(),
        }
    }
}

impl fmt::Display for IniError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.secao.is_empty() {
            write!(f, "[{}]", self.secao)?;
        }
        if let Some(chave) = &self.chave {
            if self.secao.is_empty() {
                f.write_str(chave)?;
            } else {
                write!(f, ".{chave}")?;
            }
        }
        if self.linha > 0 {
            if !self.secao.is_empty() || self.chave.is_some() {
                f.write_str(" ")?;
            }
            write!(f, "(linha {})", self.linha)?;
        }
        if self.linha > 0 || self.chave.is_some() || !self.secao.is_empty() {
            f.write_str(": ")?;
        }
        f.write_str(&self.motivo)
    }
}

impl std::error::Error for IniError {}

#[cfg(test)]
mod tests {
    use super::IniError;

    #[test]
    fn formata_conforme_o_que_se_sabe_do_erro() {
        let casos = [
            (
                IniError::da_chave("Produto003", "vProd", 84, "valor decimal inválido"),
                "[Produto003].vProd (linha 84): valor decimal inválido",
            ),
            (
                IniError::da_secao("Emitente", 0, "seção obrigatória ausente"),
                "[Emitente]: seção obrigatória ausente",
            ),
            (
                IniError::da_secao("", 2, "chave fora de seção"),
                "(linha 2): chave fora de seção",
            ),
        ];
        for (erro, esperado) in casos {
            assert_eq!(erro.to_string(), esperado);
        }
    }
}
