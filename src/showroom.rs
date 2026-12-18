//! Vice All you Can Buy order receiver. VISE writes a single atomic
//! storage value. Only v1 is a purchase. Inspection uses a separate parser.
use super::*;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::OnceLock as Once;
use std::sync::atomic::AtomicU32 as Key;
use std::time::{Duration, SystemTime};

pub(crate) const DESKS: [[f32; 3]; 4] = [
    [-588., 1477.14, 3.07],
    [-1648.77, -1727.06, 5.31],
    [-1627.09, -1795.04, 5.33],
    [-1625.10, -1876.80, 5.30],
];
const SITES: [[f32; 3]; 4] = [
    [-587.6, 1457., 5.],
    [-1646.2, -1745.4, 5.5],
    [-1638.5, -1787.7, 5.6],
    [-1625.10, -1876.80, 5.30],
];
pub(crate) use crate::catalog::{MOTORCYCLES, STOCK};
static ACTIVE: Key = Key::new(0);
static RESULT: Mutex<Option<(Instant, String)>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(0);

pub(crate) fn report(text: String) {
    tracing::info!("showroom: {text}");
    *RESULT.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), text));
}

pub(super) fn display(now: u64) {
    static REFRESH: AtomicU64 = AtomicU64::new(0);
    if now < REFRESH.load(Ordering::Relaxed) {
        return;
    }
    REFRESH.store(now + 180, Ordering::Relaxed);
    let line = {
        let Ok(mut state) = RESULT.try_lock() else {
            return;
        };
        let Some((at, text)) = &*state else {
            drop(state);
            crate::hud::show(IMAGE.load(Ordering::Acquire), None);
            return;
        };
        if at.elapsed() > Duration::from_secs(7) {
            *state = None;
            None
        } else {
            Some(text.clone())
        }
    };
    crate::hud::show(IMAGE.load(Ordering::Acquire), line);
}

pub(super) fn active(key: u32) -> bool {
    key != 0 && ACTIVE.load(Ordering::Acquire) == key
}
pub(super) fn finish(key: u32, parked: bool, text: &str) {
    if ACTIVE
        .compare_exchange(key, 0, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    if parked {
        let name = menu::catalog()
            .iter()
            .find(|e| e.key == key)
            .map(menu::shown)
            .unwrap_or_else(|| "Vehicle".into());
        report(format!(
            "{name} is in your garage. Request it from My Vehicles."
        ));
    } else {
        report(text.to_owned());
    }
}

fn parse(s: &str) -> Option<(u64, usize, &str, u32)> {
    let mut fields = s
        .trim()
        .strip_prefix("{\"order\":\"v1|")?
        .strip_suffix("\"}")?
        .split('|');
    let seq = fields.next()?.parse::<u64>().ok()?;
    let site = fields.next()?.parse::<usize>().ok()?.checked_sub(1)?;
    let model = fields.next()?;
    let price = fields.next()?.parse::<u32>().ok()?;
    if fields.next().is_some() || seq == 0 || price == 0 || !STOCK.get(site)?.contains(&model) {
        return None;
    }
    Some((seq, site, model, price))
}

pub(crate) fn nearby(site: usize, [x, y, z]: [f32; 3]) -> bool {
    let [a, b, c] = SITES[site];
    if site == 3 {
        return (x - a).hypot(y - b) <= 24. && (z - c).abs() <= 4.;
    }
    let [dx, dy, dz] = DESKS[site];
    ((x - a).powi(2) + (y - b).powi(2) <= 22. * 22. && (z - c).abs() <= 7.)
        || ((x - dx).powi(2) + (y - dy).powi(2) <= 32. * 32. && (z - dz).abs() <= 4.)
}

struct Inbox {
    path: PathBuf,
    last: SystemTime,
    serial: u64,
    cooldown: Option<Instant>,
}

impl Inbox {
    fn receive(&mut self) -> Option<(usize, String, u32)> {
        let meta = std::fs::metadata(&self.path).ok()?;
        let stamp = meta.modified().ok()?;
        if stamp <= self.last || meta.len() > 160 {
            return None;
        }
        let s = std::fs::read_to_string(&self.path).ok()?;
        self.last = stamp;
        let (seq, site, model, price) = parse(&s)?;
        if seq <= self.serial || stamp.elapsed().ok()? > Duration::from_secs(3) {
            return None;
        }
        self.serial = seq;
        if self
            .cooldown
            .is_some_and(|t| t.elapsed() < Duration::from_secs(8))
        {
            return None;
        }
        self.cooldown = Some(Instant::now());
        Some((site, model.to_owned(), price))
    }
}

// Only consume orders on the script thread while the purchase queue is idle.
pub(super) unsafe fn dispatch(image: usize, now: u64) -> bool {
    if now < NEXT.load(Ordering::Relaxed) || !crate::modaddr::in_dll() {
        return false;
    }
    NEXT.store(now + 250, Ordering::Relaxed);
    static BOX: Once<Option<Mutex<Inbox>>> = Once::new();
    let Some(inbox) = BOX.get_or_init(|| {
        let path = std::env::current_exe()
            .ok()?
            .parent()?
            .join("scripts/.data/vice_all_you_can_buy.json");
        tracing::info!("showroom: ready, {}", path.display());
        Some(Mutex::new(Inbox {
            path,
            last: SystemTime::now(),
            serial: 0,
            cooldown: None,
        }))
    }) else {
        return false;
    };
    let order = inbox.try_lock().ok().and_then(|mut q| q.receive());
    let Some((site, model, price)) = order else {
        return false;
    };
    let Some(key) = spec_item_of(&model) else {
        return false;
    };
    if !crate::modsave::ready()
        || !menu::catalog().iter().any(|e| e.key == key)
        || menu::vehicle_price(key) != Some(price)
        || ACTIVE.load(Ordering::Acquire) != 0
    {
        report("Purchase unavailable. Check your save and price.".into());
        return true;
    }
    // SAFETY: script-thread context from buy_tick. Reuse the game's normal
    // player/coordinate queries and the garage and funds checks.
    unsafe {
        let me = call(ORIGINAL.load(Ordering::Acquire), &[]);
        if me[0] == 0 && me[1] == 0 {
            return true;
        }
        let pos = call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]);
        let xyz = [
            f32::from_bits(pos[0] as u32),
            f32::from_bits((pos[0] >> 32) as u32),
            f32::from_bits(pos[1] as u32),
        ];
        if !nearby(site, xyz) || price_of(image, key) != Some(price) {
            report("Location or price changed. Order cancelled.".into());
            return true;
        }
        tracing::info!(
            "showroom: confirmed site {} model {model} price {price}",
            site + 1
        );
        ACTIVE.store(key, Ordering::Release);
        if !prepay_start(image, key) {
            finish(key, false, "Purchase unavailable.");
        } else if !PREPAY
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|t| t.0 == key)
        {
            finish(key, false, &menu::status_text());
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dealer_order_validation() {
        assert_eq!(
            parse(r#"{"order":"v1|1|2|primo|1800"}"#),
            Some((1, 1, "primo", 1800))
        );
        for bad in [
            "0|2|primo|1",
            "1|0|primo|1",
            "1|4|primo|1",
            "1|1|primo|1",
            "1|2|primo|0",
            "1|1|comet7|55|44",
        ] {
            assert!(parse(&format!("{{\"order\":\"v1|{bad}\"}}")).is_none());
        }
        for (i, site) in SITES.into_iter().enumerate() {
            assert!(nearby(i, site));
            assert!(!nearby(i, SITES[(i + 1) % SITES.len()]));
            for &model in STOCK[i] {
                assert!(spec_item_of(model).is_some());
                for dealer in 0..STOCK.len() {
                    let msg = format!("{{\"order\":\"v1|1|{}|{model}|100\"}}", dealer + 1);
                    assert_eq!(
                        parse(&msg).is_some(),
                        STOCK[dealer].contains(&model),
                        "{model} sold at wrong dealership"
                    );
                }
            }
        }
    }
    #[test]
    fn motorcycle_orders_require_a_dealer_that_sells_the_model() {
        for (model, sites) in [
            ("sanchez", &[2][..]),
            ("carbonrs", &[1][..]),
            ("zombieb", &[3][..]),
            ("esskey", &[1, 2][..]),
            ("double", &[1, 2][..]),
            ("cliffhanger", &[2, 3][..]),
            ("fcr", &[1, 3, 4][..]),
        ] {
            for site in 1..=STOCK.len() {
                let msg = format!("{{\"order\":\"v1|42|{site}|{model}|7200\"}}");
                assert_eq!(parse(&msg).is_some(), sites.contains(&site));
            }
        }
        for (i, branch) in STOCK.iter().enumerate() {
            let count = branch
                .iter()
                .filter(|model| MOTORCYCLES.contains(model))
                .count();
            assert_eq!(count, [4, 5, 4, 1][i]);
            let unique = branch.iter().collect::<std::collections::BTreeSet<_>>();
            assert_eq!(unique.len(), branch.len());
        }
    }
    #[test]
    fn dealer_no_replay() {
        let path = std::env::temp_dir().join(format!("showroom-test-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"order":"v1|23|1|cypher|1000"}"#).unwrap();
        let mut inbox = Inbox {
            path: path.clone(),
            last: SystemTime::now(),
            serial: 0,
            cooldown: None,
        };
        assert_eq!(inbox.receive(), None);
        inbox.last = SystemTime::UNIX_EPOCH;
        assert_eq!(inbox.receive(), Some((0, "cypher".into(), 1000)));
        assert_eq!(inbox.receive(), None);
        inbox.last = SystemTime::UNIX_EPOCH;
        inbox.cooldown = None;
        assert_eq!(inbox.receive(), None);
        std::fs::remove_file(path).unwrap();
    }
}
