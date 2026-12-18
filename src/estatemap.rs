//! Fill gaps in the stock Garages map layer. Pool layout and handle
//! validation adapted from Leering's PandaMart v6 shopmap.rs and shopgoto.rs.
use super::{Addr, Mutex, call, estate_prices, place, read, read_u64, u32_at, u64_at};
use crate::shop::{
    INVENTORY_ID_FROM_PED,
    estates::{GARAGES, Garage},
};

const POOL: Addr = Addr(0x7bc_6828);
const ADD: Addr = Addr(0x44b_bfe0);
const SPRITE: Addr = Addr(0x44c_29c0);
const LABEL: Addr = Addr(0x44b_c690);
const ATTACH: Addr = Addr(0x44f_cb50);
const DETACH: Addr = Addr(0x450_a460);
const REMOVE: Addr = Addr(0x44c_2080);
const COUNT: Addr = Addr(0x3e8_a820);
const COSTS: Addr = Addr(0x3e8_d040);
const GARAGE: u32 = 0x79b23f08;
const PURCHASED: u32 = 0x9fb6c800;
const CLASS: u32 = 0xa7bce98f;
const GPS_CLASS: u32 = 0xe2c1401b;
const RESERVE: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    ForSale,
    Owned,
}
impl Status {
    fn presentation(self) -> (u32, u32) {
        // Both styles are in the stock Garages filter, group EC29399B.
        match self {
            Self::ForSale => (0xe87fc040, GARAGE),
            Self::Owned => (0xfa79d23f, PURCHASED),
        }
    }
}
#[derive(Clone, Copy)]
struct Pin {
    handle: u32,
    thread: u32,
    status: Status,
}
#[derive(Default)]
struct State {
    next: u64,
    since: u64,
    generation: u64,
    pins: [Option<Pin>; GARAGES.len()],
    prices: bool,
    warned: bool,
    last: Option<(usize, usize, usize)>,
}
struct Snapshot {
    entries: Vec<u8>,
    flags: Vec<u8>,
    stride: usize,
    mask: u32,
}
impl Snapshot {
    fn load(image: usize) -> Option<Self> {
        let pool = read_u64(image + POOL)? as usize;
        let h = read(pool, 0x38)?;
        let base = u64_at(&h, 0) as usize;
        let stride = u32_at(&h, 8) as usize;
        let capacity = u32_at(&h, 12) as usize;
        let mask = u32_at(&h, 0x30);
        if !(0x150..=0x1000).contains(&stride) || !(1..=20000).contains(&capacity) || mask == 0 {
            return None;
        }
        let flags = read(u64_at(&h, 0x28) as usize, capacity * 4)?;
        let entries = read(base, stride * capacity)?;
        Some(Self {
            entries,
            flags,
            stride,
            mask,
        })
    }
    fn live(&self, i: usize) -> bool {
        i < self.entries.len() / self.stride && u32_at(&self.flags, 4 * i) & self.mask == self.mask
    }
    fn matches(&self, h: u32) -> bool {
        let i = (h >> 8) as usize;
        self.live(i) && u32_at(&self.entries, i * self.stride + 0x140) == h
    }
    fn stock(&self, pins: &[Option<Pin>]) -> ([bool; GARAGES.len()], usize) {
        let mut present = [false; GARAGES.len()];
        let mut free: usize = 0;
        for (i, b) in self.entries.chunks_exact(self.stride).enumerate() {
            if !self.live(i) {
                free += 1;
                continue;
            }
            // Cached native label, sprite, property category and live handle,
            // verified against the game's garage markers in 1.0.2.1.
            let handle = u32_at(b, 0x140);
            // Routing to a garage temporarily reclassifies the same handle.
            if !matches!(u32_at(b, 0x110), CLASS | GPS_CLASS)
                || !matches!(u32_at(b, 0x100), GARAGE | PURCHASED)
                || pins.iter().flatten().any(|p| p.handle == handle)
            {
                continue;
            }
            if let Some(i) = GARAGES.iter().position(|g| g.label == u32_at(b, 0xc8)) {
                present[i] = true
            }
        }
        (present, free.saturating_sub(RESERVE).min(5))
    }
}
fn desired(stock: bool, quantity: u64, has_price: bool) -> Option<Status> {
    match (stock, quantity, has_price) {
        (false, 0, true) => Some(Status::ForSale),
        (false, 1, _) => Some(Status::Owned),
        _ => None,
    }
}

// SAFETY: all marker natives are invoked on the same long-lived script
// callback. Remove only handles we created on this thread, after a pool check.
unsafe fn create(image: usize, thread: u32, g: &Garage, status: Status) -> Option<Pin> {
    let (style, sprite) = status.presentation();
    let [xy, z] = place(g.entrance);
    unsafe {
        let handle = call(image + ADD, &[style as u64, xy, z])[0] as u32;
        if handle == 0 || handle == u32::MAX {
            return None;
        }
        let h = handle as u64;
        call(image + SPRITE, &[h, sprite as u64, 1]);
        call(image + LABEL, &[h, g.label as u64]);
        // The garage's story location key is also its property label.
        // Native location APIs take (location key, blip handle) and return void.
        if image + ATTACH != 0 && image + DETACH != 0 {
            call(image + ATTACH, &[g.label as u64, h]);
            tracing::info!(
                "estate map: requested location={:08x} handle={handle:x}",
                g.label
            );
        }
        tracing::info!(
            "estate map: {:?} item={:08x} handle={handle:x} sprite={sprite:08x} at {:?}",
            status,
            g.item,
            g.entrance
        );
        Some(Pin {
            handle,
            thread,
            status,
        })
    }
}
pub(super) unsafe fn tick(image: usize, thread: u32, me: [u64; 2], now: u64) {
    static STATE: std::sync::LazyLock<Mutex<State>> = std::sync::LazyLock::new(Default::default);
    let Ok(mut s) = STATE.try_lock() else { return };
    if now < s.next || !crate::modsave::ready() {
        return;
    }
    s.next = now + 1500;
    let generation = crate::modsave::generation();
    if s.generation != generation || s.since == 0 {
        s.since = now;
        s.generation = generation;
        s.last = None;
        s.prices = false;
        s.warned = false;
    }
    // SAFETY: title script callback with a valid player and loaded save.
    unsafe {
        let inv = call(image + INVENTORY_ID_FROM_PED, &me)[0] as u32;
        if inv == 0 || inv == u32::MAX {
            return;
        }
        if !s.prices {
            if let Some(n) = estate_prices::install(image) {
                tracing::info!("estate map: {n} supplemental garage prices installed");
                s.prices = true;
            } else if !s.warned {
                tracing::warn!("estate map: garage price table not ready, preserving stock data");
                s.warned = true;
            }
        }
        // Allow the game's own locations to populate first.
        if now - s.since < 4500 {
            return;
        }
        if [POOL, ADD, SPRITE, LABEL, REMOVE, COUNT, COSTS]
            .iter()
            .any(|&a| image + a == 0)
        {
            return;
        }
        let Some(pool) = Snapshot::load(image) else {
            return;
        };
        let (stock, mut budget) = pool.stock(&s.pins);
        let mut owned = 0;
        for (i, g) in GARAGES.iter().enumerate() {
            let qty = call(image + COUNT, &[inv as u64, g.item as u64, 0])[0];
            if qty > 1 {
                continue;
            }
            if qty == 1 {
                owned += 1
            }
            let has_price =
                qty == 0 && !stock[i] && call(image + COSTS, &[g.item as u64, 0])[0] as i32 > 0;
            let target = desired(stock[i], qty, has_price);
            if let Some(p) = s.pins[i] {
                if !pool.matches(p.handle) {
                    if image + DETACH != 0 {
                        call(image + DETACH, &[g.label as u64, p.handle as u64]);
                    }
                    s.pins[i] = None;
                } else {
                    if p.thread == thread && Some(p.status) != target {
                        if image + DETACH != 0 {
                            call(image + DETACH, &[g.label as u64, p.handle as u64]);
                        }
                        let mut cell = u64::from(p.handle);
                        call(image + REMOVE, &[&mut cell as *mut u64 as u64]);
                        if cell == 0 {
                            s.pins[i] = None;
                        }
                    }
                    // Removal is applied on the following frame.
                    continue;
                }
            }
            if let Some(status) = target
                && budget > 0
            {
                s.pins[i] = create(image, thread, g, status);
                budget -= 1;
            }
        }
        let totals = (
            stock.iter().filter(|&&b| b).count(),
            s.pins.iter().flatten().count(),
            owned,
        );
        if s.last != Some(totals) {
            tracing::info!(
                "estate map: stock={} added={} owned={}/{}",
                totals.0,
                totals.1,
                owned,
                GARAGES.len()
            );
            s.last = Some(totals);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_styles_preserve_native_and_fail_closed() {
        assert_eq!(desired(false, 0, true), Some(Status::ForSale));
        assert_eq!(desired(false, 1, true), Some(Status::Owned));
        assert_eq!(desired(true, 0, true), None);
        assert_eq!(desired(true, 1, true), None);
        assert_eq!(desired(false, 0, false), None);
        assert_eq!(desired(false, u64::MAX, true), None);
        assert_ne!(
            Status::ForSale.presentation().1,
            Status::Owned.presentation().1
        );
    }
    #[test]
    fn stock_dedup_and_recycled_handles() {
        let mut pool = Snapshot {
            entries: vec![0; 0x150 * 40],
            flags: vec![0; 40 * 4],
            stride: 0x150,
            mask: 1,
        };
        pool.flags[4] = 1;
        let g = GARAGES.iter().position(|g| g.item == 0x54b80379).unwrap();
        for (offset, n) in [
            (0xc8, GARAGES[g].label),
            (0x100, GARAGE),
            (0x110, CLASS),
            (0x140, 257),
        ] {
            let at = 0x150 + offset;
            pool.entries[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        assert!(pool.matches(257));
        assert!(!pool.matches(258));
        assert!(pool.stock(&[]).0[g]);
        let category = 0x150 + 0x110;
        pool.entries[category..category + 4].copy_from_slice(&GPS_CLASS.to_le_bytes());
        assert!(pool.stock(&[]).0[g]);
        pool.entries[category..category + 4].copy_from_slice(&0u32.to_le_bytes());
        assert!(!pool.stock(&[]).0[g]);
        pool.entries[category..category + 4].copy_from_slice(&CLASS.to_le_bytes());
        let mine = Some(Pin {
            handle: 257,
            thread: 7,
            status: Status::ForSale,
        });
        assert!(!pool.stock(&[mine]).0[g]);
        pool.flags[4] = 0;
        assert!(!pool.matches(257));
        assert!(!pool.stock(&[]).0[g]);
        pool.flags.fill(1);
        assert_eq!(pool.stock(&[]).1, 0);
    }
}
