//! IBS e CBS nas NFS-e do padrão ABRASF.
//!
//! Os provedores acrescentam ao ABRASF os grupos do padrão nacional. Os manuais municipais
//! consultados mostram duas formas:
//!
//! - na declaração, `IBSCBS` com a classificação e, em `InfNfse`, `IBSCBS` com o cálculo, como
//!   no padrão nacional;
//! - em `Servico/Valores`, `IBSCBS` com a classificação e a base e, em `InfNfse`, `IBSCBSTotal`
//!   com o cálculo, em que `gIBS`, `gIBSUFTot`, `gIBSMunTot` e `gCBS` ficam fora de `totCIBS`.

use fiscal_core::newtypes::Cents;
use fiscal_core::xml_parser::XmlNode;

use super::municipal::{city_and_state, is_fraction, times_100};
use super::{DanfseIbsCbs, DanfseIbsCbsTax, DanfseTotals, cents, state, sum, text};
use crate::{PdfError, format};

/// Lê o grupo e completa os totais da nota. `excluded` são os valores que a base do IBS e da CBS
/// não inclui, além dos reembolsos.
pub(super) fn read(
    inf: &XmlNode,
    rps: &XmlNode,
    values: Option<&XmlNode>,
    excluded: &[Option<Cents>],
    totals: &mut DanfseTotals,
) -> Result<Option<DanfseIbsCbs>, PdfError> {
    // Na 1.00, a declaração é o próprio `InfNfse`, e o grupo dele é o do cálculo.
    let declared = (!std::ptr::eq(inf, rps))
        .then(|| rps.child("IBSCBS"))
        .flatten()
        .or_else(|| values.and_then(|v| v.child("IBSCBS")));
    let computed = inf.child("IBSCBS").or_else(|| inf.child("IBSCBSTotal"));
    if declared.is_none() && computed.is_none() {
        return Ok(None);
    }
    let of_declared = |names: &[&str]| -> String {
        let mut found = names.iter().filter_map(|name| declared?.find(name));
        found
            .next()
            .map(|n| n.text().to_owned())
            .unwrap_or_default()
    };
    let total = |path: &[&str]| -> Option<&XmlNode> {
        let node = computed?;
        let inner = node.child("totCIBS").and_then(|t| t.path(path));
        // Fora de `totCIBS`, cada grupo fica direto no de cálculo.
        inner.or_else(|| node.child(path.last()?))
    };
    let amounts = computed.and_then(|c| c.child("valores"));
    let base = match cents(amounts, "vBC")? {
        Some(base) => Some(base),
        None => cents(declared.and_then(|d| d.child("gIBSCBS")), "vBC")?,
    };
    let taxes = [
        read_tax(
            amounts,
            "uf",
            "UF",
            "pIBSUF",
            cents(total(&["gIBS", "gIBSUFTot"]), "vIBSUF")?,
        ),
        read_tax(
            amounts,
            "mun",
            "Mun",
            "pIBSMun",
            cents(total(&["gIBS", "gIBSMunTot"]), "vIBSMun")?,
        ),
        read_tax(
            amounts,
            "fed",
            "CBS",
            "pCBS",
            cents(total(&["gCBS"]), "vCBS")?,
        ),
    ];
    let [state, city, cbs] = in_percentage(taxes, base);
    let ibs_total = cents(total(&["gIBS"]), "vIBSTot")?;
    totals.ibs_cbs = sum(&[ibs_total, cbs.value]);
    totals.net_with_ibs_cbs = cents(computed.and_then(|c| c.child("totCIBS")), "vTotNF")?;

    let c_class_trib = of_declared(&["cClassTrib"]);
    let cst = match of_declared(&["CST"]) {
        // O CST são os três primeiros dígitos da classificação.
        cst if cst.is_empty() => c_class_trib.get(..3).unwrap_or_default().to_owned(),
        cst => cst,
    };
    let refunds = cents(amounts, "vCalcReeRepRes")?;
    Ok(Some(DanfseIbsCbs {
        cst,
        c_class_trib,
        operation: of_declared(&["cIndOp", "cCindop"]),
        place: place(computed, &of_declared(&["cLocalidadeIncid"])),
        // Sem a base, não há de que excluir.
        exclusions: base.and_then(|_| sum(&[excluded, &[refunds]].concat())),
        base,
        state,
        city,
        cbs,
        ibs_total,
    }))
}

/// Código, nome e UF do município da incidência.
fn place(computed: Option<&XmlNode>, declared: &str) -> String {
    let code = match text(computed, "cLocalidadeIncid") {
        code if code.is_empty() => declared.to_owned(),
        code => code,
    };
    let name = match city_and_state(&code) {
        // Fora do catálogo só há a UF, e o XML tem o nome.
        known if known.contains('/') => known,
        _ => format::join(&[&text(computed, "xLocalidadeIncid"), &state(&code)], " / "),
    };
    format::join(&[&code, &name], " / ")
}

fn read_tax(
    amounts: Option<&XmlNode>,
    group: &str,
    suffix: &str,
    rate: &str,
    value: Option<Cents>,
) -> DanfseIbsCbsTax {
    let group = amounts.and_then(|a| a.child(group));
    let get = |name: &str| group.and_then(|g| g.string(name));
    DanfseIbsCbsTax {
        rate: get(rate),
        reduction: get(&format!("pRedAliq{suffix}")),
        effective_rate: get(&format!("pAliqEfet{suffix}")),
        value,
    }
}

/// Há provedor que informa `0.0090` para 0,90%. A unidade é a mesma no grupo inteiro: basta um
/// tributo cujo valor só confira como fração.
fn in_percentage(taxes: [DanfseIbsCbsTax; 3], base: Option<Cents>) -> [DanfseIbsCbsTax; 3] {
    let fraction = taxes.iter().any(|tax| {
        let rate = tax.effective_rate.as_ref().or(tax.rate.as_ref());
        rate.is_some_and(|rate| is_fraction(rate, base, tax.value))
    });
    if !fraction {
        return taxes;
    }
    let scale = |rate: Option<String>| rate.map(|r| times_100(&r).unwrap_or(r));
    taxes.map(|tax| DanfseIbsCbsTax {
        rate: scale(tax.rate),
        reduction: scale(tax.reduction),
        effective_rate: scale(tax.effective_rate),
        value: tax.value,
    })
}
