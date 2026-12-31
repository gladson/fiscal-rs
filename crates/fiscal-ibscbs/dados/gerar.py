#!/usr/bin/env python3
"""Gera src/classificacao/tabelas.rs a partir das planilhas oficiais.

    python3 crates/fiscal-ibscbs/dados/gerar.py             # grava o arquivo
    python3 crates/fiscal-ibscbs/dados/gerar.py --conferir  # falha se estiver desatualizado

Usa só a biblioteca padrão e não acessa a rede. Para atualizar uma tabela, baixe
a planilha nova no Portal da NF-e (Documentos > Diversos), troque o arquivo nesta
pasta e ajuste a entrada em FONTES.

Coluna desconhecida, coluna ausente ou valor fora do previsto interrompe a geração:
uma mudança de leiaute precisa ser lida por alguém antes de virar tabela.
"""

import hashlib
import json
import re
import sys
import zipfile
from datetime import date, timedelta
from decimal import Decimal
from pathlib import Path
from xml.etree import ElementTree

PASTA = Path(__file__).resolve().parent
DESTINO = PASTA.parent / "src" / "classificacao" / "tabelas.rs"
PORTAL = "https://www.nfe.fazenda.gov.br/portal/exibirArquivo.aspx?conteudo="

FONTES = {
    "CLASSIFICACAO": {
        "arquivo": "cclasstrib-it-2025-002-v1.80.xlsx",
        "documento": "IT 2025.002 v1.80",
        "publicacao": (2026, 12, 23),
        "url": PORTAL + "twJ9haV4jgE=",
        "sha256": "7b6808ad24ef7fb97731cfac012cf12d486a4da4190e44269313b2ba0c4e017c",
    },
    "CREDITO_PRESUMIDO": {
        "arquivo": "ccredpres-it-2025-002-v1.70.xlsx",
        "documento": "IT 2025.002 v1.70",
        "publicacao": (2026, 10, 1),
        "url": PORTAL + "2fJ9V18v0U8=",
        "sha256": "5afee01483e532b342700f8c2786f95ba6cf91a4e23ceccfbeb34bf1afef9ee1",
    },
}

# Coluna da planilha (sem espaços) -> variante no Rust.
GRUPOS_CST = {
    "ind_gIBSCBS": "IbsCbs",
    "ind_gIBSCBSMono": "IbsCbsMono",
    "ind_gRed": "Reducao",
    "ind_gDif": "Diferimento",
    "ind_gTransfCred": "TransferenciaCredito",
    "ind_gCredPresIBSZFM": "CreditoPresumidoIbsZfm",
    "ind_gAjusteCompet": "AjusteCompetencia",
    "ind_RedutorBC": "ReducaoBase",
}
GRUPOS_CLASSE = {
    "ind_gTribRegular": "TributacaoRegular",
    "ind_gCredPresOper": "CreditoPresumidoOperacao",
    "ind_gMonoPadrao": "MonofasiaPadrao",
    "ind_gMonoReten": "MonofasiaRetencao",
    "ind_gMonoRet": "MonofasiaRetidaAnteriormente",
    "ind_gpBioDiferenca": "DiferencaBiocombustivel",
    "ind_gEstornoCred": "EstornoCredito",
}
DOCUMENTOS = {
    "indNFeABI": "NfeAbi",
    "indNFe": "Nfe",
    "indNFCe": "Nfce",
    "indCTe": "Cte",
    "indCTeOS": "CteOs",
    "indBPe": "Bpe",
    "indBPeTA": "BpeTa",
    "indBPeTM": "BpeTm",
    "indNF3e": "Nf3e",
    "indNFSe": "Nfse",
    "indNFSeVia": "NfseVia",
    "indNFCom": "NfCom",
    "indNFAg": "NfAg",
    "indNFGas": "NfGas",
    "indDERE": "Dere",
    "indDIR": "Dir",
    "indDUIMP": "Duimp",
}
DOCUMENTOS_CREDITO = {c: DOCUMENTOS[c] for c in ("indNFe", "indNFCe", "indCTe", "indNFSe")}
TIPOS_ALIQUOTA = {
    "Padrão": "Padrao",
    "Uniforme setorial": "UniformeSetorial",
    "Uniforme nacional (referência)": "UniformeNacional",
    "Fixa": "Fixa",
    "Sem alíquota": "SemAliquota",
}
# Colunas lidas pelo gerador, mas deixadas fora do Rust: textos longos da lei e
# dados que a biblioteca não usa. Continuam na planilha.
IGNORADAS_CLASSE = {
    "DescriçãoCST-IBS/CBS", "DescriçãocClassTrib", "LCRedação", "RegulamentoCBS",
    "RegulamentoIBS", "DataAtualização",
}
IGNORADAS_CREDITO = {"AlíquotaCBS", "AlíquotaIBS"}

PRINCIPAL = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"
RELACAO = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"


class PlanilhaInesperada(Exception):
    pass


def exigir(condicao, mensagem):
    if not condicao:
        raise PlanilhaInesperada(mensagem)


def ler_abas(conteudo):
    """{nome da aba: [linhas]}, cada linha como {coluna: texto}."""
    with zipfile.ZipFile(conteudo) as z:
        def xml(nome):
            return ElementTree.fromstring(z.read(nome))

        textos = [
            "".join(t.text or "" for t in si.iter(PRINCIPAL + "t"))
            for si in xml("xl/sharedStrings.xml")
        ]
        alvos = {r.get("Id"): r.get("Target") for r in xml("xl/_rels/workbook.xml.rels")}
        abas = {}
        for aba in xml("xl/workbook.xml").find(PRINCIPAL + "sheets"):
            linhas = []
            for linha in xml("xl/" + alvos[aba.get(RELACAO)]).iter(PRINCIPAL + "row"):
                celulas = {}
                for c in linha.iter(PRINCIPAL + "c"):
                    v = c.find(PRINCIPAL + "v")
                    if v is None:
                        continue
                    texto = textos[int(v.text)] if c.get("t") == "s" else v.text
                    if texto.strip():
                        celulas[re.match("[A-Z]+", c.get("r"))[0]] = " ".join(texto.split())
                linhas.append(celulas)
            abas[aba.get("name")] = linhas
        return abas


def tabela(abas, prefixo, chave, conhecidas):
    """Linhas da aba como {título da coluna: valor}, com os títulos conferidos."""
    nomes = [n for n in abas if n.startswith(prefixo)]
    exigir(len(nomes) == 1, f"esperada uma aba {prefixo!r}, há {list(abas)}")
    cabecalho, *corpo = abas[nomes[0]]
    titulos = {col: "".join(t.split()) for col, t in cabecalho.items()}
    diferenca = set(titulos.values()) ^ set(conhecidas)
    exigir(not diferenca, f"aba {nomes[0]!r}: colunas mudaram: {sorted(diferenca)}")
    linhas = [{titulos[col]: v for col, v in linha.items()} for linha in corpo]
    # A aba de CST tem uma legenda embaixo, sem código.
    linhas = [linha for linha in linhas if chave in linha]
    codigos = [linha[chave] for linha in linhas]
    exigir(codigos and len(codigos) == len(set(codigos)), f"{chave}: vazio ou repetido")
    return sorted(linhas, key=lambda linha: linha[chave])


def codigo(linha, chave, digitos):
    valor = linha[chave]
    exigir(re.fullmatch(rf"[0-9]{{{digitos}}}", valor), f"{chave} inválido: {valor!r}")
    return valor


def texto(valor):
    # As sequências de escape do JSON usadas aqui são as mesmas do Rust.
    return json.dumps(valor, ensure_ascii=False)


def opcional(valor):
    return "None" if valor is None else f"Some({valor})"


def ligado(linha, coluna, vazio_vale_zero=False):
    valor = linha.get(coluna, "0" if vazio_vale_zero else "")
    exigir(valor in ("0", "1"), f"{coluna} deve ser 0 ou 1: {linha}")
    return valor == "1"


def booleano(linha, coluna):
    return str(ligado(linha, coluna, vazio_vale_zero=True)).lower()


def lista(linha, colunas):
    return "&[" + ", ".join(v for c, v in colunas.items() if ligado(linha, c)) + "]"


def dia(linha, coluna):
    if coluna not in linha:
        return None
    # O Excel conta os dias a partir de 30/12/1899.
    d = date(1899, 12, 30) + timedelta(days=int(linha[coluna]))
    exigir(2026 <= d.year <= 2100, f"{coluna} fora do esperado: {d}")
    return f"({d.year}, {d.month}, {d.day})"


def percentual(linha, coluna):
    valor = int(linha[coluna])
    exigir(0 <= valor <= 100, f"{coluna} fora de 0 a 100: {valor}")
    return f"Rate4({valor * 10_000:_})"


def pequeno(linha, coluna, aceitos):
    exigir(linha[coluna] in aceitos, f"{coluna} desconhecido: {linha[coluna]!r}")
    return linha[coluna]


def percentual_ou_texto(linha, coluna):
    """Texto oficial. Célula numérica vira percentual: 0,075 é "7,5%"."""
    valor = linha.get(coluna)
    if valor is None:
        return "None"
    if re.fullmatch(r"[0-9.]+(E-?[0-9]+)?", valor):
        # O Excel guarda ponto flutuante: 7% aparece como 7.0000000000000007E-2.
        bruto = Decimal(valor) * 100
        redondo = bruto.quantize(Decimal("0.0001")).normalize()
        exigir(abs(bruto - redondo) < Decimal("1e-9"), f"{coluna}: {valor}")
        valor = f"{redondo:f}%".replace(".", ",")
    return opcional(texto(valor))


def gerar():
    abas = {}
    for nome, fonte in FONTES.items():
        arquivo = PASTA / fonte["arquivo"]
        sha256 = hashlib.sha256(arquivo.read_bytes()).hexdigest()
        exigir(sha256 == fonte["sha256"], f"{arquivo.name}: sha256 é {sha256}")
        abas[nome] = ler_abas(arquivo)

    saida = [
        "// Gerado por dados/gerar.py a partir das planilhas oficiais. Não edite à mão.",
        "",
        "use fiscal_core::newtypes::Rate4;",
        "",
        "use super::Documento::*;",
        "use super::Grupo::*;",
        "use super::TipoAliquota::*;",
        "use super::{CClassTrib, CCredPres, Cst, Fonte};",
    ]
    for nome, fonte in FONTES.items():
        saida += [
            "",
            f"pub const FONTE_{nome}: Fonte = Fonte {{",
            f"    documento: {texto(fonte['documento'])},",
            f"    publicacao: {fonte['publicacao']},",
            f"    url: {texto(fonte['url'])},",
            f"    sha256: {texto(fonte['sha256'])},",
            "};",
        ]

    chave = "CST-IBS/CBS"
    descricao = "DescriçãoCST-IBS/CBS"
    csts = tabela(abas["CLASSIFICACAO"], "CST ", chave, {chave, descricao, *GRUPOS_CST})
    saida += ["", "pub static CST: &[Cst] = &["]
    for linha in csts:
        saida.append(
            f"    Cst {{ codigo: {texto(codigo(linha, chave, 3))}, "
            f"descricao: {texto(linha[descricao])}, grupos: {lista(linha, GRUPOS_CST)}, "
            f"publicacao: None, inicio: None, fim: None }},"
        )
    saida.append("];")

    classes = tabela(
        abas["CLASSIFICACAO"], "cClass ", "cClassTrib",
        {
            chave, "cClassTrib", "NomecClassTrib", "LC214/25", "TipodeAlíquota", "pRedIBS",
            "pRedCBS", "tpRBSN", "tpDoacao", "dIniVig", "dFimVig", "ANEXO", "Link",
            *GRUPOS_CLASSE, *DOCUMENTOS, *IGNORADAS_CLASSE,
        },
    )
    codigos_cst = {linha[chave] for linha in csts}
    saida += ["", "pub static CCLASSTRIB: &[CClassTrib] = &["]
    for linha in classes:
        classe = codigo(linha, "cClassTrib", 6)
        exigir(classe[:3] == linha[chave] in codigos_cst, f"{classe}: CST {linha[chave]}")
        dispositivo = linha.get("LC214/25")
        anexo = linha.get("ANEXO")
        if anexo is not None:
            exigir(anexo.isdigit(), f"{classe}: ANEXO inválido: {anexo!r}")
        link = linha.get("Link")
        campos = {
            "codigo": texto(classe),
            "nome": texto(linha["NomecClassTrib"]),
            "nome_reduzido": "None",
            "dispositivo": opcional(dispositivo and texto(dispositivo)),
            "nro_anexo": opcional(anexo),
            "url_legislacao": opcional(link and texto(link)),
            "tipo_aliquota": TIPOS_ALIQUOTA[linha["TipodeAlíquota"]],
            "reducao_ibs": percentual(linha, "pRedIBS"),
            "reducao_cbs": percentual(linha, "pRedCBS"),
            "grupos": lista(linha, GRUPOS_CLASSE),
            "tp_rbsn": pequeno(linha, "tpRBSN", "0123459"),
            "tp_doacao": pequeno(linha, "tpDoacao", "012"),
            "inicio": dia(linha, "dIniVig"),
            "fim": opcional(dia(linha, "dFimVig")),
            "documentos": lista(linha, DOCUMENTOS),
        }
        saida.append(estrutura("CClassTrib", campos))
    saida.append("];")

    creditos = tabela(
        abas["CREDITO_PRESUMIDO"], "cCredPres", "cCredPres",
        {
            "cCredPres", "Descrição", "LC214/2025", "ApropriaviaNF?", "Apropriaviaevento?",
            "indDeduzCredPres", "ind_gCBSCredPres", "ind_gIBSCredPres", "pAliqCredPresCBS",
            "pAliqCredPresIBS", "pRedTransicaoIBS", "cClassTribnotareferenciada", "dIniVigCBS",
            "dFimVigCBS", "dIniVigIBS", "dFimVigIBS", "indDecPag",
            *DOCUMENTOS_CREDITO, *IGNORADAS_CREDITO,
        },
    )
    saida += ["", "pub static CCREDPRES: &[CCredPres] = &["]
    for linha in creditos:
        artigo = re.match(r"Art\. [0-9]+", linha["LC214/2025"])
        exigir(artigo, f"sem artigo: {linha['LC214/2025'][:40]}")
        campos = {
            "codigo": texto(codigo(linha, "cCredPres", 2)),
            "descricao": texto(linha["Descrição"]),
            "dispositivo": texto(artigo[0]),
            "via_nota": booleano(linha, "ApropriaviaNF?"),
            "via_evento": booleano(linha, "Apropriaviaevento?"),
            "deduz_do_tributo": booleano(linha, "indDeduzCredPres"),
            "grupo_cbs": booleano(linha, "ind_gCBSCredPres"),
            "grupo_ibs": booleano(linha, "ind_gIBSCredPres"),
            "exige_declaracao_pagamento": booleano(linha, "indDecPag"),
            "percentual_cbs": percentual_ou_texto(linha, "pAliqCredPresCBS"),
            "percentual_ibs": percentual_ou_texto(linha, "pAliqCredPresIBS"),
            "reducao_transicao_ibs": percentual_ou_texto(linha, "pRedTransicaoIBS"),
            "nota_referenciada": texto(linha["cClassTribnotareferenciada"]),
            "inicio_cbs": opcional(dia(linha, "dIniVigCBS")),
            "fim_cbs": opcional(dia(linha, "dFimVigCBS")),
            "inicio_ibs": opcional(dia(linha, "dIniVigIBS")),
            "fim_ibs": opcional(dia(linha, "dFimVigIBS")),
            "documentos": lista(linha, DOCUMENTOS_CREDITO),
        }
        saida.append(estrutura("CCredPres", campos))
    saida.append("];")
    return "\n".join(saida) + "\n"


def estrutura(tipo, campos):
    """Uma linha por código, para a diferença entre versões ficar legível."""
    return f"    {tipo} {{ " + ", ".join(f"{c}: {v}" for c, v in campos.items()) + " },"


def main():
    opcoes = sys.argv[1:]
    if opcoes not in ([], ["--conferir"]):
        sys.exit(__doc__)
    try:
        conteudo = gerar()
    except PlanilhaInesperada as erro:
        sys.exit(f"planilha não confere: {erro}")
    if not opcoes:
        DESTINO.write_text(conteudo, encoding="utf-8")
    elif DESTINO.read_text(encoding="utf-8") != conteudo:
        sys.exit("tabelas.rs está diferente das planilhas; rode dados/gerar.py")


if __name__ == "__main__":
    main()
