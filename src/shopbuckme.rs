//! The extended balance is held by the existing BuckMe cash item. Keep
//! native requests for everyday purchases. Native adds clamp at $400,000,
//! and an overfull account may also refuse debits (run 117).
use super::{Ask, CASH, Item, Purse, cell_for_cash, money};

pub(super) const ID: u32 = 0x00fc_0216;
pub(super) const NATIVE: i64 = 400_000;
const LIMIT: i64 = 1_000_000_000;

/// One bank belonging to the active character. A fallback that includes
/// everybody's accounts, an ambiguous owner, or edited duplicates cannot
/// authorise a direct change to an item.
pub(super) fn account(p: &Purse) -> Option<Item> {
    if !p.confirmed {
        return None;
    }
    let mut found = p
        .mine
        .iter()
        .filter(|c| c.id == CASH && Some(c.guid) != p.wallet && p.ids.contains(&(c.parent, ID)));
    let c = *found.next()?;
    (found.next().is_none() && c.count > 0 && c.parent != [0; 4]).then_some(c)
}

/// Only the part the title cannot handle. The last dollar keeps a live
/// inventory stack, as it does for the other accounts.
pub(super) fn change(balance: i64, ask: Ask) -> Option<i64> {
    match ask {
        Ask::Income(amount) if balance.saturating_add(i64::from(amount)) > NATIVE => {
            Some((LIMIT - balance).max(0).min(i64::from(amount)))
        }
        Ask::Charge(price) if balance >= NATIVE => Some(-i64::from(price).min(balance - 1)),
        _ => None,
    }
}

/// Re-read both items before modifying the one count. The transaction
/// guard is held by start/tick. Never credit a second account on failure.
///
/// # Safety
/// As shopmoney::start, on the active inventory's game thread.
pub(super) unsafe fn apply(image: usize, inventory: u32, c: Item, delta: i64) -> bool {
    let Some(updated) = c.count.checked_add(delta) else {
        return false;
    };
    if updated < 1 || (delta > 0 && updated > LIMIT) || c.id != CASH || delta == 0 {
        return false;
    }
    // SAFETY: both reads use the current inventory. The count must
    // still match under the title's command lock at the point of change.
    unsafe {
        let Some(parent) = crate::shop::get_item(image, inventory, c.parent) else {
            return false;
        };
        let Some(current) = crate::shop::get_item(image, inventory, c.guid) else {
            return false;
        };
        if parent.id != ID
            || parent.guid != c.parent
            || current.guid != c.guid
            || current.id != CASH
            || current.slot != c.slot
            || current.parent != c.parent
            || current.count != c.count
            || cell_for_cash(image, inventory, &c, Some(updated)).is_none()
        {
            return false;
        }
    }
    tracing::info!(
        "money: BuckMe {} -> {} ({})",
        money(c.count),
        money(updated),
        money(delta)
    );
    true
}

/// The game clamps a large BuckMe stack on load. Remember the actual item
/// and balance with the rest of each save sample, never as spendable credit.
/// Use both GUIDs so a replacement account cannot inherit the old balance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    account: [u32; 4],
    stack: [u32; 4],
    balance: i64,
}

fn key(g: [u32; 4]) -> String {
    format!("{:08x}{:08x}{:08x}{:08x}", g[0], g[1], g[2], g[3])
}

fn parse_key(text: &str) -> Option<[u32; 4]> {
    if text.len() != 32 || !text.is_ascii() {
        return None;
    }
    let mut out = [0; 4];
    for (i, word) in out.iter_mut().enumerate() {
        *word = u32::from_str_radix(&text[i * 8..i * 8 + 8], 16).ok()?;
    }
    (out[0] == 0x8000_0000).then_some(out)
}

impl Snapshot {
    fn line(self) -> String {
        format!(
            "buckme {} {} {}",
            self.balance,
            key(self.account),
            key(self.stack)
        )
    }

    /// Only match a saved total when the *entire* discrepancy is explained
    /// by one clamp. An already restored stack cannot be credited twice.
    pub(crate) fn matched(lines: &[String], saved: i64, loaded: i64) -> Option<Self> {
        let mut entries = crate::modsave::tagged(lines, "buckme");
        let words = entries.next()?;
        if entries.next().is_some() || words.len() != 3 {
            return None;
        }
        let balance: i64 = words[0].parse().ok()?;
        if !(NATIVE + 1..=LIMIT).contains(&balance)
            || saved < balance
            || saved.checked_sub(loaded)? != balance - NATIVE
        {
            return None;
        }
        Some(Self {
            account: parse_key(words[1])?,
            stack: parse_key(words[2])?,
            balance,
        })
    }

    fn target(self, all: &[Item]) -> Option<Item> {
        let mut items = all
            .iter()
            .filter(|c| c.parent == self.account && c.id == CASH);
        let c = *items.next()?;
        (items.next().is_none() && c.guid == self.stack && c.count == NATIVE).then_some(c)
    }

    /// # Safety
    /// Called once on the script thread for the validated slot at load.
    pub(crate) unsafe fn restore(self, image: usize, inventory: u32, all: &[Item]) -> bool {
        let Some(c) = self.target(all) else {
            return false;
        };
        // SAFETY: apply also verifies the actual account type and current
        // guid, slot, parent and count before replacing the count.
        unsafe { apply(image, inventory, c, self.balance - NATIVE) }
    }
}

/// # Safety
/// Called on the script thread with a single idle inventory sample.
pub(crate) unsafe fn sample(image: usize, inventory: u32, all: &[Item]) -> Option<String> {
    let mut checked = Vec::new();
    let mut out = None;
    for c in all
        .iter()
        .filter(|c| c.id == CASH && (NATIVE + 1..=LIMIT).contains(&c.count))
    {
        if checked.contains(&c.parent) {
            continue;
        }
        checked.push(c.parent);
        // SAFETY: GUIDs from this inventory sample only. Edited stacks may
        // number in the hundreds, so look up each parent just once.
        let Some(parent) = (unsafe { crate::shop::get_item(image, inventory, c.parent) }) else {
            continue;
        };
        if parent.id != ID || parent.guid != c.parent {
            continue;
        }
        if out.is_some()
            || all
                .iter()
                .filter(|v| v.parent == c.parent && v.id == CASH)
                .count()
                != 1
        {
            return None;
        }
        out = Some(
            Snapshot {
                account: c.parent,
                stack: c.guid,
                balance: c.count,
            }
            .line(),
        );
    }
    out
}

#[cfg(test)]
mod save_tests {
    use super::*;

    #[test]
    fn exact_clamp_match_only_for_the_same_single_cash_stack() {
        let s = Snapshot {
            account: [0x8000_0000, 0, 4, 5],
            stack: [0x8000_0000, 0, 6, 7],
            balance: 999_522_300,
        };
        let lines = [s.line()];
        assert_eq!(
            Snapshot::matched(&lines, 1_975_027_990, 975_905_690),
            Some(s)
        );
        assert_eq!(Snapshot::matched(&lines, 1_975_027_990, 975_905_689), None);
        assert_eq!(
            Snapshot::matched(&lines, 1_975_027_990, 1_975_027_990),
            None
        );
        assert_eq!(
            Snapshot::matched(&[s.line(), s.line()], 1_975_027_990, 975_905_690),
            None
        );
        assert_eq!(
            Snapshot::matched(
                &[Snapshot {
                    balance: LIMIT + 1,
                    ..s
                }
                .line()],
                LIMIT + 1,
                NATIVE
            ),
            None
        );
        let item = Item {
            id: CASH,
            parent: s.account,
            guid: s.stack,
            count: NATIVE,
            slot: 1,
        };
        assert!(s.target(&[item]).is_some());
        assert!(s.target(&[item, item]).is_none());
        assert!(
            s.target(&[Item {
                count: s.balance,
                ..item
            }])
            .is_none()
        );
        assert!(
            s.target(&[Item {
                guid: s.account,
                ..item
            }])
            .is_none()
        );
        assert!(
            s.target(&[Item {
                parent: s.stack,
                ..item
            }])
            .is_none()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckme_credits_only_available_room_and_never_cuts_an_existing_balance() {
        assert_eq!(change(100, Ask::Income(399_900)), None);
        assert_eq!(change(NATIVE, Ask::Income(2_100_000)), Some(2_100_000));
        assert_eq!(change(999_999_990, Ask::Income(u32::MAX)), Some(10));
        assert_eq!(change(LIMIT, Ask::Income(1)), Some(0));
        assert_eq!(change(LIMIT + 10, Ask::Income(1)), Some(0));
        assert_eq!(change(LIMIT, Ask::Charge(2_100_000)), Some(-2_100_000));
        assert_eq!(change(500_000, Ask::Charge(1_000_000)), Some(-499_999));
    }

    #[test]
    fn buckme_rejects_wallet_ambiguous_and_unverified_stacks() {
        let c = Item {
            guid: [1; 4],
            id: CASH,
            parent: [2; 4],
            slot: 1,
            count: 500_000,
        };
        let mut p = Purse {
            mine: vec![c],
            ids: vec![(c.parent, ID)],
            wallet: None,
            into: vec![c],
            confirmed: true,
            pocket: 0,
            crowded: vec![],
        };
        assert_eq!(account(&p).unwrap().guid, c.guid);
        p.confirmed = false;
        assert!(account(&p).is_none());
        p.confirmed = true;
        p.wallet = Some(c.guid);
        assert!(account(&p).is_none());
        p.wallet = None;
        p.mine.push(Item { guid: [3; 4], ..c });
        assert!(account(&p).is_none());
        p.mine.pop();
        p.ids[0].1 = 0x3389_4998;
        assert!(account(&p).is_none());
    }
}
