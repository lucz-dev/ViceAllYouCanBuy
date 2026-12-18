//! Extend only the missing garage prices in the session's sorted item cost table.
//! The property script still builds its own purchase, including payment and save.
use super::{Addr, read, read_u64, u32_at, u64_at};
use crate::shop::estates::GARAGES;

const DB: Addr = Addr(0xabb_9aa8);
const MCCLANE: u32 = 0x54b80379;
const CASH_COST: u32 = 0xc96fec6b;
type Row = [u64; 5];
type Cost = [u64; 6];

fn template(row: Row, cost: Cost, amount: [u32; 2]) -> bool {
    row[0] == u64::from(MCCLANE)
        && row[2] == row[0]
        && row[4] == 0x10001
        && cost[0] == u64::from(CASH_COST) | (1u64 << 32)
        && cost[1] == 0x537ee473
        && cost[3] == 0x10001
        && cost[4..] == [0, 0]
        && amount == [crate::shopmoney::CASH, 4400]
}
fn missing(rows: &[Row]) -> Vec<(u32, u32)> {
    GARAGES
        .iter()
        .filter(|g| {
            g.price != 0
                && rows
                    .binary_search_by_key(&u64::from(g.item), |r| r[0])
                    .is_err()
        })
        .map(|g| (g.item, g.price))
        .collect()
}
fn priced(mut row: Row, mut cost: Cost, key: u32, price: u32) -> Row {
    // Match the native row, including its second copy of the inventory key.
    // These records live as long as the loaded item database.
    let amount = Box::leak(Box::new([crate::shopmoney::CASH, price]));
    cost[2] = amount.as_ptr() as u64;
    row[0] = u64::from(key);
    row[2] = row[0];
    row[3] = Box::leak(Box::new(cost)).as_ptr() as u64;
    row
}
fn words<const N: usize>(ptr: usize) -> Option<[u64; N]> {
    let b = read(ptr, N * 8)?;
    Some(std::array::from_fn(|i| u64_at(&b, i * 8)))
}

// SAFETY: called from the same serialized script callback as shop::lend_costs,
// after the player's inventory is ready. Never changes the original entries.
pub(super) unsafe fn install(image: usize) -> Option<usize> {
    let db = read_u64(image + DB)? as usize;
    let header = read(db.checked_add(0x30)?, 16)?;
    let table = u64_at(&header, 0) as usize;
    let count = (u32_at(&header, 8) & 0xffff) as usize;
    if db % 8 != 0 || table % 8 != 0 || count == 0 || count > 65535 - GARAGES.len() {
        return None;
    }
    let bytes = read(table, count * 40)?;
    let mut rows: Vec<Row> = bytes
        .chunks_exact(40)
        .map(|b| std::array::from_fn(|i| u64_at(b, i * 8)))
        .collect();
    if !rows.windows(2).all(|pair| pair[0][0] < pair[1][0]) {
        return None;
    }
    let append = missing(&rows);
    if append.is_empty() {
        return Some(0);
    }
    let sample = rows[rows
        .binary_search_by_key(&u64::from(MCCLANE), |r| r[0])
        .ok()?];
    let cost: Cost = words(sample[3] as usize)?;
    let amount = read(cost[2] as usize, 8)?;
    if !template(sample, cost, [u32_at(&amount, 0), u32_at(&amount, 4)]) {
        return None;
    }
    if read_u64(image + DB)? as usize != db || read(db + 0x30, 16)? != header {
        return None;
    }
    for &(key, price) in &append {
        rows.push(priced(sample, cost, key, price));
    }
    rows.sort_unstable_by_key(|r| r[0]);
    let n = rows.len() as u16;
    let extended = Box::leak(rows.into_boxed_slice());
    // SAFETY: verified item table header on the title thread, as in shop::lend_costs.
    unsafe {
        *((db + 0x30) as *mut usize) = extended.as_ptr() as usize;
        *((db + 0x38) as *mut [u16; 2]) = [n, n];
    }
    Some(append.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_missing_prices() {
        let mut row = [0; 5];
        row[0] = 0x03a8c82a;
        let extra = missing(&[row]);
        assert_eq!(extra.len(), 7);
        assert!(extra.contains(&(0x6a1e2fa5, 8000)));
        assert!(
            !extra
                .iter()
                .any(|&(id, _)| id == 0x03a8c82a || id == MCCLANE || id == 0x01c675fb)
        );
        let mut rows: Vec<Row> = GARAGES
            .iter()
            .map(|g| [g.item as u64, 0, 0, 0, 0])
            .collect();
        rows.sort();
        assert!(missing(&rows).is_empty());
    }
    #[test]
    fn native_cash_row_and_new_property_have_separate_ids_and_costs() {
        let row = [MCCLANE as u64, 1, MCCLANE as u64, 0, 0x10001];
        let cost = [0x1c96fec6b, 0x537ee473, 0, 0x10001, 0, 0];
        assert!(template(row, cost, [crate::shopmoney::CASH, 4400]));
        assert!(!template(row, cost, [crate::shopmoney::CASH, 0]));
        let result = priced(row, cost, 0x03a8c82a, 25000);
        assert_eq!((result[0], result[2]), (0x03a8c82a, 0x03a8c82a));
        unsafe {
            let record = Box::from_raw(result[3] as *mut Cost);
            let amount = Box::from_raw(record[2] as *mut [u32; 2]);
            assert_eq!(*amount, [crate::shopmoney::CASH, 25000]);
            assert_eq!(record[0], cost[0]);
        }
    }
}
