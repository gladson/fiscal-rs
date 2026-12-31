//! `tipos-da-nota.d.ts` tem os mesmos campos, tipos e obrigatoriedade que o `fiscalbr-core`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use fiscal_core::types::{InfPaaData, InvoiceBuildData, InvoiceXmlResult};
use fiscal_core::xml_parser::ParsedNFe;
use ts_rs::{Config, TS, TypeVisitor};

/// Declarações em uma linha só, sem comentário nem espaço: `Tipo` para `{a:string,b?:X[]}`.
type Tipos = BTreeMap<String, String>;

#[test]
fn tipos_do_npm_iguais_aos_do_rust() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let do_npm = ler_declaracoes(&fs::read_to_string(raiz.join("tipos-da-nota.d.ts")).unwrap());

    let mut opcionais = BTreeSet::new();
    campos_com_padrao(&raiz.join("../fiscal-core/src"), &mut opcionais);
    let mut do_rust = Coletor {
        cfg: Config::new().with_large_int("number"),
        opcionais,
        tipos: Tipos::new(),
    };
    do_rust.visit::<InvoiceBuildData>();
    do_rust.visit::<InvoiceXmlResult>();
    do_rust.visit::<InfPaaData>();
    do_rust.visit::<ParsedNFe>();

    for (nome, esperado) in &do_rust.tipos {
        let atual = do_npm.get(nome).map_or("falta o tipo", String::as_str);
        assert_eq!(atual, esperado, "corrija {nome} em tipos-da-nota.d.ts");
    }
    let nomes = |t: &Tipos| t.keys().cloned().collect::<Vec<_>>();
    assert_eq!(nomes(&do_npm), nomes(&do_rust.tipos), "sobra tipo");
}

struct Coletor {
    cfg: Config,
    /// `Struct.campo` com `serde(default)`, que pode faltar mesmo sem ser `Option`.
    opcionais: BTreeSet<String>,
    tipos: Tipos,
}

impl TypeVisitor for Coletor {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        // Só o que o usuário declara tem arquivo de saída; `String` e `Vec`, não.
        if T::output_path().is_some() {
            let nome = T::ident(&self.cfg);
            if self.tipos.contains_key(&nome) {
                return;
            }
            let decl = compactar(&T::decl(&self.cfg));
            let corpo = decl.split_once('=').unwrap().1.trim_end_matches(';');
            let corpo = self.com_opcionais(&nome, corpo);
            self.tipos.insert(nome, corpo);
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

impl Coletor {
    /// Troca `a:X|null` por `a?:X|null`. As uniões, como `ReferenceDoc`, ficam como estão.
    fn com_opcionais(&self, tipo: &str, corpo: &str) -> String {
        let interno = corpo.strip_prefix('{').and_then(|c| c.strip_suffix('}'));
        let Some(interno) = interno.filter(|c| !c.contains("}|{")) else {
            return corpo.into();
        };
        let campos = interno.split(',').map(|campo| {
            let (nome, valor) = campo.split_once(':').unwrap();
            let opcional =
                valor.ends_with("|null") || self.opcionais.contains(&format!("{tipo}.{nome}"));
            format!("{nome}{}:{valor}", if opcional { "?" } else { "" })
        });
        format!("{{{}}}", campos.collect::<Vec<_>>().join(","))
    }
}

fn ler_declaracoes(texto: &str) -> Tipos {
    let sem_comentarios = sem_comentarios(texto);
    let declaracoes = sem_comentarios.split("export ").skip(1);
    declaracoes
        .map(|d| {
            let (tipo, resto) = d.split_once(' ').unwrap();
            let fim = resto.find([' ', '=']).unwrap();
            let corpo = resto[fim..].trim_start_matches([' ', '=']);
            assert!(matches!(tipo, "interface" | "type"), "{tipo}");
            // No d.ts, o fim da linha separa os campos.
            let corpo = corpo
                .trim()
                .replace('\n', ",")
                .replace("{,", "{")
                .replace(",  |", "|");
            (resto[..fim].into(), compactar(&corpo))
        })
        .collect()
}

/// Tira comentários, espaços, aspas e vírgulas finais, e escreve `Array<X>` como `X[]`.
fn compactar(texto: &str) -> String {
    let mut s: String = sem_comentarios(texto)
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == '"' { '\'' } else { c })
        .collect();
    while s.contains("{,") || s.contains(",,") || s.contains(",}") {
        s = s.replace("{,", "{").replace(",,", ",").replace(",}", "}");
    }
    while let Some(i) = s.find("Array<") {
        let fim = i + s[i..].find('>').unwrap();
        s = format!("{}{}[]{}", &s[..i], &s[i + 6..fim], &s[fim + 1..]);
    }
    // O ts-rs põe aspas nas chaves das uniões.
    s = s.replace("':", ":").replace("{'", "{");
    s.trim_start_matches('|').into()
}

fn sem_comentarios(texto: &str) -> String {
    let mut saida = String::new();
    let mut resto = texto;
    while let Some((antes, depois)) = resto.split_once("/*") {
        saida += antes;
        resto = depois.split_once("*/").unwrap().1;
    }
    saida + resto
}

/// Procura `#[serde(default)]` no código, porque o ts-rs não informa esse atributo.
fn campos_com_padrao(pasta: &Path, achados: &mut BTreeSet<String>) {
    for entrada in fs::read_dir(pasta).unwrap() {
        let caminho = entrada.unwrap().path();
        if caminho.is_dir() {
            campos_com_padrao(&caminho, achados);
        } else if caminho.extension().is_some_and(|e| e == "rs") {
            let (mut tipo, mut padrao) = (String::new(), false);
            for linha in fs::read_to_string(&caminho).unwrap().lines() {
                let linha = linha.trim();
                if let Some(resto) = linha.strip_prefix("pub struct ") {
                    tipo = ate_simbolo(resto).into();
                    padrao = false;
                } else if linha.starts_with("#[serde(default") {
                    padrao = true;
                } else if let Some(campo) = linha.strip_prefix("pub ").filter(|_| padrao) {
                    achados.insert(format!("{tipo}.{}", camel(ate_simbolo(campo))));
                    padrao = false;
                }
            }
        }
    }
}

fn ate_simbolo(texto: &str) -> &str {
    let fim = texto.find(|c: char| !c.is_alphanumeric() && c != '_');
    &texto[..fim.unwrap_or(texto.len())]
}

fn camel(nome: &str) -> String {
    let mut partes = nome.split('_');
    let primeira = partes.next().unwrap().to_owned();
    partes.fold(primeira, |s, p| {
        s + &p[..1].to_uppercase() + p.get(1..).unwrap_or_default()
    })
}
