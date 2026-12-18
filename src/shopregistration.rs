//! Persistent registration belongs to the inventory item. My Vehicles can
//! instantiate a new physical vehicle on each delivery or garage visit.
use super::{Addr, Item, call, children, get_item, vehicle_data};
use std::sync::atomic::{AtomicU64, Ordering};

// The game's registration and subsequent storage of the same moped
// (15:36:53 and 15:39:15, play-1209-1032). The +0x24 word in the attached
// vehicle data was 0x860 active and 0x60 stored. The equip *request's*
// +0x24 byte is independent and must never change on an existing purchase.
pub(super) const PARKED: u32 = 0x60;
const PERSONAL: u32 = 0x860;
pub(super) const IS_PERSONAL: Addr = Addr(0x3e8_a6a0);
const IS_STOLEN: Addr = Addr(0x4a8_a8a0);
const SET_OWNED: Addr = Addr(0x4a9_35a0);
const SET_STOLEN: Addr = Addr(0x4a9_3af0);
const ITEM_IN_SLOT: Addr = Addr(0x4a8_2780);
const REMOVE_MOD_ITEM: Addr = Addr(0x4a8_cf40);
const TRACKER_SLOT: u32 = super::joaat(b"tracker");
const ADVANCED_TRACKER: u32 = super::joaat(b"advanced_tracker");
static PURCHASES: AtomicU64 = AtomicU64::new(0);

type Guid = [u32; 4];
type Data = [u64; 14];

/// This is the existing shop serial scheme, including purchases on old saves.
pub(super) fn serial(low: u32) -> u32 {
    low ^ 0x5bd1_e995
}

/// # Safety
/// As shop::buy_next, after the game has acknowledged the garage move.
pub(super) unsafe fn parked(image: usize, inv: u32, item: Guid, spec: u32) {
    PURCHASES.fetch_add(1, Ordering::Relaxed);
    // SAFETY: the purchase just checked the item and slot in this inventory.
    if let Some(d) = unsafe { vehicle_data(image, inv, item) } {
        tracing::info!(
            "shop registration: parked {:08x}:{:08x} spec {spec:08x} serial {:08x} flags {:08x}",
            item[2],
            item[3],
            d[2] >> 32,
            d[4] >> 32
        );
    } else {
        tracing::warn!(
            "shop registration: no data after parking {:08x}:{:08x}",
            item[2],
            item[3]
        );
    }
}

#[derive(Clone, Copy)]
struct Purchase {
    item: Item,
    model: u64,
    property: u32, // zero only for a personal vehicle
    legacy: bool,
}

// The stock Pumper has a different world model from its inventory spec.
pub(super) fn same_model(spec: u32, expected: u64, model: u64) -> bool {
    expected == model || (spec == 0xf6e3_5ff6 && model == 0x9f17_4535_f077_6a5b)
}

impl Purchase {
    /// Verify the exact item and its own serial, not just the spec. A player
    /// can own two of the same model and drive a third off the street.
    fn matches(&self, item: Item, d: &Data) -> bool {
        let id = serial(item.guid[3]);
        item.guid == self.item.guid
            && item.guid[0] == 0x8000_0000
            && item.guid[2..] != [0; 2]
            && item.id == self.item.id
            && item.count == 1
            && item.parent == self.item.parent
            && item.slot == self.item.slot
            && id != 0
            && (d[2] >> 32) as u32 == id
            && d[5] as u32 == self.property
            && (self.property == 0 || (d[1] >> 32) as u32 == item.slot)
    }

    // The inventory names the fire truck "firetruk". The stock Pumper
    // observed in the world is firetruk2. Still require both GUID words.
    fn has_model(&self, model: u64) -> bool {
        same_model(self.item.id, self.model, model)
    }

    // Some game handles have different leading words than script GUIDs.
    // Use both serial words, within the player's current inventory.
    fn tied(&self, item: Guid, model: u64) -> bool {
        self.has_model(model) && self.item.guid[2..] == item[2..]
    }

    unsafe fn current(&self, image: usize, inv: u32) -> Option<Data> {
        // SAFETY: on the script thread, re-read both records before writing.
        unsafe {
            let item = get_item(image, inv, self.item.guid)?;
            let data = vehicle_data(image, inv, item.guid)?;
            self.matches(item, &data).then_some(data)
        }
    }
}

// Only the old empty record or its observed active/loaded states qualify.
// Preserve the entire build key, owner, original preset, repair bill and
// every unrelated field. Unknown states (including impound) stay untouched.
fn upgrade(mut data: Data, personal: bool) -> Option<Data> {
    let flags = match (personal, (data[4] >> 32) as u32) {
        (false, 0 | 0x20) => PARKED,
        (true, 0x800 | 0x820) => PERSONAL,
        _ => return None,
    };
    data[4] = (data[4] & 0xffff_ffff) | u64::from(flags) << 32;
    Some(data)
}

// Euroform refused the purchased Itali RSX even with a good serial and
// IS_VEHICLE_STOLEN false. Its stock build still carried ADVANCED_TRACKER.
// Check the slot on each delivery poll, since a factory preset (D10) can
// restore the item after the first pass. Never strip a different upgrade.
#[derive(Default)]
struct Tracker {
    last: Option<u32>,
    attempts: u8,
}

impl Tracker {
    fn check(&mut self, read: impl Fn() -> u32, remove: impl FnOnce(u32)) -> Option<(u32, u32)> {
        let before = read();
        let changed = self.last.replace(before) != Some(before);
        if before != ADVANCED_TRACKER || !changed || self.attempts >= 2 {
            return None;
        }
        self.attempts += 1;
        remove(before);
        let after = read();
        self.last = Some(after);
        Some((before, after))
    }
}

#[derive(Default)]
pub(crate) struct Watch {
    inventory: u32,
    revision: u64,
    next_scan: u64,
    cars: Vec<Purchase>,
    attempted: Vec<Guid>,
    pending: Option<(Purchase, u64, u64)>,
    live: Vec<([u64; 2], Guid, u32, Tracker)>,
}

impl Watch {
    pub(crate) fn empty(&self) -> bool {
        self.cars.is_empty()
    }

    pub(crate) fn tracks(&self, model: u64) -> bool {
        self.cars.iter().any(|p| p.has_model(model))
    }

    unsafe fn consider(&mut self, image: usize, inv: u32, item: Item, property: u32) {
        let Some(model) = crate::shoprooms::vehicle_model(item.id) else {
            return;
        };
        let mut car = Purchase {
            item,
            model,
            property,
            legacy: false,
        };
        // SAFETY: item retrieved from the player's vehicle containers.
        if let Some(d) =
            unsafe { vehicle_data(image, inv, item.guid) }.filter(|d| car.matches(item, d))
        {
            car.legacy = upgrade(d, property == 0).is_some();
            self.cars.push(car);
        }
    }

    /// # Safety
    /// On the delivery script thread, with this player's current inventory.
    pub(crate) unsafe fn refresh(
        &mut self,
        image: usize,
        inv: u32,
        generation: u64,
        now: u64,
        personal: &[Item],
    ) {
        if self.inventory != inv {
            *self = Self {
                inventory: inv,
                ..Default::default()
            };
        }
        let revision = PURCHASES.load(Ordering::Relaxed);
        // SAFETY: by contract, for this save only. Inspect player garages,
        // never the identical ambient garage in the neighbouring container.
        unsafe {
            if now >= self.next_scan || self.revision != revision {
                self.next_scan = now + 30_000;
                self.revision = revision;
                self.cars.clear();
                for collection in [
                    Some(super::properties()),
                    super::second_collection(image, inv),
                ]
                .into_iter()
                .flatten()
                {
                    for property in children(image, inv, collection) {
                        for holder in children(image, inv, property.guid) {
                            if holder.slot != super::joaat(b"slotid_garage_container") {
                                continue;
                            }
                            for garage in children(image, inv, holder.guid) {
                                let Some(n) = super::player_bays(holder.slot, &garage) else {
                                    continue;
                                };
                                for item in children(image, inv, garage.guid) {
                                    if property.id != 0
                                        && item.parent == garage.guid
                                        && super::VEHICLE_SLOTS[..n].contains(&item.slot)
                                    {
                                        self.consider(image, inv, item, property.id);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // The phone and the valet both use the game's native delivery.
            // Refresh that small list every pass, including after a reload.
            let old = self.cars.len();
            self.cars
                .retain(|p| p.property != 0 && !personal.iter().any(|i| i.guid == p.item.guid));
            let storage = super::personal_storage();
            for &item in personal {
                if item.parent == storage {
                    self.consider(image, inv, item, 0);
                }
            }
            if self.cars.len() < old {
                self.next_scan = 0;
            }
            // Only purchases whose item, model, garage slot and serial match
            // can arm a newly requested delivery. Never infer one at load.
            self.live.retain(|&(_, guid, property, _)| {
                self.cars
                    .iter()
                    .any(|c| c.item.guid == guid && c.property == property)
            });
            if let Some((car, sent, start)) = self.pending {
                if sent != 0
                    && now < start + 10_000
                    && crate::shopmoney::request_end(image, inv, sent)
                        .is_some_and(|(state, _)| !matches!(state, 5 | 6))
                {
                    return;
                }
                self.pending = None;
                let g = car.item.guid;
                let flags = vehicle_data(image, inv, g).map(|d| d[4] >> 32);
                tracing::info!(
                    "shop registration: recheck {:08x}:{:08x} request {sent:#x} flags {flags:x?}",
                    g[2],
                    g[3]
                );
            }
            // No competing purchase or stale save. One legacy data request
            // per pass and at most once per item per load, never an add/move.
            if !super::BUY.try_lock().is_ok_and(|b| b.is_none()) || image + IS_PERSONAL == 0 {
                return;
            }
            for &car in &self.cars {
                let g = car.item.guid;
                if !car.legacy || self.attempted.contains(&g) {
                    continue;
                }
                let Some(data) = car.current(image, inv) else {
                    continue;
                };
                let Some(updated) = upgrade(data, car.property == 0) else {
                    continue;
                };
                let key = [g[0], g[1], g[2], g[3], 0, 0, 0, 0];
                let active = call(image + IS_PERSONAL, &[u64::from(inv), key.as_ptr() as u64])[0]
                    & 0xff
                    != 0;
                if active != (car.property == 0)
                    || !crate::modsave::ready()
                    || crate::modsave::generation() != generation
                {
                    continue;
                }
                let block = Box::leak(Box::new(updated));
                let req = super::equip_struct(g, active, block.as_ptr() as u64);
                let sent = call(image + super::EQUIP_REQUEST, &[u64::from(inv), req as u64])[0]
                    & 0xffff_ffff;
                self.attempted.push(g);
                self.pending = Some((car, sent, now));
                tracing::info!(
                    "shop registration: legacy {:08x}:{:08x} flags {:08x} -> {:08x} request {sent:#x}",
                    g[2],
                    g[3],
                    data[4] >> 32,
                    updated[4] >> 32
                );
                break;
            }
        }
    }

    /// # Safety
    /// On the script thread. The caller just verified the live handle's
    /// inventory tie belongs to the player's own inventory.
    pub(crate) unsafe fn live(
        &mut self,
        image: usize,
        generation: u64,
        inv: u32,
        h: [u64; 2],
        item: Guid,
        model: u64,
    ) {
        let mut matches = self.cars.iter().filter(|p| p.tied(item, model));
        let Some(&car) = matches.next() else { return };
        if matches.next().is_some()
            || inv != self.inventory
            || [IS_STOLEN, SET_OWNED, SET_STOLEN]
                .iter()
                .any(|&a| image + a == 0)
        {
            return;
        }
        // SAFETY: current matching inventory item, model, serial and handle.
        unsafe {
            let Some(d) = car.current(image, inv) else {
                return;
            };
            if !crate::modsave::ready() || crate::modsave::generation() != generation {
                return;
            }
            let g = car.item.guid;
            if car.property == 0 && matches!((d[4] >> 32) as u32, 0x800 | 0x820 | PERSONAL) {
                crate::shoprooms::stock::first_delivery(image, generation, h, g, car.item.id);
            }
            let seen = self
                .live
                .iter()
                .position(|v| v.0 == h && v.1 == g && v.2 == car.property);
            let i = seen.unwrap_or_else(|| {
                self.live.retain(|v| v.1 != g);
                self.live.push((h, g, car.property, Tracker::default()));
                self.live.len() - 1
            });
            let (get, remove) = (image + ITEM_IN_SLOT, image + REMOVE_MOD_ITEM);
            if get != 0 && remove != 0 {
                let tracker = &mut self.live[i].3;
                // Getter takes the slot hash. Removal takes the exact item.
                if let Some((old, new)) = tracker.check(
                    || call(get, &[h[0], h[1], u64::from(TRACKER_SLOT)])[0] as u32,
                    |id| {
                        call(remove, &[h[0], h[1], u64::from(id)]);
                    },
                ) {
                    tracing::info!(
                        "shop registration: tracker {:08x}:{:08x} spec {:08x} {old:08x} -> {new:08x}",
                        g[2],
                        g[3],
                        car.item.id
                    );
                }
            }
            let before = call(image + IS_STOLEN, &h)[0] & 0xff != 0;
            if !before && seen.is_some() {
                return;
            }
            call(image + SET_OWNED, &[h[0], h[1], 1]);
            if before {
                call(image + SET_STOLEN, &[h[0], h[1], 0]);
            }
            let after = call(image + IS_STOLEN, &h)[0] & 0xff != 0;
            let storage = if car.property == 0 {
                "personal"
            } else {
                "garage"
            };
            tracing::info!(
                "shop registration: live {:08x}:{:08x} spec {:08x} serial {:08x} flags {:08x} stolen {before} -> {after} storage {storage}",
                g[2],
                g[3],
                car.item.id,
                d[2] >> 32,
                d[4] >> 32
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(spec: u32, low: u32) -> (Purchase, Data) {
        let item = Item {
            guid: [0x8000_0000, 0, 0x1234, low],
            id: spec,
            parent: [4; 4],
            slot: super::super::VEHICLE_SLOTS[0],
            count: 1,
        };
        let model = crate::shoprooms::vehicle_model(spec).unwrap();
        let car = Purchase {
            item,
            model,
            property: 99,
            legacy: false,
        };
        (car, super::super::purchase_data(1, item.slot, low, 99))
    }

    #[test]
    fn every_catalogue_vehicle_keeps_its_purchase_identity_on_delivery() {
        let mut tested = 0;
        for row in include_str!("vehicles.tsv")
            .lines()
            .filter(|s| !s.trim().is_empty())
        {
            let (key, name) = row.split_once('\t').unwrap();
            let spec = u32::from_str_radix(key.trim_start_matches("0x"), 16).unwrap();
            let (mut car, mut data) = record(spec, 41);
            assert!(car.matches(car.item, &data));
            assert!(car.tied(
                car.item.guid,
                crate::shoprooms::mm3(&name.trim().to_ascii_lowercase())
            ));
            assert_eq!(data[4], 0x60u64 << 32);
            assert_eq!(upgrade(data, false), None);
            car.property = 0;
            car.item.parent = [9; 4];
            data[1] = 0;
            data[5] = 0;
            data[4] |= 0x800u64 << 32;
            assert!(car.matches(car.item, &data));
            assert_eq!(upgrade(data, true), None);
            tested += 1;
        }
        assert!(tested > 0);
    }

    #[test]
    fn never_claim_a_street_car_another_item_or_a_reused_slot() {
        let (car, data) = record(super::super::spec_item_of("primo").unwrap(), 88);
        let (other, _) = record(car.item.id, 89);
        assert!(!car.tied([0; 4], car.model));
        assert!(!car.tied(other.item.guid, car.model));
        assert!(!car.tied(car.item.guid, car.model ^ 1));
        assert!(!car.matches(other.item, &data));
        assert!(!car.matches(
            Item {
                parent: [1; 4],
                ..car.item
            },
            &data
        ));
        assert!(!car.matches(
            Item {
                id: 0xe7f2_4dfc,
                ..car.item
            },
            &data
        ));
        let mut unmarked = data;
        unmarked[2] ^= 1 << 32;
        assert!(!car.matches(car.item, &unmarked));
        let mut wrong_property = data;
        wrong_property[5] = 42;
        assert!(!car.matches(car.item, &wrong_property));
    }

    #[test]
    fn only_the_advanced_tracker_is_removed_and_rechecked() {
        use std::cell::Cell;
        assert_eq!(TRACKER_SLOT, 0x8c57_0222);
        assert_eq!(ADVANCED_TRACKER, 0xbcd8_a25f);
        let mut check = Tracker::default();
        for id in [
            0,
            u32::MAX,
            0x8bc8_be8d,
            0x3a40_2c7e,
            0x2147_f71c,
            0x6cfd_dd3e,
            0x499d_ebec,
        ] {
            assert_eq!(check.check(|| id, |_| panic!("unrelated item")), None);
        }
        let slot = Cell::new(ADVANCED_TRACKER);
        for _ in 0..2 {
            slot.set(ADVANCED_TRACKER); // initial spawn, then a factory preset
            assert_eq!(
                check.check(
                    || slot.get(),
                    |id| {
                        assert_eq!(id, ADVANCED_TRACKER);
                        slot.set(0);
                    }
                ),
                Some((ADVANCED_TRACKER, 0))
            );
            assert_eq!(
                check.check(|| slot.get(), |_| panic!("already clear")),
                None
            );
        }
        assert_eq!(
            check.check(|| ADVANCED_TRACKER, |_| panic!("repeated writes")),
            None
        );
        let mut refused = Tracker::default();
        assert_eq!(
            refused.check(|| ADVANCED_TRACKER, |_| {}),
            Some((ADVANCED_TRACKER, ADVANCED_TRACKER))
        );
        assert_eq!(
            refused.check(|| ADVANCED_TRACKER, |_| panic!("unchanged slot")),
            None
        );
    }

    #[test]
    fn legacy_repair_only_changes_the_observed_status_word() {
        for (personal, before, after) in [
            (false, 0u64, 0x60u64),
            (false, 0x20, 0x60),
            (true, 0x800, 0x860),
            (true, 0x820, 0x860),
        ] {
            let mut old = [0x1122_3344_aabb_ccddu64; 14];
            old[4] = (before << 32) | 0x4503_7c59;
            let mut expected = old;
            expected[4] = (after << 32) | 0x4503_7c59;
            assert_eq!(upgrade(old, personal), Some(expected));
            assert_eq!(upgrade(expected, personal), None);
            assert_eq!(upgrade(old, !personal), None);
            old[4] |= 0x1000u64 << 32;
            assert_eq!(upgrade(old, personal), None);
        }
    }
}
