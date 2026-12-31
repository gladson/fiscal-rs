//! Árvore XML mínima, montada em streaming com `quick-xml`.
//!
//! Cada elemento guarda **todos** os filhos na ordem do documento. Assim um grupo que se repete
//! (`det`, `dup`, `detPag`...) é sempre uma lista, tenha ele uma ou várias ocorrências.

use quick_xml::Reader;
use quick_xml::events::{BytesRef, BytesStart, Event};

use crate::FiscalError;

/// Profundidade máxima aceita. Os leiautes fiscais não passam de 15 níveis.
const MAX_DEPTH: usize = 64;

/// Elemento de um documento XML, já sem o prefixo de namespace.
///
/// ```
/// use fiscal_core::xml_parser::XmlNode;
///
/// let raiz = XmlNode::parse("<n:a xmlns:n=\"urn:x\"><n:b id=\"1\">um &amp; dois</n:b></n:a>")?;
/// assert_eq!(raiz.name(), "a");
/// assert_eq!(raiz.value("b"), Some("um & dois"));
/// assert_eq!(raiz.child("b").and_then(|b| b.attr("id")), Some("1"));
/// # Ok::<(), fiscal_core::FiscalError>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XmlNode {
    name: String,
    attributes: Vec<(String, String)>,
    text: String,
    children: Vec<XmlNode>,
}

impl XmlNode {
    /// Lê um documento XML e devolve o elemento raiz.
    ///
    /// Aceita declaração XML, comentários, CDATA e prefixos de namespace. Recusa DTD: nenhum
    /// leiaute fiscal a usa, e ela abre caminho para entidades externas.
    ///
    /// # Errors
    ///
    /// Devolve [`FiscalError::XmlParsing`] se o XML for malformado, tiver DTD, entidade
    /// desconhecida, mais de um elemento raiz ou aninhamento excessivo.
    pub fn parse(xml: &str) -> Result<Self, FiscalError> {
        let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
        let mut open: Vec<Self> = Vec::new();
        let mut root: Option<Self> = None;
        loop {
            match reader.read_event().map_err(syntax)? {
                Event::Start(e) => {
                    if open.len() >= MAX_DEPTH {
                        return Err(error("aninhamento de elementos acima do limite"));
                    }
                    open.push(Self::from_start(&e)?);
                }
                Event::Empty(e) => attach(&mut open, &mut root, Self::from_start(&e)?)?,
                Event::End(_) => {
                    let node = open
                        .pop()
                        .ok_or_else(|| error("fechamento sem elemento aberto"))?;
                    attach(&mut open, &mut root, node.finish())?;
                }
                Event::Text(t) => append(&mut open, &t.xml10_content().map_err(syntax)?)?,
                Event::CData(t) => append(&mut open, &t.xml10_content().map_err(syntax)?)?,
                Event::GeneralRef(r) => append(&mut open, &resolve_ref(&r)?)?,
                Event::DocType(_) => return Err(error("DTD não é aceita em documento fiscal")),
                Event::Decl(_) | Event::Comment(_) | Event::PI(_) => {}
                Event::Eof => break,
            }
        }
        if let Some(node) = open.last() {
            return Err(error(&format!("elemento <{}> sem fechamento", node.name)));
        }
        root.ok_or_else(|| error("documento sem elemento raiz"))
    }

    fn from_start(start: &BytesStart<'_>) -> Result<Self, FiscalError> {
        let mut attributes = Vec::new();
        for attribute in start.attributes() {
            let attribute = attribute.map_err(syntax)?;
            let value = attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map_err(syntax)?;
            attributes.push((
                utf8(attribute.key.local_name().as_ref())?,
                value.into_owned(),
            ));
        }
        Ok(Self {
            name: utf8(start.local_name().as_ref())?,
            attributes,
            ..Self::default()
        })
    }

    /// Descarta a indentação de quem tem filhos: nos leiautes fiscais não há conteúdo misto.
    fn finish(mut self) -> Self {
        if !self.children.is_empty() {
            self.text.clear();
        }
        self
    }

    /// Nome do elemento, sem o prefixo de namespace.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Texto do elemento, com as entidades já resolvidas. Vazio em quem tem filhos.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Valor de um atributo, pelo nome sem prefixo.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// Todos os filhos, na ordem do documento.
    pub fn children(&self) -> &[Self] {
        &self.children
    }

    /// Primeiro filho com o nome dado.
    pub fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|c| c.name == name)
    }

    /// Filhos com o nome dado, na ordem do documento.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.children.iter().filter(move |c| c.name == name)
    }

    /// Elemento alcançado ao seguir o caminho de filhos.
    pub fn path(&self, names: &[&str]) -> Option<&Self> {
        names.iter().try_fold(self, |node, name| node.child(name))
    }

    /// Primeiro elemento com o nome dado, a começar por este, em profundidade.
    pub fn find(&self, name: &str) -> Option<&Self> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }

    /// Texto do primeiro filho com o nome dado.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.child(name).map(Self::text)
    }

    /// Texto do filho como `String`.
    pub fn string(&self, name: &str) -> Option<String> {
        self.value(name).map(str::to_owned)
    }

    /// Texto de um filho obrigatório.
    ///
    /// # Errors
    ///
    /// Devolve [`FiscalError::MissingRequiredField`] com `pai/filho` se o filho não existir.
    pub fn required(&self, name: &str) -> Result<String, FiscalError> {
        self.string(name).ok_or_else(|| self.missing(name))
    }

    /// Filho obrigatório.
    ///
    /// # Errors
    ///
    /// Devolve [`FiscalError::MissingRequiredField`] com `pai/filho` se o filho não existir.
    pub fn required_child(&self, name: &str) -> Result<&Self, FiscalError> {
        self.child(name).ok_or_else(|| self.missing(name))
    }

    /// Converte o texto de um filho, se ele existir.
    ///
    /// # Errors
    ///
    /// Devolve [`FiscalError::XmlParsing`] com `pai/filho` se o texto não couber no tipo.
    pub fn parse_value<T: std::str::FromStr>(&self, name: &str) -> Result<Option<T>, FiscalError> {
        self.value(name)
            .map(|v| v.trim().parse().map_err(|_| self.invalid(name, v)))
            .transpose()
    }

    pub(crate) fn missing(&self, name: &str) -> FiscalError {
        FiscalError::MissingRequiredField {
            field: format!("{}/{name}", self.name),
        }
    }

    pub(crate) fn invalid(&self, name: &str, value: &str) -> FiscalError {
        error(&format!("{}/{name}: valor inválido \"{value}\"", self.name))
    }
}

fn attach(
    open: &mut [XmlNode],
    root: &mut Option<XmlNode>,
    node: XmlNode,
) -> Result<(), FiscalError> {
    match open.last_mut() {
        Some(parent) => parent.children.push(node),
        None if root.is_none() => *root = Some(node),
        None => return Err(error("mais de um elemento raiz")),
    }
    Ok(())
}

fn append(open: &mut [XmlNode], text: &str) -> Result<(), FiscalError> {
    match open.last_mut() {
        Some(node) => node.text.push_str(text),
        None if text.trim().is_empty() => {}
        None => return Err(error("texto fora do elemento raiz")),
    }
    Ok(())
}

fn resolve_ref(reference: &BytesRef<'_>) -> Result<String, FiscalError> {
    if let Some(c) = reference.resolve_char_ref().map_err(syntax)? {
        return Ok(c.to_string());
    }
    let name = reference.decode().map_err(syntax)?;
    quick_xml::escape::resolve_predefined_entity(&name)
        .map(str::to_owned)
        .ok_or_else(|| error(&format!("entidade desconhecida &{name};")))
}

fn utf8(bytes: &[u8]) -> Result<String, FiscalError> {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(syntax)
}

fn syntax(e: impl std::fmt::Display) -> FiscalError {
    FiscalError::XmlParsing(e.to_string())
}

pub(crate) fn error(message: &str) -> FiscalError {
    FiscalError::XmlParsing(message.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grupo_repetido_e_grupo_unico_viram_lista() {
        let um = XmlNode::parse("<a><b>1</b></a>").unwrap();
        let tres = XmlNode::parse("<a><b>1</b><c/><b>2</b><b>3</b></a>").unwrap();
        assert_eq!(um.children_named("b").count(), 1);
        let textos: Vec<_> = tres.children_named("b").map(XmlNode::text).collect();
        assert_eq!(textos, ["1", "2", "3"]);
    }

    #[test]
    fn resolve_entidades_cdata_e_ignora_indentacao() {
        let xml = "\u{feff}<?xml version=\"1.0\"?>\n<!-- c -->\n<a x=\"1 &lt; 2\">\n  \
                   <b>&quot;A&quot; &amp; &#66;&#x43;</b><c><![CDATA[<x>]]></c>\n</a>\n";
        let raiz = XmlNode::parse(xml).unwrap();
        assert_eq!(raiz.attr("x"), Some("1 < 2"));
        assert_eq!(raiz.value("b"), Some("\"A\" & BC"));
        assert_eq!(raiz.value("c"), Some("<x>"));
        assert_eq!(raiz.text(), "");
    }

    #[test]
    fn recusa_dtd_entidade_externa_e_xml_malformado() {
        for xml in [
            "<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a>&x;</a>",
            "<a>&nbsp;</a>",
            "<a><b></a>",
            "<a>",
            "",
            "<a/><b/>",
            "<a/>resto",
        ] {
            let erro = XmlNode::parse(xml).unwrap_err();
            assert!(matches!(erro, FiscalError::XmlParsing(_)), "{xml}: {erro}");
        }
    }

    #[test]
    fn recusa_aninhamento_excessivo() {
        let xml = format!("{}{}", "<a>".repeat(200), "</a>".repeat(200));
        assert!(XmlNode::parse(&xml).is_err());
    }
}
