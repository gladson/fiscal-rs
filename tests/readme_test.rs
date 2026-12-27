//! O exemplo Rust do README do repositório deve ser o mesmo do README do crate,
//! que é compilado e executado como doctest (ver `src/lib.rs`). O README da raiz
//! não entra no pacote publicado, por isso não pode ser um doctest dele.

/// Conteúdo do primeiro bloco de código Rust executável de um README.
fn first_rust_example(readme: &str) -> &str {
    let (_, rest) = readme.split_once("```rust\n").expect("bloco rust");
    let (code, _) = rest.split_once("```").expect("fim do bloco rust");
    code
}

#[test]
fn repository_readme_uses_the_doctested_example() {
    pretty_assertions::assert_eq!(
        first_rust_example(include_str!("../README.md")),
        first_rust_example(include_str!("../README.crate.md")),
    );
}
