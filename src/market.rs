//! Fly & Float and Palma Realty. Only catalog IDs cross the command boundary. All payments
//! use the same verified game inventory and save history as the dealerships.
use super::{INVENTORY_ID_FROM_PED, ORIGINAL, call};
use crate::{
    modaddr::Addr,
    modsave,
    shop_events::{command, reply},
    shopmoney,
    shoprooms::pickup,
};
use std::{
    collections::BTreeMap,
    sync::{LazyLock, Mutex, atomic::Ordering},
};
#[derive(Clone, Copy)]
pub(crate) struct Offer {
    pub id: &'static str,
    pub kind: &'static str,
    pub(crate) name: &'static str,
    pub(crate) price: u32,
    rate: u32,
    pub point: [f32; 4],
    pub inside: Option<[f32; 4]>,
}
pub(crate) static OFFERS: LazyLock<Vec<Offer>> = LazyLock::new(|| {
    include_str!("offers.txt")
        .lines()
        .map(|line| {
            let c: Vec<_> = line.split('|').collect();
            let v = |i: usize| c[i].parse::<f32>().unwrap();
            Offer {
                id: c[0],
                kind: c[1],
                name: c[2],
                price: c[3].parse().unwrap(),
                rate: c[4].parse().unwrap(),
                point: [v(5), v(6), v(7), if c.len() > 8 { v(8) } else { 0. }],
                inside: (c.len() == 13).then(|| [v(9), v(10), v(11), v(12)]),
            }
        })
        .collect()
});
type Assets = BTreeMap<&'static str, i64>;
static OWN: Mutex<Assets> = Mutex::new(BTreeMap::new());
fn offer(id: &str) -> Option<Offer> {
    OFFERS.iter().copied().find(|o| o.id == id)
}
pub(crate) fn save_lines() -> Vec<String> {
    OWN.lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(id, t)| format!("asset1 {id} {t}"))
        .collect()
}
fn decode(lines: &[String]) -> Assets {
    lines
        .iter()
        .filter_map(|line| {
            let mut w = line.split_ascii_whitespace();
            if w.next()? != "asset1" {
                return None;
            }
            let o = offer(w.next()?)?;
            let t = w.next()?.parse::<i32>().ok()?;
            (t > 0).then_some((o.id, i64::from(t)))
        })
        .collect()
}
pub(crate) fn restore(lines: &[String]) {
    *OWN.lock().unwrap_or_else(|e| e.into_inner()) = decode(lines);
}
fn earnings(o: Offer, since: i64, now: i64) -> (u32, i64) {
    let days = ((now - since) / 86400).clamp(0, 30);
    (o.rate * days as u32, since + days * 86400)
}
fn snapshot(assets: &Assets, g: u64, epoch: i64) -> String {
    let mut s = format!("market|{g}");
    for &o in OFFERS.iter() {
        let due = assets.get(o.id).map_or(0, |t| earnings(o, *t, epoch).0);
        let [x, y, z, _] = o.point;
        s.push_str(&format!(
            "|{},{},{},{},{},{},{},{x},{y},{z}",
            o.id,
            o.kind,
            o.name,
            o.price,
            u8::from(assets.contains_key(o.id)),
            o.rate,
            due
        ));
    }
    s
}
struct Payment {
    ticket: u64,
    generation: u64,
    offer: Offer,
    time: i64,
    income: u32,
}
static PENDING: Mutex<Option<Payment>> = Mutex::new(None);
pub(crate) fn result(msg: &str) {
    reply(format!("result|{msg}"))
}
fn validate(op: &str, o: Offer, assets: &Assets, epoch: i64) -> Result<(u32, i64), &'static str> {
    match (op, assets.get(o.id)) {
        ("buy", Some(_)) => Err("Already owned"),
        ("buy", None) if o.kind == "Plane" && !assets.contains_key("northern") => {
            Err("Buy the hangar in Palma Realty first")
        }
        ("buy", None) => Ok((0, epoch)),
        ("collect", Some(&t)) => {
            let p = earnings(o, t, epoch);
            if p.0 == 0 {
                Err("No income available")
            } else {
                Ok(p)
            }
        }
        _ => Err("Unavailable"),
    }
}
// SAFETY: called only by buy_tick inside a live script callback.
pub(crate) unsafe fn tick(image: usize, now: u64) -> bool {
    let Ok(mut pending) = PENDING.try_lock() else {
        return true;
    };
    let g = modsave::generation();
    if let Some(p) = pending.as_ref() {
        let Some(out) = shopmoney::take(p.ticket) else {
            return true;
        };
        let ok = if p.income == 0 {
            out.charged()
        } else {
            out.state != Some(6) && out.delta() == i64::from(p.income)
        };
        tracing::info!(
            "market {} save {} delta {} verified {}",
            p.offer.id,
            p.generation,
            out.delta(),
            ok
        );
        if !modsave::ready() || g != p.generation {
            result("Save changed. Check balance")
        } else if ok {
            OWN.lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(p.offer.id, p.time);
            result(if p.income == 0 {
                "Purchase complete"
            } else {
                "Income collected"
            });
        } else if out.delta() != 0 {
            result("Check balance before retrying")
        } else {
            result(&out.why())
        }
        *pending = None;
        return true;
    }
    let Some(s) = command() else { return false };
    if !modsave::ready() {
        result("Waiting for story save");
        return false;
    }
    let clock = image + Addr(0x3cd_3220);
    if clock == 0 {
        result("Clock unavailable");
        return false;
    }
    let epoch = i64::from(unsafe { call(clock, &[]) }[0] as i32);
    let assets = OWN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if s == "list" {
        reply(snapshot(&assets, g, epoch));
        return false;
    }
    let parts: Vec<_> = s.split('|').collect();
    let [op, slot, id] = parts.as_slice() else {
        return false;
    };
    if slot.parse::<u64>() != Ok(g) || epoch <= 0 {
        result("Refresh the catalog");
        return false;
    }
    let Some(o) = offer(id) else {
        result("Unknown listing");
        return false;
    };
    let handler = ORIGINAL.load(Ordering::Acquire);
    if handler == 0 || image + pickup::IN_CAR == 0 {
        result("Unavailable");
        return false;
    }
    unsafe {
        let me = call(handler, &[]);
        if me[0] == 0 || call(image + pickup::IN_CAR, &[me[0], me[1], 1, 0, 0])[0] & 255 != 0 {
            result("Return on foot");
            return false;
        }
        if *op == "use" && assets.contains_key(o.id) {
            if !pickup::request(o, g, now) {
                result("Pickup unavailable")
            }
            return false;
        }
        let (income, time) = match validate(op, o, &assets, epoch) {
            Ok(v) => v,
            Err(e) => {
                result(e);
                return false;
            }
        };
        let inv = call(image + INVENTORY_ID_FROM_PED, &me[..2])[0] as u32;
        if !shopmoney::inventory_ready(image, inv) {
            result("Inventory unavailable");
            return false;
        }
        let ask = if income > 0 {
            shopmoney::Ask::Income(income)
        } else {
            shopmoney::Ask::Charge(o.price)
        };
        match shopmoney::start(image, inv, ask, "Vice apps") {
            Ok(ticket) => {
                *pending = Some(Payment {
                    ticket,
                    generation: g,
                    offer: o,
                    time,
                    income,
                });
                true
            }
            Err(e) => {
                result(&e);
                false
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_and_saves() {
        let mut a = Assets::new();
        for o in OFFERS.iter() {
            assert!(a.insert(o.id, 111).is_none());
            assert_eq!(o.inside.is_some(), o.kind == "Home");
            assert!(o.price > 0 && o.point.iter().all(|v| v.is_finite()));
        }
        assert_eq!(a.len(), 20);
        assert!(snapshot(&a, 77, 99999999).len() < 4000);
        assert_eq!(
            decode(
                &a.keys()
                    .map(|id| format!("asset1 {id} 111"))
                    .collect::<Vec<_>>()
            ),
            a
        );
        assert!(decode(&["asset1 bogus 123".into(), "asset1 dodo -4".into()]).is_empty());
    }
    #[test]
    fn purchase_rules() {
        let mut a = Assets::new();
        let p = offer("dodo").unwrap();
        assert!(validate("buy", p, &a, 11).is_err());
        a.insert("northern", 10);
        assert_eq!(validate("buy", p, &a, 11), Ok((0, 11)));
        a.insert(p.id, 11);
        assert!(validate("buy", p, &a, 12).is_err());
        let b = offer("coffee").unwrap();
        a.insert(b.id, 100);
        assert!(validate("collect", b, &a, 86499).is_err());
        assert_eq!(validate("collect", b, &a, 173000), Ok((1800, 172900)));
        assert_eq!(
            earnings(b, 100, 100 + 33 * 86400),
            (27000, 100 + 30 * 86400)
        );
    }
}
