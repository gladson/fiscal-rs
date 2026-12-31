//! Confere se o que o arquivo informou chegou ao XML do montador oficial.
//!
//! O montador calcula os totais e só emite os campos do CST escolhido. Sem esta
//! conferência, um valor do INI poderia sumir ou sair diferente sem aviso.

use fiscal_core::FiscalOffset;

use crate::IniError;
use crate::parser::{Chave, Secao, data_hora, data_iso, decimal, sem_mascara};

/// Um passo do caminho até o trecho do XML que corresponde à seção.
#[derive(Debug, Clone, Copy)]
pub(super) enum Passo {
    /// Primeira ocorrência da tag.
    Tag(&'static str),
    /// Ocorrência da tag pela posição, a partir de zero.
    Posicao(&'static str, usize),
    /// Item pelo `nItem`.
    Item(u32),
}

/// Seções a conferir, cada uma com o caminho no XML e as chaves dispensadas.
#[derive(Default)]
pub(super) struct Conferencia<'d> {
    escopos: Vec<Escopo<'d>>,
}

struct Escopo<'d> {
    secao: &'d Secao,
    caminho: Vec<Passo>,
    dispensadas: &'static [&'static str],
}

impl<'d> Conferencia<'d> {
    pub(super) fn incluir(&mut self, secao: &'d Secao, caminho: &[Passo]) {
        self.incluir_exceto(secao, caminho, &[]);
    }

    /// Inclui a seção, menos as chaves que não têm tag de mesmo conteúdo no XML.
    pub(super) fn incluir_exceto(
        &mut self,
        secao: &'d Secao,
        caminho: &[Passo],
        dispensadas: &'static [&'static str],
    ) {
        self.escopos.push(Escopo {
            secao,
            caminho: caminho.to_vec(),
            dispensadas,
        });
    }

    pub(super) fn conferir(&self, xml: &str) -> Result<(), IniError> {
        for escopo in &self.escopos {
            let folhas = localizar(xml, &escopo.caminho).map_or_else(Vec::new, folhas);
            for chave in escopo.secao.chaves() {
                let mut dispensadas = escopo.dispensadas.iter();
                if chave.valor().is_empty()
                    || dispensadas.any(|d| d.eq_ignore_ascii_case(chave.nome()))
                {
                    continue;
                }
                conferir_chave(escopo.secao, chave, &folhas)?;
            }
        }
        Ok(())
    }
}

fn conferir_chave(secao: &Secao, chave: &Chave, folhas: &[(&str, String)]) -> Result<(), IniError> {
    let tags: &[&str] = match chave.nome().to_ascii_lowercase().as_str() {
        "cnpjcpf" | "cpfcnpj" => &["CNPJ", "CPF"],
        "ufplaca" => &["UF"],
        _ => &[chave.nome()],
    };
    let mut gerados = folhas
        .iter()
        .filter(|(nome, _)| tags.iter().any(|t| t.eq_ignore_ascii_case(nome)))
        .map(|(_, texto)| texto.as_str())
        .peekable();
    let Some(primeiro) = gerados.peek().copied() else {
        if decimal(chave.valor(), 0, 10).as_deref() == Ok("0") {
            return Ok(());
        }
        let motivo = "o montador oficial não leva este campo ao XML nesta combinação de dados";
        return Err(secao.erro_na(chave, motivo));
    };
    if gerados.any(|texto| equivalente(chave.valor(), texto)) {
        return Ok(());
    }
    let motivo = format!("o montador oficial gera \"{primeiro}\" neste campo");
    Err(secao.erro_na(chave, motivo))
}

fn equivalente(informado: &str, gerado: &str) -> bool {
    let numero = |s: &str| decimal(s, 0, 20).ok();
    let instante = |s: &str| {
        let utc = data_hora(s, FiscalOffset::UTC).ok()?;
        Some(utc.with_offset(FiscalOffset::UTC).format_seconds())
    };
    let local =
        |s: &str| Some(data_hora(s, FiscalOffset::UTC).ok()?.format_seconds()[..19].to_owned());
    let com_fuso = |s: &str| {
        let hora = s.split_once([' ', 'T']).map_or("", |(_, h)| h);
        hora.contains(['+', '-', 'Z'])
    };
    informado.eq_ignore_ascii_case(gerado)
        || (numero(informado).is_some() && numero(informado) == numero(gerado))
        || data_iso(informado).is_ok_and(|d| d == gerado)
        || (com_fuso(informado) && instante(informado) == instante(gerado))
        || (!com_fuso(informado) && local(informado).is_some() && local(informado) == local(gerado))
        || sem_mascara(informado).eq_ignore_ascii_case(&sem_mascara(gerado))
        || matches!((informado, gerado), ("S" | "s", "1") | ("N" | "n", "0"))
}

fn localizar<'x>(xml: &'x str, caminho: &[Passo]) -> Option<&'x str> {
    caminho.iter().try_fold(xml, |trecho, passo| match *passo {
        Passo::Tag(tag) => elementos(trecho, tag).next().map(|(_, dentro)| dentro),
        Passo::Posicao(tag, n) => elementos(trecho, tag).nth(n).map(|(_, dentro)| dentro),
        Passo::Item(n) => {
            let atributo = format!("nItem=\"{n}\"");
            elementos(trecho, "det")
                .find(|(atributos, _)| atributos.trim() == atributo)
                .map(|(_, dentro)| dentro)
        }
    })
}

/// Atributos e conteúdo de cada `<tag>` do trecho. As tags procuradas não se aninham em si
/// mesmas no leiaute da NF-e.
fn elementos<'x>(xml: &'x str, tag: &str) -> impl Iterator<Item = (&'x str, &'x str)> {
    let abre = format!("<{tag}");
    let fecha = format!("</{tag}>");
    let mut resto = xml;
    std::iter::from_fn(move || {
        loop {
            let depois = &resto[resto.find(&abre)? + abre.len()..];
            if !depois.starts_with([' ', '>']) {
                resto = depois;
                continue;
            }
            let (atributos, conteudo) = depois.split_once('>')?;
            let (dentro, sobra) = conteudo.split_once(fecha.as_str())?;
            resto = sobra;
            return Some((atributos, dentro));
        }
    })
}

/// Nome e texto de cada elemento sem filhos.
fn folhas(xml: &str) -> Vec<(&str, String)> {
    let mut achadas = Vec::new();
    let mut resto = xml;
    while let Some((_, depois)) = resto.split_once('<') {
        let Some((abertura, conteudo)) = depois.split_once('>') else {
            break;
        };
        resto = conteudo;
        let nome = abertura.split(' ').next().unwrap_or(abertura);
        let Some((texto, fechamento)) = conteudo.split_once('<') else {
            break;
        };
        let fecha_o_mesmo = fechamento
            .strip_prefix('/')
            .and_then(|f| f.strip_prefix(nome))
            .is_some_and(|f| f.starts_with('>'));
        if fecha_o_mesmo {
            achadas.push((nome, sem_entidades(texto)));
        }
    }
    achadas
}

fn sem_entidades(texto: &str) -> String {
    texto
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Documento;

    const XML: &str = "<NFe><ide><dhEmi>2027-03-01T10:00:00-03:00</dhEmi><cUF>35</cUF></ide>\
        <det nItem=\"1\"><prod><xProd>A &amp; B</xProd></prod></det>\
        <det nItem=\"12\"><prod><vProd>10.00</vProd><CEP>01310100</CEP></prod></det></NFe>";

    fn conferir(ini: &str, caminho: &[Passo]) -> Result<(), String> {
        let doc = Documento::ler(ini).unwrap();
        let mut conferencia = Conferencia::default();
        conferencia.incluir(&doc.secoes()[0], caminho);
        conferencia.conferir(XML).map_err(|e| e.to_string())
    }

    #[test]
    fn aceita_formas_equivalentes() {
        conferir("[I]\ndhEmi=01/03/2027 10:00\ncUF=35", &[Passo::Tag("ide")]).unwrap();
        conferir("[I]\ndhEmi=2027-03-01T13:00:00Z", &[Passo::Tag("ide")]).unwrap();
        conferir("[P]\nxProd=A & B", &[Passo::Item(1), Passo::Tag("prod")]).unwrap();
        conferir(
            "[P]\nvProd=10\nCEP=01310-100\nvFrete=0,00",
            &[Passo::Item(12)],
        )
        .unwrap();
        conferir("[P]\nxProd=A & B", &[Passo::Posicao("det", 0)]).unwrap();
    }

    #[test]
    fn acusa_valor_diferente_ou_ausente() {
        assert_eq!(
            conferir("[P]\nvProd=11", &[Passo::Item(12)]).unwrap_err(),
            "[P].vProd (linha 2): o montador oficial gera \"10.00\" neste campo"
        );
        for ini in ["[P]\nvFrete=1,00", "[P]\nxProd=X"] {
            let erro = conferir(ini, &[Passo::Item(12)]).unwrap_err();
            assert!(erro.contains("não leva este campo"), "{erro}");
        }
        assert!(conferir("[I]\ndhEmi=01/03/2027 11:00", &[Passo::Tag("ide")]).is_err());
        assert!(conferir("[I]\ncUF=35", &[Passo::Tag("inexistente")]).is_err());
    }
}
