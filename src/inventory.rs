use crate::{Error, Result};

#[derive(Clone, Copy)]
pub struct StockLot {
    pub units: i64,
    pub sold: i64,
    pub total_cost: i64,
}

#[derive(serde::Serialize)]
pub struct SaleQuote {
    pub gross: i64,
    pub commission: i64,
    pub proceeds: i64,
    pub cost: i64,
    pub profit: i64,
    pub allocated: Vec<i64>,
}

/// Lots must be supplied in acquisition order. Cumulative allocation preserves the
/// entire cost of each lot across any sequence of partial sales.
pub fn fifo_quote(
    lots: &[StockLot],
    units: i64,
    price: i64,
    commission_bps: u16,
) -> Result<SaleQuote> {
    if units <= 0 || price <= 0 || commission_bps > 10_000 {
        return Err(Error::InvalidEntry);
    }
    let gross = units.checked_mul(price).ok_or(Error::Overflow)?;
    let commission = (i128::from(gross) * i128::from(commission_bps) / 10_000) as i64;
    let proceeds = gross - commission;
    let mut remaining = units;
    let mut cost = 0_i128;
    let mut allocated = Vec::with_capacity(lots.len());
    for lot in lots {
        if lot.units <= 0 || lot.sold < 0 || lot.sold > lot.units || lot.total_cost < 0 {
            return Err(Error::InvalidEntry);
        }
        let take = remaining.min(lot.units - lot.sold);
        let cumulative =
            |sold| i128::from(lot.total_cost) * i128::from(sold) / i128::from(lot.units);
        cost += cumulative(lot.sold + take) - cumulative(lot.sold);
        allocated.push(take);
        remaining -= take;
    }
    if remaining != 0 {
        return Err(Error::InvalidEntry);
    }
    let cost = i64::try_from(cost).map_err(|_| Error::Overflow)?;
    Ok(SaleQuote {
        gross,
        commission,
        proceeds,
        cost,
        profit: proceeds - cost,
        allocated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progresses_across_lots_without_losing_rounding_remainders() -> Result<()> {
        let first = StockLot {
            units: 3,
            sold: 0,
            total_cost: 100,
        };
        let next = StockLot {
            units: 4,
            sold: 0,
            total_cost: 240,
        };
        let partial = fifo_quote(&[first, next], 1, 55, 0)?;
        let rest = fifo_quote(&[StockLot { sold: 1, ..first }, next], 4, 55, 0)?;
        assert_eq!(partial.cost, 33);
        assert_eq!(rest.allocated, [2, 2]);
        assert_eq!(rest.cost, 187);
        assert!(fifo_quote(&[first, next], 8, 55, 0).is_err());
        Ok(())
    }

    #[test]
    fn stock_sale_balances_survive_replay_and_reject_overselling() -> Result<()> {
        let mut ledger = Ledger::open(":memory:")?;
        let account = ledger.create_account("A", "Cash", true)?;
        let purchase = StockOperation {
            id: Uuid::new_v4(),
            product: Uuid::new_v4(),
            server: "A",
            account: &account,
            units: 3,
            date: 1,
        };
        assert!(ledger.purchase_stock(&purchase, "Goods", 100)?);
        assert!(!ledger.purchase_stock(&purchase, "Goods", 100)?);
        let additional = StockOperation {
            id: Uuid::new_v4(),
            units: 2,
            date: 2,
            ..purchase
        };
        assert!(ledger.purchase_stock(&additional, "Goods", 120)?);
        let sale = StockOperation {
            id: Uuid::new_v4(),
            units: 4,
            date: 3,
            ..purchase
        };
        let quote = ledger.stock_quote(&sale, 80, 300)?;
        assert_eq!((quote.cost, quote.commission, quote.profit), (160, 9, 151));
        assert!(matches!(
            ledger.sell_stock(&sale, 80, 300, 159, ""),
            Err(Error::StaleEntry)
        ));
        assert!(ledger.sell_stock(&sale, 80, 300, quote.cost, "Test buyer")?);
        assert!(!ledger.sell_stock(&sale, 80, 300, quote.cost, "Test buyer")?);
        assert!(matches!(
            ledger.sell_stock(&sale, 80, 300, quote.cost, "Other buyer"),
            Err(Error::DuplicateId)
        ));
        let oversell = StockOperation {
            id: Uuid::new_v4(),
            units: 2,
            date: 4,
            ..purchase
        };
        assert!(ledger.sell_stock(&oversell, 80, 0, 60, "").is_err());
        let stock = ledger.stock_products("A")?;
        assert_eq!((stock[0].units, stock[0].cost), (1, 60));
        assert!(ledger.stock_products("B")?.is_empty());
        assert_eq!(ledger.balance("A", &account)?, 91);
        assert_eq!(ledger.timeline("A", 0, 0)?[0].realized_trade, 151);
        Ok(())
    }

    #[test]
    fn agreed_commission_example() -> Result<()> {
        let quote = fifo_quote(
            &[StockLot {
                units: 1,
                sold: 0,
                total_cost: 4_660_000,
            }],
            1,
            5_200_000,
            300,
        )?;
        assert_eq!((quote.commission, quote.profit), (156_000, 384_000));
        Ok(())
    }
}
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Entry, Kind, Ledger};

pub(crate) const LOT_PURCHASE: &str = "Товарная партия";
pub(crate) const LOT_SALE: &str = "Продажа из партии";

#[derive(Serialize, Deserialize)]
struct Purchase {
    product: Uuid,
    name: String,
    #[serde(with = "decimal")]
    units: i64,
}

#[derive(Serialize, Deserialize)]
struct Sale {
    product: Uuid,
    #[serde(with = "decimal")]
    units: i64,
    #[serde(with = "decimal")]
    price: i64,
    commission_bps: u16,
    #[serde(with = "decimal")]
    cost: i64,
    buyer: String,
}

pub fn describe_stock_operation(category: &str, comment: &str) -> Option<String> {
    match category {
        LOT_PURCHASE => Some(match serde_json::from_str::<Purchase>(comment) {
            Ok(item) => format!("{} · {} шт.", item.name, item.units),
            Err(_) => "Карточка партии недоступна".into(),
        }),
        LOT_SALE => Some(match serde_json::from_str::<Sale>(comment) {
            Ok(item) => format!(
                "{} шт. × ${} · себестоимость ${}",
                item.units, item.price, item.cost
            ),
            Err(_) => "Детали продажи недоступны".into(),
        }),
        _ => None,
    }
}

pub(crate) fn stock_sale_costs(comment: &str) -> Result<(i128, i128, i128)> {
    let sale: Sale = serde_json::from_str(comment).map_err(|_| Error::InvalidEntry)?;
    if sale.cost < 0 || sale.units <= 0 || sale.price <= 0 || sale.commission_bps >= 10_000 {
        return Err(Error::InvalidEntry);
    }
    let gross = i128::from(sale.units) * i128::from(sale.price);
    Ok((
        gross,
        gross * i128::from(sale.commission_bps) / 10_000,
        i128::from(sale.cost),
    ))
}

#[derive(serde::Serialize)]
pub struct StockProduct {
    pub id: Uuid,
    pub name: String,
    pub units: i64,
    pub cost: i64,
}

pub struct StockOperation<'a> {
    pub id: Uuid,
    pub server: &'a str,
    pub product: Uuid,
    pub account: &'a str,
    pub units: i64,
    pub date: i64,
}

struct Inventory {
    product: StockProduct,
    lots: Vec<StockLot>,
    latest_date: i64,
}

fn inventory(db: &Connection, server: &str) -> Result<Vec<Inventory>> {
    project_inventory(db, server, None)
}

pub(crate) fn check_product(db: &Connection, server: &str, product: Uuid) -> Result<()> {
    project_inventory(db, server, Some(product)).map(|_| ())
}

fn project_inventory(db: &Connection, server: &str, only: Option<Uuid>) -> Result<Vec<Inventory>> {
    let mut query = db.prepare(
        "SELECT kind,amount,comment,date FROM entries WHERE server=?1 AND voided=0
         AND ((kind=4 AND category=?2) OR (kind=5 AND category=?3)) ORDER BY date,id",
    )?;
    let mut rows = query.query((server, LOT_PURCHASE, LOT_SALE))?;
    let mut by_product = std::collections::BTreeMap::<Uuid, Inventory>::new();
    while let Some(row) = rows.next()? {
        let amount = row.get(1)?;
        let comment: String = row.get(2)?;
        let date = row.get(3)?;
        if row.get::<_, i64>(0)? == Kind::InventoryPurchase as i64 {
            let purchase: Purchase =
                serde_json::from_str(&comment).map_err(|_| Error::InvalidEntry)?;
            if only.is_some_and(|id| id != purchase.product) {
                continue;
            }
            if purchase.units <= 0 {
                return Err(Error::InvalidEntry);
            }
            let stock = by_product
                .entry(purchase.product)
                .or_insert_with(|| Inventory {
                    product: StockProduct {
                        id: purchase.product,
                        name: purchase.name.clone(),
                        units: 0,
                        cost: 0,
                    },
                    lots: Vec::new(),
                    latest_date: date,
                });
            if stock.product.name != purchase.name {
                return Err(Error::InvalidEntry);
            }
            stock.latest_date = date;
            stock.product.units = stock
                .product
                .units
                .checked_add(purchase.units)
                .ok_or(Error::Overflow)?;
            stock.product.cost = stock
                .product
                .cost
                .checked_add(amount)
                .ok_or(Error::Overflow)?;
            stock.lots.push(StockLot {
                units: purchase.units,
                sold: 0,
                total_cost: amount,
            });
        } else {
            let sale: Sale = serde_json::from_str(&comment).map_err(|_| Error::InvalidEntry)?;
            if only.is_some_and(|id| id != sale.product) {
                continue;
            }
            let stock = by_product
                .get_mut(&sale.product)
                .ok_or(Error::InvalidEntry)?;
            let quote = fifo_quote(&stock.lots, sale.units, sale.price, sale.commission_bps)?;
            if quote.cost != sale.cost || quote.proceeds != amount {
                return Err(Error::StaleEntry);
            }
            stock.product.units -= sale.units;
            stock.product.cost -= sale.cost;
            stock.latest_date = date;
            for (lot, taken) in stock.lots.iter_mut().zip(quote.allocated) {
                lot.sold += taken;
            }
        }
    }
    let mut products: Vec<_> = by_product.into_values().collect();
    products.sort_by(|left, right| left.product.name.cmp(&right.product.name));
    Ok(products)
}

impl Ledger {
    pub fn stock_history_description(
        &self,
        server: &str,
        category: &str,
        comment: &str,
    ) -> Option<String> {
        let detail = describe_stock_operation(category, comment)?;
        if category != LOT_SALE {
            return Some(detail);
        }
        let sale = serde_json::from_str::<Sale>(comment).ok();
        let name: Option<String> = sale.and_then(|sale| {
            self.db
                .query_row(
                    "SELECT json_extract(comment,'$.name') FROM entries
                 WHERE server=?1 AND kind=4 AND category=?2
                   AND CASE WHEN json_valid(comment) THEN json_extract(comment,'$.product') END=?3
                 ORDER BY date,id LIMIT 1",
                    rusqlite::params![server, LOT_PURCHASE, sale.product.to_string()],
                    |row| row.get(0),
                )
                .optional()
                .ok()
                .flatten()
        });
        Some(match name {
            Some(name) => format!("{name} · {detail}"),
            None => detail,
        })
    }

    pub fn stock_products(&self, server: &str) -> Result<Vec<StockProduct>> {
        Ok(inventory(&self.db, server)?
            .into_iter()
            .map(|stock| stock.product)
            .collect())
    }

    pub fn stock_quote(
        &self,
        operation: &StockOperation<'_>,
        price: i64,
        commission_bps: u16,
    ) -> Result<SaleQuote> {
        Self::quote_stock_operation(&self.db, operation, price, commission_bps)
    }

    fn quote_stock_operation(
        db: &Connection,
        operation: &StockOperation<'_>,
        price: i64,
        commission_bps: u16,
    ) -> Result<SaleQuote> {
        let stock = inventory(db, operation.server)?
            .into_iter()
            .find(|stock| stock.product.id == operation.product)
            .ok_or(Error::InvalidEntry)?;
        if operation.date <= stock.latest_date {
            return Err(Error::InventoryOrder);
        }
        fifo_quote(&stock.lots, operation.units, price, commission_bps)
    }

    pub fn purchase_stock(
        &mut self,
        operation: &StockOperation<'_>,
        name: &str,
        cost: i64,
    ) -> Result<bool> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 128 || operation.units <= 0 {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM entries WHERE id=?1)",
            [operation.id.to_string()],
            |row| row.get(0),
        )?;
        if !existing {
            let product = inventory(&tx, operation.server)?
                .into_iter()
                .find(|stock| stock.product.id == operation.product);
            if let Some(product) = product {
                if operation.date <= product.latest_date {
                    return Err(Error::InventoryOrder);
                }
                if product.product.name != name {
                    return Err(Error::InvalidEntry);
                }
                product
                    .product
                    .units
                    .checked_add(operation.units)
                    .ok_or(Error::Overflow)?;
                product
                    .product
                    .cost
                    .checked_add(cost)
                    .ok_or(Error::Overflow)?;
            }
        }
        let comment = serde_json::to_string(&Purchase {
            product: operation.product,
            name: name.into(),
            units: operation.units,
        })
        .map_err(|_| Error::InvalidEntry)?;
        let posted = Self::post_in_transaction(
            &tx,
            &Entry {
                id: operation.id,
                server: operation.server,
                kind: Kind::InventoryPurchase,
                amount: cost,
                debit: Some(operation.account),
                credit: None,
                date: operation.date,
                category: LOT_PURCHASE,
                comment: &comment,
            },
        )?;
        tx.commit()?;
        Ok(posted)
    }

    pub fn sell_stock(
        &mut self,
        operation: &StockOperation<'_>,
        price: i64,
        commission_bps: u16,
        confirmed_cost: i64,
        buyer: &str,
    ) -> Result<bool> {
        if buyer.chars().count() > 128 {
            return Err(Error::InvalidEntry);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: Option<i64> = tx
            .query_row(
                "SELECT amount FROM entries WHERE id=?1",
                [operation.id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        let proceeds = match existing {
            Some(amount) => amount,
            None => {
                let quote = Self::quote_stock_operation(&tx, operation, price, commission_bps)?;
                if quote.cost != confirmed_cost {
                    return Err(Error::StaleEntry);
                }
                quote.proceeds
            }
        };
        let comment = serde_json::to_string(&Sale {
            product: operation.product,
            units: operation.units,
            price,
            commission_bps,
            cost: confirmed_cost,
            buyer: buyer.trim().into(),
        })
        .map_err(|_| Error::InvalidEntry)?;
        let posted = Self::post_in_transaction(
            &tx,
            &Entry {
                id: operation.id,
                server: operation.server,
                kind: Kind::InventorySale,
                amount: proceeds,
                debit: None,
                credit: Some(operation.account),
                date: operation.date,
                category: LOT_SALE,
                comment: &comment,
            },
        )?;
        tx.commit()?;
        Ok(posted)
    }
}

mod decimal {
    use serde::{de::Error, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &i64, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(value)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}
