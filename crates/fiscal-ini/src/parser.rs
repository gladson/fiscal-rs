//! Leitor de INI próprio, com número de linha e controle do que foi lido.
//!
//! Regras do formato:
//!
//! - UTF-8, com ou sem BOM, com fim de linha CRLF ou LF;
//! - comentário é a linha que começa com `;` ou `#`. No meio de um valor esses
//!   caracteres fazem parte do valor (`xLgr=Rua A; fundos`);
//! - só o primeiro `=` separa a chave do valor;
//! - aspas duplas em volta do valor são opcionais e preservam espaços nas pontas;
//! - nomes de seção e de chave não diferenciam maiúsculas de minúsculas;
//! - chave sem valor equivale a chave não informada;
//! - seção ou chave repetida é erro, porque uma das duas seria descartada.
//!
//! Todo acesso marca a seção e a chave como lidas. [`Documento::conferir_uso`] acusa o
//! que sobrou: nada do arquivo é ignorado em silêncio.
//!
//! ```
//! use fiscal_ini::parser::Documento;
//!
//! let doc = Documento::ler("[Produto001]\nvProd=100,50\n")?;
//! let produto = doc.exige_secao("Produto001")?;
//! assert_eq!(produto.exige_centavos("vProd")?.0, 10050);
//! doc.conferir_uso()?;
//! # Ok::<(), fiscal_ini::IniError>(())
//! ```

use std::cell::Cell;
use std::str::FromStr;

use fiscal_core::newtypes::{Cents, Rate, Rate4};
use fiscal_core::{FiscalDate, FiscalDateTime, FiscalOffset};

use crate::IniError;

/// Uma linha `chave=valor`.
#[derive(Debug, Clone)]
pub struct Chave {
    nome: String,
    valor: String,
    linha: usize,
    lida: Cell<bool>,
}

impl Chave {
    /// Nome como está no arquivo.
    pub fn nome(&self) -> &str {
        &self.nome
    }

    /// Valor sem as aspas externas.
    pub fn valor(&self) -> &str {
        &self.valor
    }

    /// Linha do arquivo, a partir de 1.
    pub fn linha(&self) -> usize {
        self.linha
    }
}

/// Uma seção `[Nome]` e suas chaves, na ordem do arquivo.
#[derive(Debug, Clone)]
pub struct Secao {
    nome: String,
    linha: usize,
    chaves: Vec<Chave>,
    lida: Cell<bool>,
}

/// Arquivo INI lido, com as seções na ordem do arquivo.
#[derive(Debug, Clone)]
pub struct Documento {
    secoes: Vec<Secao>,
}

impl Documento {
    /// Lê o texto do arquivo.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] para linha sem `=`, chave antes da primeira seção, cabeçalho
    /// de seção malformado, aspas sem fechamento e seção ou chave repetida.
    pub fn ler(texto: &str) -> Result<Self, IniError> {
        let texto = texto.strip_prefix('\u{feff}').unwrap_or(texto);
        let mut secoes: Vec<Secao> = Vec::new();
        for (indice, bruta) in texto.lines().enumerate() {
            let numero = indice + 1;
            let linha = bruta.trim();
            if linha.is_empty() || linha.starts_with([';', '#']) {
                continue;
            }
            if let Some(resto) = linha.strip_prefix('[') {
                let nome = nome_da_secao(resto, numero)?;
                if let Some(outra) = secoes.iter().find(|s| s.nome.eq_ignore_ascii_case(nome)) {
                    let motivo = format!("seção repetida (já aparece na linha {})", outra.linha);
                    return Err(IniError::da_secao(nome, numero, motivo));
                }
                secoes.push(Secao {
                    nome: nome.to_owned(),
                    linha: numero,
                    chaves: Vec::new(),
                    lida: Cell::new(false),
                });
                continue;
            }
            let atual = secoes.last_mut();
            let secao = atual.as_ref().map_or("", |s| s.nome.as_str());
            let Some((nome, valor)) = linha.split_once('=') else {
                let motivo = "linha sem \"=\": esperava chave=valor";
                return Err(IniError::da_secao(secao, numero, motivo));
            };
            let nome = nome.trim();
            if nome.is_empty() {
                return Err(IniError::da_secao(secao, numero, "chave sem nome"));
            }
            let Some(atual) = atual else {
                let motivo = "chave antes da primeira seção";
                return Err(IniError::da_chave("", nome, numero, motivo));
            };
            if let Some(outra) = atual.procurar(nome) {
                let motivo = format!("chave repetida (já aparece na linha {})", outra.linha);
                return Err(IniError::da_chave(&atual.nome, nome, numero, motivo));
            }
            let valor = sem_aspas(valor.trim())
                .map_err(|motivo| IniError::da_chave(&atual.nome, nome, numero, motivo))?;
            atual.chaves.push(Chave {
                nome: nome.to_owned(),
                valor: valor.to_owned(),
                linha: numero,
                lida: Cell::new(false),
            });
        }
        Ok(Self { secoes })
    }

    /// Seções na ordem do arquivo.
    pub fn secoes(&self) -> &[Secao] {
        &self.secoes
    }

    /// Procura uma seção pelo nome e a marca como lida.
    pub fn secao(&self, nome: &str) -> Option<&Secao> {
        let achada = self
            .secoes
            .iter()
            .find(|s| s.nome.eq_ignore_ascii_case(nome))?;
        achada.lida.set(true);
        Some(achada)
    }

    /// Procura uma seção que não pode faltar.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se a seção não estiver no arquivo.
    pub fn exige_secao(&self, nome: &str) -> Result<&Secao, IniError> {
        self.secao(nome)
            .ok_or_else(|| IniError::da_secao(nome, 0, "seção obrigatória ausente"))
    }

    /// Seções `prefixo` + índices dos pais (três dígitos cada) + índice próprio (de um a
    /// quatro dígitos), na ordem do arquivo.
    ///
    /// `indexadas("Produto", &[])` acha `[Produto001]`, e `indexadas("DI", &[1])` acha
    /// `[DI001001]`.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se dois nomes levarem ao mesmo índice, como `[pag1]` e
    /// `[pag001]`.
    pub fn indexadas(&self, prefixo: &str, pais: &[u32]) -> Result<Vec<(u32, &Secao)>, IniError> {
        let inicio = nome_indexado(prefixo, pais);
        let mut achadas: Vec<(u32, &Secao)> = Vec::new();
        for secao in &self.secoes {
            let Some(indice) = indice_final(&secao.nome, &inicio) else {
                continue;
            };
            if let Some((_, outra)) = achadas.iter().find(|(i, _)| *i == indice) {
                let motivo = format!("mesmo índice de [{}] (linha {})", outra.nome, outra.linha);
                return Err(IniError::da_secao(&secao.nome, secao.linha, motivo));
            }
            secao.lida.set(true);
            achadas.push((indice, secao));
        }
        Ok(achadas)
    }

    /// A seção de um índice só, como `[ICMS001]` do produto 1.
    ///
    /// # Errors
    ///
    /// Os mesmos de [`Documento::indexadas`].
    pub fn do_indice(&self, prefixo: &str, indices: &[u32]) -> Result<Option<&Secao>, IniError> {
        let Some((ultimo, pais)) = indices.split_last() else {
            return Ok(self.secao(prefixo));
        };
        let inicio = nome_indexado(prefixo, pais);
        let mut achada: Option<&Secao> = None;
        for secao in &self.secoes {
            if indice_final(&secao.nome, &inicio) != Some(*ultimo) {
                continue;
            }
            if let Some(outra) = achada {
                let motivo = format!("mesmo índice de [{}] (linha {})", outra.nome, outra.linha);
                return Err(IniError::da_secao(&secao.nome, secao.linha, motivo));
            }
            secao.lida.set(true);
            achada = Some(secao);
        }
        Ok(achada)
    }

    /// Acusa a primeira seção ou chave com valor que nenhum mapeador leu.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] apontando o que não foi reconhecido.
    pub fn conferir_uso(&self) -> Result<(), IniError> {
        for secao in &self.secoes {
            let sobra = secao
                .chaves
                .iter()
                .find(|c| !c.valor.is_empty() && (!secao.lida.get() || !c.lida.get()));
            let Some(chave) = sobra else { continue };
            if !secao.lida.get() {
                let motivo = "seção não reconhecida, ou sem a seção principal a que pertence";
                return Err(IniError::da_secao(&secao.nome, secao.linha, motivo));
            }
            let motivo = "chave não reconhecida ou sem suporte nesta seção";
            return Err(secao.erro_na(chave, motivo));
        }
        Ok(())
    }
}

impl Secao {
    /// Nome como está no arquivo.
    pub fn nome(&self) -> &str {
        &self.nome
    }

    /// Linha do cabeçalho, a partir de 1.
    pub fn linha(&self) -> usize {
        self.linha
    }

    /// Chaves na ordem do arquivo, sem marcar como lidas.
    pub fn chaves(&self) -> &[Chave] {
        &self.chaves
    }

    /// Se nenhuma chave tem valor.
    pub fn vazia(&self) -> bool {
        self.chaves.iter().all(|c| c.valor.is_empty())
    }

    fn procurar(&self, nome: &str) -> Option<&Chave> {
        self.chaves
            .iter()
            .find(|c| c.nome.eq_ignore_ascii_case(nome))
    }

    /// Procura uma chave com valor e a marca como lida.
    pub fn chave(&self, nome: &str) -> Option<&Chave> {
        let chave = self.procurar(nome)?;
        chave.lida.set(true);
        (!chave.valor.is_empty()).then_some(chave)
    }

    /// Erro que aponta para a seção.
    pub fn erro(&self, motivo: impl Into<String>) -> IniError {
        IniError::da_secao(&self.nome, self.linha, motivo)
    }

    /// Erro que aponta para uma chave já localizada.
    pub fn erro_na(&self, chave: &Chave, motivo: impl Into<String>) -> IniError {
        IniError::da_chave(&self.nome, &chave.nome, chave.linha, motivo)
    }

    /// Erro que aponta para uma chave pelo nome. Se ela não estiver no arquivo, a linha é
    /// a do cabeçalho da seção.
    pub fn erro_em(&self, nome: &str, motivo: impl Into<String>) -> IniError {
        match self.procurar(nome) {
            Some(chave) => self.erro_na(chave, motivo),
            None => IniError::da_chave(&self.nome, nome, self.linha, motivo),
        }
    }

    /// Lê uma chave e converte o valor. A chave vazia ou ausente vira `None`.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] com o motivo dado por `converter`.
    pub fn ler<T, M: Into<String>>(
        &self,
        nome: &str,
        converter: impl FnOnce(&str) -> Result<T, M>,
    ) -> Result<Option<T>, IniError> {
        self.chave(nome)
            .map(|c| converter(&c.valor).map_err(|motivo| self.erro_na(c, motivo)))
            .transpose()
    }

    /// Transforma a falta de uma chave em erro.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] quando `valor` é `None`.
    pub fn exigir<T>(&self, nome: &str, valor: Option<T>) -> Result<T, IniError> {
        valor.ok_or_else(|| self.erro_em(nome, "chave obrigatória ausente ou vazia"))
    }

    /// Texto livre.
    pub fn texto(&self, nome: &str) -> Option<String> {
        self.chave(nome).map(|c| c.valor.clone())
    }

    /// Texto livre obrigatório.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se a chave faltar.
    pub fn exige_texto(&self, nome: &str) -> Result<String, IniError> {
        self.exigir(nome, self.texto(nome))
    }

    /// Código que precisa ser um dos aceitos.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se o valor não estiver em `aceitos`.
    pub fn codigo(&self, nome: &str, aceitos: &[&str]) -> Result<Option<String>, IniError> {
        self.ler(nome, |v| {
            if aceitos.contains(&v) {
                Ok(v.to_owned())
            } else {
                Err(format!("valor \"{v}\" fora de {}", aceitos.join(", ")))
            }
        })
    }

    /// Identificador sem a pontuação de máscara (CEP, telefone, placa, inscrição).
    pub fn compacto(&self, nome: &str) -> Option<String> {
        self.chave(nome).map(|c| sem_mascara(&c.valor))
    }

    /// CPF ou CNPJ, inclusive o CNPJ alfanumérico, sem máscara.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se não tiver a forma de um CPF ou de um CNPJ.
    pub fn cpf_cnpj(&self, nome: &str) -> Result<Option<String>, IniError> {
        self.ler(nome, |v| {
            let doc = sem_mascara(v).to_ascii_uppercase();
            if eh_cpf(&doc) || eh_cnpj(&doc) {
                Ok(doc)
            } else {
                Err("CPF ou CNPJ inválido")
            }
        })
    }

    /// CNPJ sem máscara.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se não tiver a forma de um CNPJ.
    pub fn cnpj(&self, nome: &str) -> Result<Option<String>, IniError> {
        self.ler(nome, |v| {
            let doc = sem_mascara(v).to_ascii_uppercase();
            if eh_cnpj(&doc) {
                Ok(doc)
            } else {
                Err("CNPJ inválido")
            }
        })
    }

    /// CPF sem máscara.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se não tiver a forma de um CPF.
    pub fn cpf(&self, nome: &str) -> Result<Option<String>, IniError> {
        self.ler(nome, |v| {
            let doc = sem_mascara(v);
            if eh_cpf(&doc) {
                Ok(doc)
            } else {
                Err("CPF inválido")
            }
        })
    }

    /// Chave de acesso de 44 posições, com ou sem espaços.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se não tiver 44 posições alfanuméricas.
    pub fn chave_acesso(&self, nome: &str) -> Result<Option<String>, IniError> {
        self.ler(nome, |v| {
            let chave = sem_mascara(v).to_ascii_uppercase();
            if chave.len() == 44 && chave.bytes().all(|b| b.is_ascii_alphanumeric()) {
                Ok(chave)
            } else {
                Err("chave de acesso deve ter 44 posições")
            }
        })
    }

    /// Número inteiro do tipo pedido.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se o valor não couber em `T`.
    pub fn inteiro<T: FromStr>(&self, nome: &str) -> Result<Option<T>, IniError> {
        self.ler(nome, |v| {
            if v.bytes().all(|b| b.is_ascii_digit()) {
                v.parse().map_err(|_| "número inteiro fora da faixa")
            } else {
                Err("número inteiro inválido")
            }
        })
    }

    /// `0`/`1`, também aceitos como `N`/`S`.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] para outro valor.
    pub fn logico(&self, nome: &str) -> Result<Option<bool>, IniError> {
        self.ler(nome, |v| match v {
            "0" | "N" | "n" => Ok(false),
            "1" | "S" | "s" => Ok(true),
            _ => Err("valor deve ser 0 ou 1"),
        })
    }

    /// Valor monetário em centavos.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se o decimal for inválido ou tiver fração de centavo.
    pub fn centavos(&self, nome: &str) -> Result<Option<Cents>, IniError> {
        self.ler(nome, |v| escalado(sem_sinal(v)?, 2).map(Cents))
    }

    /// Valor monetário que o leiaute não aceita zerado: zero vira `None`.
    ///
    /// # Errors
    ///
    /// Os de [`Secao::centavos`].
    pub fn centavos_nao_zero(&self, nome: &str) -> Result<Option<Cents>, IniError> {
        Ok(self.centavos(nome)?.filter(|v| v.0 != 0))
    }

    /// Valor monetário obrigatório.
    ///
    /// # Errors
    ///
    /// Os de [`Secao::centavos`] e a falta da chave.
    pub fn exige_centavos(&self, nome: &str) -> Result<Cents, IniError> {
        self.exigir(nome, self.centavos(nome)?)
    }

    /// Percentual com até duas casas.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se o decimal for inválido ou passar de duas casas.
    pub fn taxa(&self, nome: &str) -> Result<Option<Rate>, IniError> {
        self.ler(nome, |v| escalado(sem_sinal(v)?, 2).map(Rate))
    }

    /// Percentual que o leiaute não aceita zerado: zero vira `None`.
    ///
    /// # Errors
    ///
    /// Os de [`Secao::taxa`].
    pub fn taxa_nao_zero(&self, nome: &str) -> Result<Option<Rate>, IniError> {
        Ok(self.taxa(nome)?.filter(|v| v.0 != 0))
    }

    /// Percentual com até quatro casas.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se o decimal for inválido ou passar de quatro casas.
    pub fn taxa4(&self, nome: &str) -> Result<Option<Rate4>, IniError> {
        self.ler(nome, |v| escalado(sem_sinal(v)?, 4).map(Rate4))
    }

    /// Inteiro escalado: `casas = 4` transforma `1,5` em `15000`.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se o decimal for inválido ou passar das casas pedidas.
    pub fn escalado(&self, nome: &str, casas: usize) -> Result<Option<i64>, IniError> {
        self.ler(nome, |v| escalado(sem_sinal(v)?, casas))
    }

    /// Texto decimal canônico: ponto como separador, sem zeros à esquerda e com pelo
    /// menos `minimo` casas.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se o decimal for inválido ou passar de `maximo` casas.
    pub fn decimal(
        &self,
        nome: &str,
        minimo: usize,
        maximo: usize,
    ) -> Result<Option<String>, IniError> {
        self.ler(nome, |v| decimal(sem_sinal(v)?, minimo, maximo))
    }

    /// Texto decimal obrigatório.
    ///
    /// # Errors
    ///
    /// Os de [`Secao::decimal`] e a falta da chave.
    pub fn exige_decimal(
        &self,
        nome: &str,
        minimo: usize,
        maximo: usize,
    ) -> Result<String, IniError> {
        self.exigir(nome, self.decimal(nome, minimo, maximo)?)
    }

    /// Quantidade para os tipos públicos que já usam `f64`.
    ///
    /// Não há conta em ponto flutuante: o decimal é validado como texto e a conversão só é
    /// aceita se, impressa com `casas` casas, devolver o mesmo decimal.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se o decimal for inválido, passar das casas ou perder precisão.
    pub fn quantidade(&self, nome: &str, casas: usize) -> Result<Option<f64>, IniError> {
        self.ler(nome, |v| {
            let exato = decimal(sem_sinal(v)?, casas, casas)?;
            let valor: f64 = exato.parse().map_err(|_| DECIMAL_INVALIDO.to_owned())?;
            if format!("{valor:.casas$}") == exato {
                Ok(valor)
            } else {
                Err("número com mais dígitos do que o tipo comporta sem perda".to_owned())
            }
        })
    }

    /// Data `DD/MM/AAAA` ou `AAAA-MM-DD`, devolvida como `AAAA-MM-DD`.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se a data não existir.
    pub fn data(&self, nome: &str) -> Result<Option<String>, IniError> {
        self.ler(nome, data_iso)
    }

    /// Data obrigatória.
    ///
    /// # Errors
    ///
    /// Os de [`Secao::data`] e a falta da chave.
    pub fn exige_data(&self, nome: &str) -> Result<String, IniError> {
        self.exigir(nome, self.data(nome)?)
    }

    /// Data e hora. Sem fuso no valor, vale o fuso `padrao`.
    ///
    /// # Errors
    ///
    /// Devolve [`IniError`] se faltar a hora ou se a data ou a hora não existirem.
    pub fn data_hora(
        &self,
        nome: &str,
        padrao: FiscalOffset,
    ) -> Result<Option<FiscalDateTime>, IniError> {
        self.ler(nome, |v| data_hora(v, padrao))
    }

    /// Data e hora obrigatórias.
    ///
    /// # Errors
    ///
    /// Os de [`Secao::data_hora`] e a falta da chave.
    pub fn exige_data_hora(
        &self,
        nome: &str,
        padrao: FiscalOffset,
    ) -> Result<FiscalDateTime, IniError> {
        self.exigir(nome, self.data_hora(nome, padrao)?)
    }
}

const DECIMAL_INVALIDO: &str = "valor decimal inválido";

fn nome_da_secao(resto: &str, linha: usize) -> Result<&str, IniError> {
    let Some((nome, depois)) = resto.split_once(']') else {
        return Err(IniError::da_secao(resto, linha, "seção sem \"]\""));
    };
    let (nome, depois) = (nome.trim(), depois.trim());
    if nome.is_empty() {
        return Err(IniError::da_secao("", linha, "seção sem nome"));
    }
    if !depois.is_empty() && !depois.starts_with([';', '#']) {
        return Err(IniError::da_secao(nome, linha, "texto depois de \"]\""));
    }
    Ok(nome)
}

fn sem_aspas(valor: &str) -> Result<&str, &'static str> {
    let Some(resto) = valor.strip_prefix('"') else {
        return Ok(valor);
    };
    if let Some(interno) = resto.strip_suffix('"') {
        return Ok(interno);
    }
    // `"valor" ; comentário`
    if let Some((interno, depois)) = resto.rsplit_once('"')
        && depois.trim_start().starts_with([';', '#'])
    {
        return Ok(interno);
    }
    Err("aspas sem fechamento")
}

fn nome_indexado(prefixo: &str, pais: &[u32]) -> String {
    pais.iter()
        .fold(prefixo.to_owned(), |nome, i| format!("{nome}{i:03}"))
}

fn indice_final(nome: &str, inicio: &str) -> Option<u32> {
    let cabeca = nome.get(..inicio.len())?;
    let digitos = &nome[inicio.len()..];
    if !cabeca.eq_ignore_ascii_case(inicio)
        || !(1..=4).contains(&digitos.len())
        || !digitos.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    digitos.parse().ok()
}

/// Tira espaços e a pontuação de máscara de um identificador.
pub fn sem_mascara(valor: &str) -> String {
    valor
        .chars()
        .filter(|c| !matches!(c, '.' | '-' | '/' | '(' | ')') && !c.is_whitespace())
        .collect()
}

/// Se o texto tem a forma de um CPF sem máscara.
pub fn eh_cpf(doc: &str) -> bool {
    doc.len() == 11 && doc.bytes().all(|b| b.is_ascii_digit())
}

/// Se o texto tem a forma de um CNPJ sem máscara, numérico ou alfanumérico.
pub fn eh_cnpj(doc: &str) -> bool {
    let b = doc.as_bytes();
    b.len() == 14
        && b[..12]
            .iter()
            .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
        && b[12..].iter().all(u8::is_ascii_digit)
}

/// Nenhum leiaute atendido tem valor, taxa ou quantidade negativa.
fn sem_sinal(valor: &str) -> Result<&str, String> {
    if valor.starts_with('-') {
        Err("valor negativo não é aceito".to_owned())
    } else {
        Ok(valor)
    }
}

/// Decimal separado em sinal, parte inteira e fração, tudo como texto.
struct Decimal<'a> {
    negativo: bool,
    inteiro: &'a str,
    fracao: &'a str,
}

fn separar(valor: &str) -> Result<Decimal<'_>, String> {
    let (negativo, corpo) = match valor.strip_prefix('-') {
        Some(resto) => (true, resto),
        None => (false, valor),
    };
    if corpo.matches([',', '.']).count() > 1 {
        return Err(format!(
            "{DECIMAL_INVALIDO}: use um só separador, sem milhar"
        ));
    }
    let (inteiro, fracao) = match corpo.split_once([',', '.']) {
        Some((_, "")) => return Err(DECIMAL_INVALIDO.to_owned()),
        Some(partes) => partes,
        None => (corpo, ""),
    };
    let digitos = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if inteiro.is_empty() || !digitos(inteiro) || !digitos(fracao) {
        return Err(DECIMAL_INVALIDO.to_owned());
    }
    Ok(Decimal {
        negativo,
        inteiro: match inteiro.trim_start_matches('0') {
            "" => "0",
            resto => resto,
        },
        fracao: fracao.trim_end_matches('0'),
    })
}

/// Converte um decimal com vírgula ou ponto em inteiro escalado, sem ponto flutuante e
/// sem arredondar.
///
/// ```
/// use fiscal_ini::parser::escalado;
///
/// assert_eq!(escalado("100,50", 2), Ok(10050));
/// assert_eq!(escalado("100.5", 2), Ok(10050));
/// assert!(escalado("0,005", 2).is_err());
/// ```
///
/// # Errors
///
/// Devolve o motivo quando o texto não é um decimal, tem mais casas do que `casas` ou não
/// cabe em `i64`.
pub fn escalado(valor: &str, casas: usize) -> Result<i64, String> {
    let d = separar(valor)?;
    if d.fracao.len() > casas {
        return Err(format!("{DECIMAL_INVALIDO}: no máximo {casas} casas"));
    }
    let sinal = if d.negativo { "-" } else { "" };
    format!("{sinal}{}{:0<casas$}", d.inteiro, d.fracao)
        .parse()
        .map_err(|_| "valor decimal fora da faixa".to_owned())
}

/// Reescreve um decimal com ponto e entre `minimo` e `maximo` casas, sem arredondar.
///
/// ```
/// use fiscal_ini::parser::decimal;
///
/// assert_eq!(decimal("0017,5", 2, 4), Ok("17.50".to_owned()));
/// assert!(decimal("1,23456", 2, 4).is_err());
/// ```
///
/// # Errors
///
/// Devolve o motivo quando o texto não é um decimal ou tem mais casas do que `maximo`.
pub fn decimal(valor: &str, minimo: usize, maximo: usize) -> Result<String, String> {
    let d = separar(valor)?;
    if d.fracao.len() > maximo {
        return Err(format!("{DECIMAL_INVALIDO}: no máximo {maximo} casas"));
    }
    let zero = d.inteiro == "0" && d.fracao.is_empty();
    let sinal = if d.negativo && !zero { "-" } else { "" };
    let fracao = format!("{:0<minimo$}", d.fracao);
    let ponto = if fracao.is_empty() { "" } else { "." };
    Ok(format!("{sinal}{}{ponto}{fracao}", d.inteiro))
}

fn numero(texto: &str, tamanho: usize) -> Option<i16> {
    (texto.len() == tamanho && texto.bytes().all(|b| b.is_ascii_digit()))
        .then(|| texto.parse().ok())
        .flatten()
}

fn data_civil(valor: &str) -> Option<FiscalDate> {
    let (ano, mes, dia) = if valor.contains('/') {
        let mut partes = valor.split('/');
        let (d, m, a) = (partes.next()?, partes.next()?, partes.next()?);
        if partes.next().is_some() {
            return None;
        }
        (a, m, d)
    } else {
        let mut partes = valor.split('-');
        let (a, m, d) = (partes.next()?, partes.next()?, partes.next()?);
        if partes.next().is_some() {
            return None;
        }
        (a, m, d)
    };
    let menor = |s| numero(s, 2).and_then(|n| i8::try_from(n).ok());
    FiscalDate::new(numero(ano, 4)?, menor(mes)?, menor(dia)?).ok()
}

/// Converte `DD/MM/AAAA` ou `AAAA-MM-DD` em `AAAA-MM-DD`.
///
/// ```
/// assert_eq!(
///     fiscal_ini::parser::data_iso("31/01/2027"),
///     Ok("2027-01-31".to_owned())
/// );
/// assert!(fiscal_ini::parser::data_iso("31/02/2027").is_err());
/// ```
///
/// # Errors
///
/// Devolve o motivo quando o texto não é uma data do calendário.
pub fn data_iso(valor: &str) -> Result<String, String> {
    data_civil(valor)
        .map(|d| d.to_string())
        .ok_or_else(|| "data inválida: use DD/MM/AAAA ou AAAA-MM-DD".to_owned())
}

/// Converte `DD/MM/AAAA HH:MM[:SS]` ou `AAAA-MM-DDTHH:MM[:SS]`, com fuso opcional no fim.
///
/// # Errors
///
/// Devolve o motivo quando falta a hora ou quando a data, a hora ou o fuso são inválidos.
pub fn data_hora(valor: &str, padrao: FiscalOffset) -> Result<FiscalDateTime, String> {
    let invalida = || "data e hora inválidas: use DD/MM/AAAA HH:MM:SS".to_owned();
    let (data, resto) = valor.split_once([' ', 'T']).ok_or_else(invalida)?;
    let resto = resto.trim();
    let (hora, fuso) = if let Some(hora) = resto.strip_suffix('Z') {
        (hora, FiscalOffset::UTC)
    } else if let Some(corte) = resto.find(['+', '-']) {
        let fuso = resto[corte..].parse().map_err(|_| invalida())?;
        (resto[..corte].trim_end(), fuso)
    } else {
        (resto, padrao)
    };
    let mut partes = hora.split(':');
    let mut parte = |falta: Option<&'static str>, limite: i16| {
        partes
            .next()
            .or(falta)
            .and_then(|s| numero(s, 2))
            .filter(|n| *n < limite)
            .and_then(|n| i8::try_from(n).ok())
            .ok_or_else(invalida)
    };
    let (h, m, s) = (parte(None, 24)?, parte(None, 60)?, parte(Some("00"), 60)?);
    if partes.next().is_some() {
        return Err(invalida());
    }
    let data = data_civil(data).ok_or_else(invalida)?;
    FiscalDateTime::from_local(data, h, m, s, 0, fuso).map_err(|_| invalida())
}

/// Fuso oficial da UF, usado quando o arquivo traz data e hora sem fuso.
pub fn fuso_da_uf(uf: &str) -> FiscalOffset {
    let horas = match uf {
        "AC" => 5,
        "AM" | "RO" | "RR" | "MT" | "MS" => 4,
        _ => 3,
    };
    FiscalOffset::west(horas).expect("fuso fixo válido")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn erro(texto: &str) -> String {
        Documento::ler(texto).unwrap_err().to_string()
    }

    #[test]
    fn le_bom_crlf_comentarios_aspas_e_igual_no_valor() {
        let texto = "\u{feff}; topo\r\n# outro\r\n[ Geral ] ; nota\r\n\r\n Nome = \"  A;B  \" \r\nurl=a=b=c\r\nrua=Rua A; fundos #2\r\ncom=\"x\" ; nota\r\nvazia=\r\n";
        let doc = Documento::ler(texto).unwrap();
        let geral = doc.exige_secao("GERAL").unwrap();
        assert_eq!((geral.nome(), geral.linha()), ("Geral", 3));
        assert_eq!(geral.texto("NOME").as_deref(), Some("  A;B  "));
        assert_eq!(geral.texto("url").as_deref(), Some("a=b=c"));
        assert_eq!(geral.texto("Rua").as_deref(), Some("Rua A; fundos #2"));
        assert_eq!(geral.texto("com").as_deref(), Some("x"));
        assert_eq!(geral.texto("vazia"), None);
        doc.conferir_uso().unwrap();
        assert!(Documento::ler("").unwrap().secoes().is_empty());
    }

    #[test]
    fn acusa_sintaxe_com_a_linha() {
        let casos = [
            ("a=1", "a (linha 1): chave antes da primeira seção"),
            (
                "[A]\nsolta",
                "[A] (linha 2): linha sem \"=\": esperava chave=valor",
            ),
            ("[A]\n=1", "[A] (linha 2): chave sem nome"),
            ("\n[A", "[A] (linha 2): seção sem \"]\""),
            ("[]", "(linha 1): seção sem nome"),
            ("[A] x", "[A] (linha 1): texto depois de \"]\""),
            ("[A]\nx=\"1", "[A].x (linha 2): aspas sem fechamento"),
            (
                "[A]\nx=1\nX=2",
                "[A].X (linha 3): chave repetida (já aparece na linha 2)",
            ),
            (
                "[A]\n[a]",
                "[a] (linha 2): seção repetida (já aparece na linha 1)",
            ),
        ];
        for (texto, esperado) in casos {
            assert_eq!(erro(texto), esperado, "{texto:?}");
        }
    }

    #[test]
    fn indices_seguem_a_ordem_do_arquivo() {
        let doc = Documento::ler(
            "[Produto002]\n[PRODUTO001]\n[Produto990]\n[ProdutoX01]\n[DI001002]\n[DI001001]\n[DI002001]\n",
        )
        .unwrap();
        let indices = |prefixo, pais: &[u32]| -> Vec<u32> {
            let achadas = doc.indexadas(prefixo, pais).unwrap();
            achadas.into_iter().map(|(i, _)| i).collect()
        };
        assert_eq!(indices("produto", &[]), [2, 1, 990]);
        assert_eq!(indices("DI", &[1]), [2, 1]);
        assert_eq!(indices("DI", &[2]), [1]);
        assert!(doc.do_indice("DI", &[1, 2]).unwrap().is_some());
        assert!(doc.do_indice("DI", &[1, 3]).unwrap().is_none());

        let repetido = Documento::ler("[pag1]\n[pag001]").unwrap();
        assert_eq!(
            repetido.indexadas("pag", &[]).unwrap_err().to_string(),
            "[pag001] (linha 2): mesmo índice de [pag1] (linha 1)"
        );
        assert!(repetido.do_indice("pag", &[1]).is_err());
    }

    #[test]
    fn acusa_o_que_ninguem_leu() {
        let doc = Documento::ler("[A]\nx=1\nvazia=\ny=2\n[Vazia]\n[B]\nz=3").unwrap();
        assert_eq!(
            doc.conferir_uso().unwrap_err().to_string(),
            "[A] (linha 1): seção não reconhecida, ou sem a seção principal a que pertence"
        );
        let a = doc.secao("a").unwrap();
        a.texto("x");
        let sobra = doc.conferir_uso().unwrap_err();
        assert_eq!((sobra.chave.as_deref(), sobra.linha), (Some("y"), 4));
        a.texto("Y");
        assert_eq!(doc.conferir_uso().unwrap_err().secao, "B");
        doc.secao("b").unwrap().texto("z");
        doc.conferir_uso().unwrap();
    }

    #[test]
    fn decimais_sao_exatos() {
        for (texto, casas, esperado) in [
            ("100,50", 2, 10050),
            ("100.50", 2, 10050),
            ("0", 2, 0),
            ("7", 4, 70000),
            ("-1,5", 2, -150),
            ("0,2900", 2, 29),
            ("92233720368547758,07", 2, i64::MAX),
        ] {
            assert_eq!(escalado(texto, casas), Ok(esperado), "{texto}");
        }
        for texto in [
            "", "-", ",5", "5,", "1.234,56", "1e3", " 1", "1 ", "+1", "R$1", "0,005", "٣",
        ] {
            assert!(escalado(texto, 2).is_err(), "{texto}");
        }
        assert!(escalado("92233720368547758,08", 2).is_err());

        for (texto, esperado) in [
            ("0018", "18.00"),
            ("0,125", "0.125"),
            ("1,50000", "1.50"),
            ("-0", "0.00"),
            ("-2,5", "-2.50"),
        ] {
            assert_eq!(decimal(texto, 2, 4).as_deref(), Ok(esperado), "{texto}");
        }
        assert_eq!(decimal("10,0", 0, 0).as_deref(), Ok("10"));
    }

    #[test]
    fn converte_pelos_acessos_da_secao() {
        let doc = Documento::ler(
            "[A]\nvalor=1,5\ntaxa=17\ntaxa4=1,6500\nquant=0,1234\ngrande=99999999999999999\nint=12\nneg=-1\nsim=S\nnao=0\ndoc=12.ABC.345/01DE-35\ncpf=123.456.789-09\ncep=01310-100\nruim=x",
        )
        .unwrap();
        let a = doc.secao("A").unwrap();
        assert_eq!(a.centavos("valor").unwrap(), Some(Cents(150)));
        assert_eq!(a.taxa("taxa").unwrap(), Some(Rate(1700)));
        assert_eq!(a.taxa4("taxa4").unwrap(), Some(Rate4(16500)));
        assert_eq!(a.quantidade("quant", 4).unwrap(), Some(0.1234));
        assert!(a.quantidade("grande", 4).is_err());
        assert_eq!(a.inteiro::<u8>("int").unwrap(), Some(12));
        assert!(a.inteiro::<i64>("neg").is_err());
        assert!(a.centavos("neg").is_err());
        assert_eq!(a.centavos("nao").unwrap(), Some(Cents(0)));
        assert_eq!(a.centavos_nao_zero("nao").unwrap(), None);
        assert_eq!(a.taxa_nao_zero("nao").unwrap(), None);
        assert!(a.decimal("neg", 2, 2).is_err());
        assert_eq!(a.logico("sim").unwrap(), Some(true));
        assert_eq!(a.logico("nao").unwrap(), Some(false));
        assert_eq!(a.cpf_cnpj("doc").unwrap().unwrap(), "12ABC34501DE35");
        assert_eq!(a.cpf("cpf").unwrap().unwrap(), "12345678909");
        assert!(a.cnpj("cpf").is_err());
        assert_eq!(a.compacto("cep").as_deref(), Some("01310100"));
        assert!(a.codigo("int", &["1", "2"]).is_err());
        assert_eq!(
            a.centavos("ruim").unwrap_err().to_string(),
            "[A].ruim (linha 14): valor decimal inválido"
        );
        let falta = a.exige_centavos("faltante").unwrap_err();
        assert_eq!((falta.linha, falta.chave.as_deref()), (1, Some("faltante")));
    }

    #[test]
    fn datas_e_fusos() {
        let sp = fuso_da_uf("SP");
        for (texto, esperado) in [
            ("05/03/2027 08:09", "2027-03-05T08:09:00-03:00"),
            ("05/03/2027 08:09:10", "2027-03-05T08:09:10-03:00"),
            ("2027-03-05T08:09:10-04:00", "2027-03-05T08:09:10-04:00"),
            ("05/03/2027 08:09:10 -05:00", "2027-03-05T08:09:10-05:00"),
        ] {
            assert_eq!(
                data_hora(texto, sp).unwrap().format_seconds(),
                esperado,
                "{texto}"
            );
        }
        assert_eq!(
            data_hora("05/03/2027 08:09", fuso_da_uf("AC"))
                .unwrap()
                .format_seconds(),
            "2027-03-05T08:09:00-05:00"
        );
        for texto in [
            "05/03/2027",
            "05/03/2027 25:00",
            "05/03/2027 10",
            "05/03/2027 10:60",
            "05/03/2027 10:00:00:00",
            "30/02/2027 10:00",
            "05/03/27 10:00",
        ] {
            assert!(data_hora(texto, sp).is_err(), "{texto}");
        }
        assert_eq!(data_iso("29/02/2028").unwrap(), "2028-02-29");
        for texto in ["29/02/2027", "1/1/2027", "2027-1-1", "01/01/2027/1", "x"] {
            assert!(data_iso(texto).is_err(), "{texto}");
        }
    }
}
