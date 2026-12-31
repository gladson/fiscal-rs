//! Árvore XML com namespaces e C14N 1.0 inclusiva, sem comentários.
//!
//! O módulo `c14n` trabalha sobre o texto que esta biblioteca gera. Para conferir documentos de
//! outros emissores é preciso seguir a recomendação inteira: namespaces herdados, ordem dos
//! atributos pelo URI, entidades e quebras de linha.

use std::collections::BTreeMap;

use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use fiscal_core::FiscalError;

/// Profundidade máxima aceita, para o percurso recursivo não estourar a pilha.
const MAX_DEPTH: usize = 64;

/// Posição de um elemento em [`Document`].
pub(super) type ElementId = usize;

enum Node {
    Element(ElementId),
    Text(String),
    /// Instrução de processamento, sem os delimitadores.
    Instruction(String),
}

struct Element {
    /// Nome com o prefixo, como no documento.
    name: String,
    parent: Option<ElementId>,
    /// Declarações de namespace do próprio elemento: prefixo (vazio no padrão) e URI.
    namespaces: Vec<(String, String)>,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

/// Documento XML em memória. O elemento 0 é a raiz.
pub(super) struct Document {
    elements: Vec<Element>,
    /// Há instruções de processamento fora da raiz.
    pub(super) outer_instructions: bool,
}

fn error(e: impl std::fmt::Display) -> FiscalError {
    FiscalError::XmlParsing(e.to_string())
}

/// Separa o prefixo do nome local.
fn split_name(name: &str) -> (&str, &str) {
    name.split_once(':').unwrap_or(("", name))
}

impl Document {
    pub(super) fn parse(xml: &str) -> Result<Self, FiscalError> {
        let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
        let mut doc = Self {
            elements: Vec::new(),
            outer_instructions: false,
        };
        let mut open: Vec<ElementId> = Vec::new();
        loop {
            match reader.read_event().map_err(error)? {
                Event::Start(e) => {
                    if open.len() >= MAX_DEPTH {
                        return Err(error("aninhamento de elementos acima do limite"));
                    }
                    let id = doc.push_element(&e, open.last().copied())?;
                    open.push(id);
                }
                Event::Empty(e) => {
                    doc.push_element(&e, open.last().copied())?;
                }
                Event::End(_) => {
                    open.pop();
                }
                Event::Text(t) => {
                    doc.push_text(&open, &t.xml10_content().map_err(error)?)?;
                }
                Event::CData(t) => {
                    doc.push_text(&open, &t.xml10_content().map_err(error)?)?;
                }
                Event::GeneralRef(r) => {
                    let text = match r.resolve_char_ref().map_err(error)? {
                        Some(c) => c.to_string(),
                        None => {
                            let name = r.decode().map_err(error)?;
                            quick_xml::escape::resolve_predefined_entity(&name)
                                .ok_or_else(|| error(format!("entidade desconhecida &{name};")))?
                                .to_owned()
                        }
                    };
                    doc.push_text(&open, &text)?;
                }
                Event::PI(p) => {
                    let text = std::str::from_utf8(&p).map_err(error)?.to_owned();
                    match open.last() {
                        Some(&id) => doc.elements[id].children.push(Node::Instruction(text)),
                        None => doc.outer_instructions = true,
                    }
                }
                Event::DocType(_) => {
                    return Err(error("DTD não é aceita em documento fiscal"));
                }
                Event::Decl(_) | Event::Comment(_) => {}
                Event::Eof => break,
            }
        }
        if !open.is_empty() || doc.elements.is_empty() {
            return Err(error("documento XML incompleto"));
        }
        Ok(doc)
    }

    fn push_element(
        &mut self,
        start: &BytesStart<'_>,
        parent: Option<ElementId>,
    ) -> Result<ElementId, FiscalError> {
        let id = self.elements.len();
        if parent.is_none() && id > 0 {
            return Err(error("mais de um elemento raiz"));
        }
        let name = std::str::from_utf8(start.name().as_ref())
            .map_err(error)?
            .to_owned();
        let mut namespaces = Vec::new();
        let mut attributes = Vec::new();
        for attribute in start.attributes() {
            let attribute = attribute.map_err(error)?;
            let key = std::str::from_utf8(attribute.key.as_ref()).map_err(error)?;
            let value = attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .map_err(error)?
                .into_owned();
            match key.strip_prefix("xmlns") {
                Some("") => namespaces.push((String::new(), value)),
                Some(rest) if rest.starts_with(':') => {
                    namespaces.push((rest[1..].to_owned(), value));
                }
                _ => attributes.push((key.to_owned(), value)),
            }
        }
        self.elements.push(Element {
            name,
            parent,
            namespaces,
            attributes,
            children: Vec::new(),
        });
        if let Some(parent) = parent {
            self.elements[parent].children.push(Node::Element(id));
        }
        let scope = self.scope(id);
        let element = &self.elements[id];
        let used = std::iter::once(&element.name)
            .chain(element.attributes.iter().map(|(k, _)| k))
            .map(|n| split_name(n).0);
        for prefix in used {
            if !prefix.is_empty() && prefix != "xml" && !scope.contains_key(prefix) {
                return Err(error(format!(
                    "prefixo de namespace não declarado: {prefix}"
                )));
            }
        }
        Ok(id)
    }

    fn push_text(&mut self, open: &[ElementId], text: &str) -> Result<(), FiscalError> {
        match open.last() {
            Some(&id) => match self.elements[id].children.last_mut() {
                Some(Node::Text(previous)) => previous.push_str(text),
                _ => self.elements[id].children.push(Node::Text(text.to_owned())),
            },
            None if text.trim().is_empty() => {}
            None => return Err(error("texto fora do elemento raiz")),
        }
        Ok(())
    }

    pub(super) fn ids(&self) -> std::ops::Range<ElementId> {
        0..self.elements.len()
    }

    pub(super) fn parent(&self, id: ElementId) -> Option<ElementId> {
        self.elements[id].parent
    }

    /// Nome sem o prefixo.
    pub(super) fn local_name(&self, id: ElementId) -> &str {
        split_name(&self.elements[id].name).1
    }

    /// Texto direto do elemento.
    pub(super) fn text(&self, id: ElementId) -> String {
        let texts = self.elements[id].children.iter().filter_map(|c| match c {
            Node::Text(t) => Some(t.as_str()),
            _ => None,
        });
        texts.collect()
    }

    pub(super) fn attribute(&self, id: ElementId, name: &str) -> Option<&str> {
        let attributes = &self.elements[id].attributes;
        let found = attributes.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    /// O elemento tem algum atributo identificador (`Id`, `id`, `ID` ou `xml:id`) com o valor.
    pub(super) fn has_id(&self, id: ElementId, value: &str) -> bool {
        let mut attributes = self.elements[id].attributes.iter();
        attributes.any(|(key, v)| split_name(key).1.eq_ignore_ascii_case("id") && v == value)
    }

    pub(super) fn children(&self, id: ElementId) -> impl Iterator<Item = ElementId> {
        self.elements[id].children.iter().filter_map(|c| match c {
            Node::Element(child) => Some(*child),
            _ => None,
        })
    }

    /// `ancestor` é o próprio elemento ou o contém.
    pub(super) fn contains(&self, ancestor: ElementId, id: ElementId) -> bool {
        std::iter::successors(Some(id), |&e| self.parent(e)).any(|e| e == ancestor)
    }

    /// Namespaces em vigor no elemento.
    fn scope(&self, id: ElementId) -> BTreeMap<&str, &str> {
        let mut chain: Vec<_> = std::iter::successors(Some(id), |&e| self.parent(e)).collect();
        chain.reverse();
        let mut scope = BTreeMap::new();
        for element in chain {
            for (prefix, uri) in &self.elements[element].namespaces {
                scope.insert(prefix.as_str(), uri.as_str());
            }
        }
        scope
    }

    /// URI do namespace do elemento.
    pub(super) fn namespace(&self, id: ElementId) -> &str {
        let (prefix, _) = split_name(&self.elements[id].name);
        self.scope(id).get(prefix).copied().unwrap_or("")
    }

    /// Forma canônica do elemento e do seu conteúdo, sem o elemento `skip`.
    pub(super) fn canonicalize(&self, id: ElementId, skip: Option<ElementId>) -> String {
        let mut out = String::new();
        let mut scope = self.scope(id);
        scope.retain(|prefix, uri| *prefix != "xml" && !uri.is_empty());
        let declared: Vec<_> = scope.iter().map(|(p, u)| (*p, *u)).collect();
        // O elemento de topo herda também os atributos `xml:*` dos ancestrais.
        let mut inherited: Vec<(&str, &str)> = Vec::new();
        for ancestor in std::iter::successors(self.parent(id), |&e| self.parent(e)) {
            for (key, value) in &self.elements[ancestor].attributes {
                let known =
                    self.attribute(id, key).is_some() || inherited.iter().any(|(k, _)| k == key);
                if key.starts_with("xml:") && !known {
                    inherited.push((key, value));
                }
            }
        }
        self.write(id, skip, &scope, &declared, &inherited, &mut out);
        out
    }

    fn write<'a>(
        &'a self,
        id: ElementId,
        skip: Option<ElementId>,
        scope: &BTreeMap<&'a str, &'a str>,
        declared: &[(&str, &str)],
        inherited: &[(&'a str, &'a str)],
        out: &mut String,
    ) {
        let element = &self.elements[id];
        out.push('<');
        out.push_str(&element.name);
        for (prefix, uri) in declared {
            out.push_str(if prefix.is_empty() {
                " xmlns"
            } else {
                " xmlns:"
            });
            out.push_str(prefix);
            write_value(uri, out);
        }
        let own = element.attributes.iter();
        let mut attributes: Vec<(&str, &str)> = own
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .chain(inherited.iter().copied())
            .collect();
        attributes.sort_by_key(|(key, _)| {
            let (prefix, local) = split_name(key);
            let uri = match prefix {
                "" => "",
                "xml" => "http://www.w3.org/XML/1998/namespace",
                _ => scope.get(prefix).copied().unwrap_or(""),
            };
            (uri, local)
        });
        for (key, value) in attributes {
            out.push(' ');
            out.push_str(key);
            write_value(value, out);
        }
        out.push('>');
        for child in &element.children {
            match child {
                Node::Text(text) => write_text(text, out),
                Node::Instruction(text) => {
                    out.push_str("<?");
                    out.push_str(text);
                    out.push_str("?>");
                }
                Node::Element(child) if Some(*child) == skip => {}
                Node::Element(child) => {
                    let mut inner = scope.clone();
                    let mut declared = Vec::new();
                    for (prefix, uri) in &self.elements[*child].namespaces {
                        let (prefix, uri) = (prefix.as_str(), uri.as_str());
                        let current = inner.get(prefix).copied().unwrap_or("");
                        if prefix != "xml" && current != uri {
                            declared.push((prefix, uri));
                            inner.insert(prefix, uri);
                        }
                    }
                    declared.sort_unstable();
                    self.write(*child, skip, &inner, &declared, &[], out);
                }
            }
        }
        out.push_str("</");
        out.push_str(&element.name);
        out.push('>');
    }
}

/// Escreve um nó de texto na forma canônica.
pub(super) fn write_text(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            _ => out.push(c),
        }
    }
}

/// Escreve `="valor"` de um atributo na forma canônica.
pub(super) fn write_value(value: &str, out: &mut String) {
    out.push_str("=\"");
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            _ => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canonico(xml: &str) -> String {
        Document::parse(xml).unwrap().canonicalize(0, None)
    }

    /// Exemplos 3.1 a 3.5 da recomendação C14N 1.0, no que se aplica a um documento sem DTD.
    #[test]
    fn segue_os_exemplos_da_recomendacao() {
        assert_eq!(
            canonico("<?xml version=\"1.0\"?>\n<!-- c --><doc>Hello, world!<!-- c --></doc>"),
            "<doc>Hello, world!</doc>"
        );
        assert_eq!(
            canonico("<doc>\n   <clean>   </clean>\n   <dirty>   A   B   </dirty>\n</doc>"),
            "<doc>\n   <clean>   </clean>\n   <dirty>   A   B   </dirty>\n</doc>"
        );
        let xml = concat!(
            "<doc>\n",
            "   <e1   />\n",
            "   <e3   name = \"elem3\"   id=\"elem3\"   />\n",
            "   <e5 a:attr=\"out\" b:attr=\"sorted\" attr2=\"all\" attr=\"I'm\"\n",
            "      xmlns:b=\"http://www.ietf.org\"\n",
            "      xmlns:a=\"http://www.w3.org\"\n",
            "      xmlns=\"http://example.org\"/>\n",
            "   <e6 xmlns=\"\" xmlns:a=\"http://www.w3.org\">\n",
            "      <e7 xmlns=\"http://www.ietf.org\">\n",
            "         <e8 xmlns=\"\" xmlns:a=\"http://www.w3.org\"/>\n",
            "      </e7>\n",
            "   </e6>\n",
            "</doc>",
        );
        let esperado = concat!(
            "<doc>\n",
            "   <e1></e1>\n",
            "   <e3 id=\"elem3\" name=\"elem3\"></e3>\n",
            "   <e5 xmlns=\"http://example.org\" xmlns:a=\"http://www.w3.org\" ",
            "xmlns:b=\"http://www.ietf.org\" attr=\"I'm\" attr2=\"all\" b:attr=\"sorted\" ",
            "a:attr=\"out\"></e5>\n",
            "   <e6 xmlns:a=\"http://www.w3.org\">\n",
            "      <e7 xmlns=\"http://www.ietf.org\">\n",
            "         <e8 xmlns=\"\"></e8>\n",
            "      </e7>\n",
            "   </e6>\n",
            "</doc>",
        );
        assert_eq!(canonico(xml), esperado);
        let xml = "<doc><text>First line&#x0d;&#10;Second line</text><value>&#x32;</value>\
                   <compute><![CDATA[value>\"0\" && value<\"10\" ?\"valid\":\"error\"]]></compute>\
                   <norm attr=' &apos;   &#x20;&#13;&#xa;&#9;   &apos; '/></doc>";
        let esperado = "<doc><text>First line&#xD;\nSecond line</text><value>2</value>\
                        <compute>value&gt;\"0\" &amp;&amp; value&lt;\"10\" ?\"valid\":\"error\"\
                        </compute><norm attr=\" '    &#xD;&#xA;&#x9;   ' \"></norm></doc>";
        assert_eq!(canonico(xml), esperado);
    }

    #[test]
    fn elemento_interno_herda_namespaces_e_atributos_xml() {
        let doc = Document::parse(
            "<a xmlns=\"urn:a\" xmlns:x=\"urn:x\" xml:lang=\"pt\"><b Id=\"1\"><x:c/></b><d/></a>",
        )
        .unwrap();
        let b = doc.children(0).next().unwrap();
        assert_eq!(
            doc.canonicalize(b, None),
            "<b xmlns=\"urn:a\" xmlns:x=\"urn:x\" Id=\"1\" xml:lang=\"pt\"><x:c></x:c></b>"
        );
        let c = doc.children(b).next().unwrap();
        assert_eq!(doc.namespace(c), "urn:x");
        assert!(
            doc.canonicalize(0, Some(b))
                .ends_with("xml:lang=\"pt\"><d></d></a>")
        );
    }

    #[test]
    fn recusa_dtd_prefixo_sem_declaracao_e_xml_incompleto() {
        for xml in [
            "<!DOCTYPE a><a/>",
            "<x:a/>",
            "<a>",
            "<a/><b/>",
            "",
            "<a b='1' b='2'/>",
        ] {
            assert!(Document::parse(xml).is_err(), "{xml}");
        }
    }
}
