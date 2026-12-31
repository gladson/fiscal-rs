//! Schemas da NF-e e da NFC-e 4.00: nota, lote, inutilização, eventos e distribuição de DF-e.

use crate::XsdSchema;

type Files = &'static [(&'static str, &'static [u8])];

macro_rules! arquivo {
    ($dir:literal, $nome:literal) => {
        (
            $nome,
            include_bytes!(concat!("../../schemas/", $dir, "/", $nome)) as &[u8],
        )
    };
}

/// Declara a função pública de um schema e o `static` que guarda a sua compilação.
macro_rules! schema {
    ($(#[$doc:meta])* $nome:ident, $id:literal, $arquivos:ident, $raiz:literal) => {
        $(#[$doc])*
        pub fn $nome() -> &'static XsdSchema {
            static SCHEMA: XsdSchema = XsdSchema::new($id, $arquivos, $raiz);
            &SCHEMA
        }
    };
}

static NFE: Files = &[
    arquivo!("nfe_pl010", "enviNFe_v4.00.xsd"),
    arquivo!("nfe_pl010", "nfe_v4.00.xsd"),
    arquivo!("nfe_pl010", "procNFe_v4.00.xsd"),
    arquivo!("nfe_pl010", "inutNFe_v4.00.xsd"),
    arquivo!("nfe_pl010", "procInutNFe_v4.00.xsd"),
    arquivo!("nfe_pl010", "leiauteNFe_v4.00.xsd"),
    arquivo!("nfe_pl010", "leiauteInutNFe_v4.00.xsd"),
    arquivo!("nfe_pl010", "tiposBasico_v4.00.xsd"),
    arquivo!("nfe_pl010", "DFeTiposBasicos_v1.00.xsd"),
    arquivo!("nfe_pl010", "xmldsig-core-schema_v1.01.xsd"),
];

static EVENTO: Files = &[
    arquivo!("nfe_evento_100", "envEvento_v1.00.xsd"),
    arquivo!("nfe_evento_100", "procEventoNFe_v1.00.xsd"),
    arquivo!("nfe_evento_100", "leiauteEvento_v1.00.xsd"),
    arquivo!("nfe_evento_100", "tiposBasico_v1.03.xsd"),
    arquivo!("nfe_evento_100", "xmldsig-core-schema_v1.01.xsd"),
];

static DIST_DFE: Files = &[
    arquivo!("nfe_dist_dfe_101", "distDFeInt_v1.01.xsd"),
    arquivo!("nfe_dist_dfe_101", "retDistDFeInt_v1.01.xsd"),
    arquivo!("nfe_dist_dfe_101", "tiposDistDFe_v1.01.xsd"),
];

schema!(
    /// Lote de NF-e e NFC-e 4.00 (PL_010), com raiz `<enviNFe>`.
    nfe_lote,
    "nfe_400",
    NFE,
    "enviNFe_v4.00.xsd"
);
schema!(
    /// NF-e ou NFC-e 4.00 assinada (PL_010), com raiz `<NFe>`.
    nfe,
    "nfe_400_nfe",
    NFE,
    "nfe_v4.00.xsd"
);
schema!(
    /// NF-e ou NFC-e com o protocolo de autorização (PL_010), com raiz `<nfeProc>`.
    nfe_proc,
    "nfe_400_proc",
    NFE,
    "procNFe_v4.00.xsd"
);
schema!(
    /// Pedido de inutilização de numeração 4.00, com raiz `<inutNFe>`.
    nfe_inutilizacao,
    "nfe_400_inut",
    NFE,
    "inutNFe_v4.00.xsd"
);
schema!(
    /// Inutilização homologada 4.00, com raiz `<ProcInutNFe>`.
    nfe_proc_inutilizacao,
    "nfe_400_proc_inut",
    NFE,
    "procInutNFe_v4.00.xsd"
);
schema!(
    /// Lote de eventos 1.00, com raiz `<envEvento>`.
    ///
    /// O leiaute genérico aceita qualquer conteúdo em `<detEvento>`. Para conferir os campos de
    /// um tipo de evento, use [`nfe_det_evento`].
    nfe_evento,
    "nfe_evento_100",
    EVENTO,
    "envEvento_v1.00.xsd"
);
schema!(
    /// Evento 1.00 com a resposta da SEFAZ, com raiz `<procEventoNFe>`.
    nfe_proc_evento,
    "nfe_evento_100_proc",
    EVENTO,
    "procEventoNFe_v1.00.xsd"
);
schema!(
    /// Pedido de distribuição de DF-e 1.01, com raiz `<distDFeInt>`.
    nfe_dist_dfe,
    "nfe_dist_dfe_101",
    DIST_DFE,
    "distDFeInt_v1.01.xsd"
);
schema!(
    /// Resposta da distribuição de DF-e 1.01, com raiz `<retDistDFeInt>`.
    nfe_ret_dist_dfe,
    "nfe_dist_dfe_101_ret",
    DIST_DFE,
    "retDistDFeInt_v1.01.xsd"
);

macro_rules! det_eventos {
    ($($tipo:literal,)*) => {
        /// Tipos de evento aceitos por [`nfe_det_evento`].
        pub static NFE_DET_EVENTOS: &[&str] = &[$($tipo),*];

        /// Schema do `<detEvento>` de um tipo de evento, como `110111` (cancelamento).
        ///
        /// A raiz do documento a validar é o próprio `<detEvento>`, com o namespace da NF-e.
        /// Devolve `None` para um tipo sem schema embutido.
        pub fn nfe_det_evento(tp_evento: &str) -> Option<&'static XsdSchema> {
            match tp_evento {
                $($tipo => {
                    static FILES: Files = &[
                        arquivo!("nfe_evento_100", "tiposBasico_v1.03.xsd"),
                        (
                            concat!("e", $tipo, "_v1.00.xsd"),
                            include_bytes!(concat!(
                                "../../schemas/nfe_evento_100/e",
                                $tipo,
                                "_v1.00.xsd"
                            )),
                        ),
                    ];
                    static SCHEMA: XsdSchema = XsdSchema::new(
                        concat!("nfe_det_evento_", $tipo),
                        FILES,
                        concat!("e", $tipo, "_v1.00.xsd"),
                    );
                    Some(&SCHEMA)
                })*
                _ => None,
            }
        }
    };
}

det_eventos! {
    "110001",
    "110111",
    "112110",
    "112120",
    "112130",
    "112140",
    "112150",
    "211110",
    "211122",
    "211124",
    "211128",
    "211130",
    "211134",
    "211140",
    "211150",
    "212110",
    "212120",
    "412120",
    "412130",
    "412150",
    "412154",
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um documento vazio só prova que o schema compila: o erro é do conteúdo, não do schema.
    fn compila(nome: &str, schema: &XsdSchema) {
        let erros = schema.validate("<vazio/>").unwrap_err().join("\n");
        assert!(erros.contains("'vazio'"), "{nome}: {erros}");
    }

    #[test]
    fn todos_os_schemas_compilam() {
        compila("nfe_lote", nfe_lote());
        compila("nfe", nfe());
        compila("nfe_proc", nfe_proc());
        compila("nfe_inutilizacao", nfe_inutilizacao());
        compila("nfe_proc_inutilizacao", nfe_proc_inutilizacao());
        compila("nfe_evento", nfe_evento());
        compila("nfe_proc_evento", nfe_proc_evento());
        compila("nfe_dist_dfe", nfe_dist_dfe());
        compila("nfe_ret_dist_dfe", nfe_ret_dist_dfe());
        for tipo in NFE_DET_EVENTOS {
            compila(tipo, nfe_det_evento(tipo).unwrap());
        }
        assert!(nfe_det_evento("999999").is_none());
    }

    #[test]
    fn confere_o_cancelamento_e_a_distribuicao() {
        let cancelamento = |motivo: &str| {
            format!(
                "<detEvento xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"1.00\">\
                 <descEvento>Cancelamento</descEvento><nProt>141260000000001</nProt>\
                 <xJust>{motivo}</xJust></detEvento>"
            )
        };
        let schema = nfe_det_evento("110111").unwrap();
        assert_eq!(
            schema.validate(&cancelamento("Erro de digitação do pedido")),
            Ok(())
        );
        assert!(schema.validate(&cancelamento("curto")).is_err());

        let consulta = |nsu: &str| {
            format!(
                "<distDFeInt xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"1.01\">\
                 <tpAmb>2</tpAmb><cUFAutor>41</cUFAutor><CNPJ>12345678000195</CNPJ>\
                 <distNSU><ultNSU>{nsu}</ultNSU></distNSU></distDFeInt>"
            )
        };
        assert_eq!(
            nfe_dist_dfe().validate(&consulta("000000000000001")),
            Ok(())
        );
        assert!(nfe_dist_dfe().validate(&consulta("1")).is_err());
    }
}
