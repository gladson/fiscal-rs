//! Valores comerciais da NT 2026.010 v1.10, itens 4.8 a 4.11.

use fiscal_core::newtypes::Cents;

use super::nfe::{DanfeDoc, DanfeItem, DanfeTaxKind};

/// Tributos somados por fora ao valor da operação.
const CHARGED: [DanfeTaxKind; 8] = [
    DanfeTaxKind::IbsUf,
    DanfeTaxKind::IbsMun,
    DanfeTaxKind::Cbs,
    DanfeTaxKind::Is,
    DanfeTaxKind::IbsMono,
    DanfeTaxKind::CbsMono,
    DanfeTaxKind::IbsMonoReten,
    DanfeTaxKind::CbsMonoReten,
];

impl DanfeDoc {
    /// Inclui IBS, CBS e Imposto Seletivo no preço, no frete, no seguro, no desconto e nas
    /// outras despesas, como a NT 2026.010 v1.10 pede para o que é impresso.
    ///
    /// Só faz isso quando os tributos foram cobrados: `vNFTot` menos `vNF` é igual à soma
    /// deles nos itens. Devolve `false`, sem mudar nada, nos outros casos, como em 2026,
    /// em que o destaque é informativo.
    ///
    /// O tributo do item é dividido entre as parcelas na proporção de cada uma, e o centavo
    /// que sobra fica no produto. As parcelas impressas somam o `vNFTot`. Se o preço
    /// anunciado ao cliente for outro, preencha `unit_price` e `total` do item com ele, em
    /// vez de chamar esta função.
    pub fn apply_commercial_prices(&mut self) -> bool {
        let charged = self.total.0 - self.totals.v_nf.unwrap_or_default().0;
        let in_total = |i: &&mut DanfeItem| !i.out_of_total;
        let sum: i64 = self
            .items
            .iter_mut()
            .filter(in_total)
            .map(|i| charged_taxes(i))
            .sum();
        if charged == 0 || charged != sum {
            return false;
        }
        for item in self.items.iter_mut().filter(in_total) {
            let before = parts(item);
            spread(item);
            let after = parts(item);
            let totals = &mut self.totals;
            let fields = [
                &mut totals.v_prod,
                &mut totals.v_frete,
                &mut totals.v_seg,
                &mut totals.v_outro,
                &mut totals.v_desc,
            ];
            for ((field, before), after) in fields.into_iter().zip(before).zip(after) {
                if after != before {
                    field.get_or_insert_default().0 += after - before;
                }
            }
        }
        true
    }
}

fn parts(item: &DanfeItem) -> [i64; 5] {
    let (freight, insurance) = (item.freight.0, item.insurance.0);
    [
        item.total.0,
        freight,
        insurance,
        item.other.0,
        item.discount.0,
    ]
}

fn charged_taxes(item: &DanfeItem) -> i64 {
    let taxes = item.taxes.iter().filter(|t| CHARGED.contains(&t.kind));
    taxes.filter_map(|t| t.value).map(|v| v.0).sum()
}

fn spread(item: &mut DanfeItem) {
    let tax = charged_taxes(item);
    let [product, freight, insurance, other, discount] = parts(item);
    let net = product + freight + insurance + other - discount;
    let share = |part: i64| if net > 0 { rounded(tax, part, net) } else { 0 };
    let shares = [freight, insurance, other, discount].map(share);
    item.freight.0 += shares[0];
    item.insurance.0 += shares[1];
    item.other.0 += shares[2];
    item.discount.0 += shares[3];
    item.total = Cents(product + tax - shares[0] - shares[1] - shares[2] + shares[3]);
    if let Some(price) = unit_price(item) {
        item.unit_price = price;
    }
}

/// `tax * part / net`, com a metade arredondada para cima. Os três são positivos.
fn rounded(tax: i64, part: i64, net: i64) -> i64 {
    let (tax, part, net) = (i128::from(tax), i128::from(part), i128::from(net));
    let value = (2 * tax * part + net) / (2 * net);
    i64::try_from(value).unwrap_or(0)
}

/// Total dividido pela quantidade, com quatro casas ou com as que o preço já tinha.
fn unit_price(item: &DanfeItem) -> Option<String> {
    let (int, fraction) = item
        .quantity
        .split_once('.')
        .unwrap_or((&item.quantity, ""));
    let quantity: i128 = format!("{int}{fraction}").parse().ok().filter(|q| *q > 0)?;
    let used = item.unit_price.trim_end_matches('0').split_once('.');
    let places = used.map_or(0, |(_, f)| f.len()).clamp(4, 10) as u32;
    // total / 100 / (quantidade / 10^casas) * 10^places
    let scale = 10_i128.checked_pow(places + fraction.len() as u32)?;
    let numerator = i128::from(item.total.0).checked_mul(scale)?;
    let divisor = quantity.checked_mul(100)?;
    let value = numerator.checked_mul(2)?.checked_add(divisor)? / (divisor * 2);
    let unit = 10_i128.pow(places);
    let width = places as usize;
    Some(format!("{}.{:0width$}", value / unit, value % unit))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract::nfe::DanfeTax;

    fn item(quantity: &str, total: i64, taxes: &[(DanfeTaxKind, i64)]) -> DanfeItem {
        let tax = |&(kind, v)| DanfeTax::new(kind, None, None, Some(Cents(v)));
        DanfeItem {
            quantity: quantity.into(),
            total: Cents(total),
            taxes: taxes.iter().map(tax).collect(),
            ..DanfeItem::default()
        }
    }

    fn doc(v_nf: i64, total: i64, items: Vec<DanfeItem>) -> DanfeDoc {
        let mut doc = DanfeDoc {
            items,
            total: Cents(total),
            ..DanfeDoc::default()
        };
        doc.totals.v_nf = Some(Cents(v_nf));
        doc.totals.v_prod = Some(Cents(doc.items.iter().map(|i| i.total.0).sum()));
        doc
    }

    #[test]
    fn tributo_cobrado_entra_no_preco() {
        // R$ 100,00 mais 10,5%: três unidades a R$ 36,8333.
        let taxes = [
            (DanfeTaxKind::Cbs, 1_040),
            (DanfeTaxKind::IbsUf, 10),
            (DanfeTaxKind::Icms, 1_800),
        ];
        let mut doc = doc(10_000, 11_050, vec![item("3.0000", 10_000, &taxes)]);
        assert!(doc.apply_commercial_prices());
        assert_eq!(doc.items[0].total, Cents(11_050));
        assert_eq!(doc.items[0].unit_price, "36.8333");
        assert_eq!(doc.totals.v_prod, Some(Cents(11_050)));
        assert_eq!(doc.totals.v_nf, Some(Cents(10_000)));
    }

    #[test]
    fn parcelas_impressas_somam_o_total_da_nota() {
        let mut item = item("7", 9_999, &[(DanfeTaxKind::Cbs, 1_137)]);
        item.freight = Cents(1_001);
        item.insurance = Cents(333);
        item.discount = Cents(777);
        let net = 9_999 + 1_001 + 333 - 777;
        let mut doc = doc(net, net + 1_137, vec![item]);
        doc.totals.v_frete = Some(Cents(1_001));
        doc.totals.v_seg = Some(Cents(333));
        doc.totals.v_desc = Some(Cents(777));
        assert!(doc.apply_commercial_prices());
        let t = &doc.totals;
        let of = |v: Option<Cents>| v.unwrap_or_default().0;
        let printed = of(t.v_prod) + of(t.v_frete) + of(t.v_seg) - of(t.v_desc);
        assert_eq!(printed, doc.total.0);
        // 1137 * 1001 / 10556 = 107,8.
        assert_eq!(t.v_frete, Some(Cents(1_109)));
        assert_eq!(t.v_outro, None);
    }

    #[test]
    fn destaque_informativo_nao_muda_o_preco() {
        // 2026: a nota tem CBS, mas o vNFTot é igual ao vNF.
        let mut doc = doc(
            10_000,
            10_000,
            vec![item("1", 10_000, &[(DanfeTaxKind::Cbs, 90)])],
        );
        assert!(!doc.apply_commercial_prices());
        assert_eq!(doc.items[0].total, Cents(10_000));
        // Diferença que não é a soma dos tributos: melhor não adivinhar.
        doc.total = Cents(10_500);
        assert!(!doc.apply_commercial_prices());
    }
}
