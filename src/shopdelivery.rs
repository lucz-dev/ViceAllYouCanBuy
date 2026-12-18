use super::{GET_COORDS, call, tie_of, unplace};
use crate::shop::{self, INVENTORY_ID_FROM_PED};
use std::sync::{LazyLock, Mutex};
#[derive(Default)]
struct Watch {
    generation: u64,
    next: u64,
    registration: shop::registration::Watch,
}
pub(in crate::shoprooms) unsafe fn tick(image: usize, me: [u64; 2], now: u64) {
    static WATCH: LazyLock<Mutex<Watch>> = LazyLock::new(Default::default);
    let Ok(mut watch) = WATCH.try_lock() else {
        return;
    };
    let generation = crate::modsave::generation();
    if watch.generation != generation {
        *watch = Watch {
            generation,
            ..Default::default()
        };
    }
    if now < watch.next || !crate::modsave::ready() {
        return;
    }
    watch.next = now + 1500;
    // SAFETY: the game supplies the player and current inventory. Check each
    // live handle's inventory tie before reading or changing its setup.
    unsafe {
        let inv = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if inv & 0xf000_0000 != 0xc000_0000 {
            return;
        }
        let owned = shop::children(image, inv, shop::personal_storage());
        watch
            .registration
            .refresh(image, inv, generation, now, &owned);
        if watch.registration.empty() {
            return;
        }
        let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        let near = super::vehicles_near(image, at, 100.);
        for &(model, pos, entry) in &near {
            if !watch.registration.tracks(model) {
                continue;
            }
            let h = super::entity_handle(image, entry);
            if h == [0; 2] {
                continue;
            }
            let (owner, item) = tie_of(image, h);
            if owner != inv || item == [0; 4] {
                continue;
            }
            if (at[0] - pos[0]).hypot(at[1] - pos[1]) >= 100.0 {
                continue;
            }
            watch
                .registration
                .live(image, generation, inv, h, item, model);
        }
    }
}
