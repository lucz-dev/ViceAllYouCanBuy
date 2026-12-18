//! Stock property cards only. No inventory operations or purchase handlers.
use super::{Addr, Context, IMAGE, call};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

const INFO: Addr = Addr(0x445_e990);
const VISIBLE: Addr = Addr(0x44c_b930);
const UNLOCKED: Addr = Addr(0x44c_b870);
const SCRIPT: Addr = Addr(0x445_e0b0);
// GET_HASH_OF_THIS_SCRIPT_NAME during the native property list pass.
// 0xc44a10d7 is the UI event channel, not the script issuing these queries.
const PROPERTY_CALLER: u32 = 0x5b5eeffe;
const PARKING: u64 = 0xf53109c6f91e8c7d; // PROPERTY_ICON_PARKING in ttdb_ui
const STORAGE: u32 = 0x6d3a7d5a;
const PORT: u32 = 0x9d36ae72;
const LEONIDA: u32 = 0xf060edf5;
#[derive(Clone, Copy, Debug)]
pub(crate) struct Garage {
    pub label: u32,
    pub item: u32,
    region: u32, // zero preserves the game's image set
    pub entrance: [f32; 3],
    pub price: u32, // zero keeps the native cost
}
// Locations from story000 24d8a811d6e1dab7, matched by property label.
// Only independent garage items. Pegassi shares the residence's inventory key.
#[rustfmt::skip]
pub(crate) const GARAGES:[Garage;20] = [
    Garage { label: 0x0f5c8469, item: 0x3ce76600, region: 0, entrance: [-5449.4956, 3593.828, 68.47935], price: 0 }, // Mitchel Auto Center
    Garage { label: 0x1a31c7f5, item: 0xd11302f8, region: 0, entrance: [-1406.8658, -698.4776, 3.70893], price: 0 }, // 7th Avenue Garage
    Garage { label: 0x614fd9e8, item: 0x4035403b, region: 0, entrance: [-6836.0415, 16.82477, 9.45008], price: 0 }, // Vela Rota Drive Garage
    Garage { label: 0x95d1720a, item: 0x846ae545, region: 0, entrance: [-1709.1597, 2633.9885, 14.00793], price: 0 }, // Persistence Road Garage
    Garage { label: 0x9ba1aefe, item: 0x7223969a, region: 0, entrance: [-2681.1328, 4032.7034, 25.12549], price: 0 }, // Wyatt Motors
    Garage { label: 0x9eb155fe, item: 0x1d2920c4, region: 0, entrance: [1510.799, 2053.215, 5.9434], price: 0 }, // Bonita Court Garage
    Garage { label: 0xb1d2df11, item: 0x25797657, region: 0, entrance: [1825.4243, 1020.5177, 4.0], price: 0 }, // Atlantic Court Garage
    Garage { label: 0xc00677c7, item: 0x4b6dc92f, region: 0, entrance: [-2919.5737, 4216.137, 24.30465], price: 0 }, // Store n' Bolt
    Garage { label: 0x0c91daf5, item: 0x54b80379, region: LEONIDA, entrance: [-2349.4558, -3426.3486, 9.65407], price: 0 }, // McClane Garage
    Garage { label: 0x70ddcd20, item: 0x6b73f22b, region: PORT, entrance: [-6626.426, 3654.5142, 5.41867], price: 0 }, // Port Gellhorn Station Garage
    Garage { label: 0x85091ad9, item: 0xba1ca319, region: 0x2c0dfe83, entrance: [-1820.4407, 442.46442, 3.66147], price: 0 }, // Domestic Timbers
    Garage { label: 0xf9a969e8, item: 0x3a65e599, region: LEONIDA, entrance: [-3988.5906, -3005.8784, 5.15303], price: 0 }, // Paradise Garage
    Garage { label: 0x05ed16a9, item: 0x72254fb4, region: 0x99cb7e2c, entrance: [1655.129, 443.2572, 3.56878], price: 42500 }, // Thompson Court Garage
    Garage { label: 0x299521c5, item: 0x242f09fb, region: 0x2c0dfe83, entrance: [-1364.9574, -378.16492, 4.16713], price: 15000 }, // Diablo Roofing
    Garage { label: 0x42185437, item: 0xbb1c2bf6, region: 0x2c0dfe83, entrance: [-343.35403, 1709.1465, 3.91606], price: 15000 }, // NE 15th Street Garage
    Garage { label: 0x5eebe2fe, item: 0xa5e222d4, region: 0x2c0dfe83, entrance: [-670.7253, 1385.5452, 3.72805], price: 25000 }, // Caledonia Boulevard Garage
    Garage { label: 0x6edea84d, item: 0x03a8c82a, region: 0x2c0dfe83, entrance: [-978.27423, 1382.3514, 5.04718], price: 25000 }, // Del Rio Boulevard Garage
    Garage { label: 0xd831fcbc, item: 0x6a1e2fa5, region: 0x317ca4dc, entrance: [-1410.7971, -1281.4324, 3.389], price: 8000 }, // Southside Storage
    Garage { label: 0xdb6118b4, item: 0x82398b06, region: 0x99cb7e2c, entrance: [1951.147, 862.26056, 4.70955], price: 45000 }, // Shore Court Garage
    Garage { label: 0xf4b14cd5, item: 0x5f5294a6, region: 0x1df6340d, entrance: [-2326.7246, -5702.177, 4.3685], price: 30000 }, // Scuttlebutt Drive Garage
];
static GET: AtomicUsize = AtomicUsize::new(0);
static VIS: AtomicUsize = AtomicUsize::new(0);
static OPEN: AtomicUsize = AtomicUsize::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static LOGS: AtomicUsize = AtomicUsize::new(0);
static START: OnceLock<SystemTime> = OnceLock::new();

pub(super) fn install(image: usize) {
    START.get_or_init(SystemTime::now);
    if !crate::modaddr::resolving() || image + SCRIPT == 0 {
        return;
    }
    for (id, handler, original) in [
        (INFO, info as *const () as usize, &GET),
        (VISIBLE, visible as *const () as usize, &VIS),
        (UNLOCKED, unlocked as *const () as usize, &OPEN),
    ] {
        let at = image + id;
        // SAFETY: resolver-verified native handlers with the Context ABI.
        if at == 0
            || unsafe { larp_loader::detour_found(at, at + 0x40, handler, original) }.is_err()
        {
            tracing::warn!("estates: unavailable at {id:x}, stock behaviour retained");
            return;
        }
    }
    ENABLED.store(true, Ordering::Release);
    tracing::info!("estates: native garage cards ready");
}

// Accept only a fresh lease from the verified stock app on this launch.
fn permits(data: &str, item: u32, metadata: bool) -> bool {
    let Some(list) = data
        .trim()
        .strip_prefix("{\"catalog\":\"g1|")
        .and_then(|v| v.strip_suffix("\"}"))
    else {
        return false;
    };
    list.split('|').any(|entry| {
        let k = if metadata {
            entry.strip_prefix('~').unwrap_or(entry)
        } else {
            entry
        };
        k.len() == 8 && u32::from_str_radix(k, 16) == Ok(item)
    })
}
// A photo flag is separate from availability. Only publish keys derived from
// our own texture names. Never accept arbitrary 64-bit asset IDs from storage.
fn card_key(data: &str, item: u32, metadata: bool) -> Option<u64> {
    if !permits(data, item, metadata) {
        return None;
    }
    if metadata && GARAGES.iter().any(|g| g.item == item && g.region != 0) {
        let photo = format!("@{item:08X}");
        if data
            .trim()
            .strip_suffix("\"}")
            .is_some_and(|s| s.split('|').any(|p| p == photo))
        {
            return Some(crate::shoprooms::mm3(&format!("vice_garage_{item:08x}")));
        }
    }
    Some(PARKING)
}
fn active(script: u32, item: u32, metadata: bool) -> Option<u64> {
    if script != PROPERTY_CALLER {
        return None;
    }
    static PATH: OnceLock<Option<std::path::PathBuf>> = OnceLock::new();
    let path = PATH
        .get_or_init(|| {
            Some(
                std::env::current_exe()
                    .ok()?
                    .parent()?
                    .join("scripts/.data/vice_estates.json"),
            )
        })
        .as_ref()?;
    let meta = path.metadata().ok()?;
    let time = meta.modified().ok()?;
    // At most 20 property keys and 12 optional @photo tokens.
    if meta.len() > 384
        || START.get().is_none_or(|t| time <= *t)
        || !time.elapsed().is_ok_and(|age| age < Duration::from_secs(3))
    {
        return None;
    }
    card_key(&std::fs::read_to_string(path).ok()?, item, metadata)
}

extern "C" fn info(c: *mut Context) {
    handle(c, &GET, "info")
}
extern "C" fn visible(c: *mut Context) {
    handle(c, &VIS, "visible")
}
extern "C" fn unlocked(c: *mut Context) {
    handle(c, &OPEN, "unlocked")
}

fn handle(c: *mut Context, slot: &AtomicUsize, kind: &str) {
    let raw = slot.load(Ordering::Acquire);
    // SAFETY: the loader publishes the displaced native before enabling the hook.
    let original: extern "C" fn(*mut Context) = unsafe { std::mem::transmute(raw) };
    original(c);
    if !ENABLED.load(Ordering::Acquire) {
        return;
    }
    // SAFETY: these three handlers consume two native cells. Ignore registration queries.
    let ctx = unsafe { &*c };
    if ctx.argc < 2 || ctx.args.is_null() {
        return;
    }
    let key = unsafe { *ctx.args } as u32;
    let metadata = std::ptr::eq(slot, &GET);
    let Some(&Garage { item, region, .. }) = GARAGES
        .iter()
        .find(|g| key == if metadata { g.label } else { g.item })
    else {
        return;
    };
    let image = IMAGE.load(Ordering::Acquire);
    // SAFETY: read-only native on the calling script thread.
    let script = unsafe { call(image + SCRIPT, &[])[0] } as u32;
    let card = active(script, item, metadata);
    let allowed = card.is_some();
    if LOGS.fetch_add(1, Ordering::Relaxed) < 80 || item == 0x54b80379 {
        tracing::info!(
            "estates: query={kind} key={key:08x} script={script:08x} allowed={allowed} argc={}",
            ctx.argc
        );
    }
    let Some(picture) = card else {
        return;
    };
    if metadata {
        if region == 0 {
            return;
        }
        let out = unsafe { *ctx.args.add(1) } as usize;
        // SAFETY: the original handler just initialized its per-call output.
        if unsafe { extend(raw, out, region, picture) } {
            tracing::info!(
                "estates: supplied card metadata for {key:08x} item={item:08x} picture={picture:016x}"
            );
        } else {
            tracing::info!(
                "estates: unchanged card {key:08x}, original data or list layout differs"
            );
        }
    } else if !ctx.results.is_null() && unsafe { *ctx.results } == 0 {
        // Only the phone sees the availability change. Actual ownership,
        // payment checks, story flags and the original transaction are untouched.
        unsafe { *ctx.results = 1 };
        tracing::info!("estates: phone {kind} item={item:08x}");
    }
}

// GET_PROPERTY_INFO returns two VM arrays then three text hashes. Ask the game
// for a fresh typed image list, never pass Rust memory to the UI or GC. Discard
// all sample images before publishing one VISE photo or the parking fallback.
const SAMPLE: [u64; 3] = [0x1729f5032c433b00, 0x28d3aeea3323c4af, 0x1bf191268634cb50];
fn prepare(list: &mut [u64; 8], picture: u64) -> bool {
    let length = list[1] as u32;
    let capacity = list[1] >> 32;
    if length != 3 || capacity < 3 || list[2] as u32 != 8 || list[5..] != SAMPLE {
        tracing::info!(
            "estates: sample layout length={length} capacity={capacity} stride={} known_images={}",
            list[2] as u32,
            list[5..] == SAMPLE
        );
        return false;
    }
    list[5..].copy_from_slice(&[picture, 0, 0]);
    list[1] = 1 | (capacity << 32);
    true
}
unsafe fn extend(original: usize, out: usize, region: u32, picture: u64) -> bool {
    use larp_hle::title::readable;
    if !readable(out, 28) || out % 8 != 0 {
        tracing::info!("estates: unsupported property output");
        return false;
    }
    let dst = out as *mut u64;
    // SAFETY: checked output span, both fields must be existing empty VM lists.
    unsafe {
        let photos = *dst as usize;
        let extra = *dst.add(1) as usize;
        if !readable(photos, 24)
            || !readable(extra, 16)
            || photos % 8 != 0
            || extra % 8 != 0
            || *((photos + 8) as *const u32) != 0
            || *((extra + 8) as *const u32) != 0
            || *dst.add(2) != 0
            || *dst.add(3).cast::<u32>() != 0
        {
            tracing::info!(
                "estates: expected empty stock image and detail lists, keeping original data"
            );
            return false;
        }
        let mut sample = [0u64; 4];
        call(
            original,
            &[u64::from(GARAGES[0].label), sample.as_mut_ptr() as u64],
        );
        let ptr = sample[0] as usize;
        if !readable(ptr, 64)
            || ptr % 8 != 0
            || ptr == photos
            || ptr == extra
            || sample[2] != u64::from(PORT) * 0x100000001
            || sample[3] as u32 != STORAGE
        {
            tracing::info!("estates: unrecognized reference property data");
            return false;
        }
        if !prepare(&mut *(ptr as *mut [u64; 8]), picture) {
            return false;
        }
        *dst = sample[0];
        *dst.add(2) = u64::from(region) * 0x100000001;
        *dst.add(3).cast::<u32>() = STORAGE;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn photo_flags_never_grant_a_sale_or_replace_an_original() {
        assert_eq!(
            crate::shoprooms::mm3("vise_ui_kit_atlas"),
            0xbba10eb7ca441936
        );
        let mut keys = std::collections::BTreeSet::new();
        for g in GARAGES {
            let id = g.item;
            let photo_only = format!(r#"{{"catalog":"g1|@{id:08X}"}}"#);
            assert_eq!(card_key(&photo_only, id, true), None);
            assert_eq!(card_key(&photo_only, id, false), None);
            let owned = format!(r#"{{"catalog":"g1|~{id:08X}|@{id:08X}"}}"#);
            assert_eq!(card_key(&owned, id, false), None);
            let key = card_key(&owned, id, true).unwrap();
            if g.region == 0 {
                assert_eq!(key, PARKING);
            } else {
                assert_ne!(key, PARKING);
                assert!(keys.insert(key));
            }
            let no_photo = format!(r#"{{"catalog":"g1|{id:08X}|@FFFFFFFF"}}"#);
            assert_eq!(card_key(&no_photo, id, true), Some(PARKING));
        }
        assert_eq!(keys.len(), 12);
    }
    #[test]
    fn observed_property_pass() {
        // Live 1.0.2.1 capture: the app asks about the property label, then
        // checks unlock by inventory ID only for cards containing media.
        assert_eq!(PROPERTY_CALLER, 0x5b5eeffe);
        assert!(active(0xc44a10d7, 0x54b80379, false).is_none());
        let live = r#"{"catalog":"g1|54B80379|~6B73F22B|~BA1CA319|~3A65E599"}"#;
        let mut offers = Vec::new();
        for &Garage {
            label,
            item: id,
            region,
            ..
        } in &GARAGES
        {
            if permits(live, id, false) {
                assert!(permits(live, id, true));
                offers.push((label, id, region));
            }
        }
        assert_eq!(offers, [(0x0c91daf5, 0x54b80379, LEONIDA)]);
    }
    #[test]
    fn card_data_only_changes_on_empty_stock_output() {
        extern "C" fn mock(c: *mut Context) {
            // SAFETY: this mock receives the four-cell temporary buffer from extend.
            unsafe {
                let dst = *(*c).args.add(1) as *mut u64;
                let mut photos = Box::new([0u64; 8]);
                photos[1] = 3 | (3u64 << 32);
                photos[2] = 8;
                photos[5..].copy_from_slice(&SAMPLE);
                *dst = Box::into_raw(photos) as u64;
                *dst.add(2) = u64::from(PORT) * 0x100000001;
                *dst.add(3) = STORAGE as u64;
            }
        }
        let photos = [0u64; 4];
        let extra = [0u64; 4];
        let mut out = [
            photos.as_ptr() as u64,
            extra.as_ptr() as u64,
            0,
            0xdeadbeef00000000,
        ];
        let ask = mock as *const () as usize;
        let at = out.as_mut_ptr() as usize;
        unsafe {
            let picture = crate::shoprooms::mm3("vice_garage_54b80379");
            assert!(extend(ask, at, LEONIDA, picture));
            assert_eq!(out[1], extra.as_ptr() as u64);
            assert_eq!(out[2], u64::from(LEONIDA) * 0x100000001);
            assert_eq!(out[3], 0xdeadbeef00000000 | u64::from(STORAGE));
            assert!(!extend(ask, at, PORT, PARKING));
            let list = Box::from_raw(out[0] as *mut [u64; 8]);
            assert_eq!(list[5], picture);
        }
    }
    #[test]
    fn exact_lease() {
        let lease = r#"{"catalog":"g1|54B80379|~BA1CA319"}"#;
        assert!(permits(lease, 0x54b80379, false));
        assert!(permits(lease, 0xba1ca319, true));
        assert!(!permits(lease, 0xba1ca319, false));
        for s in [
            "",
            r#"{"catalog":"off"}"#,
            r#"{"catalog":"g1|54B803790"}"#,
            r#"{"order":"g1|54B80379"}"#,
        ] {
            assert!(!permits(s, 0x54b80379, true))
        }
    }
    #[test]
    fn no_donor_photos_or_unknown_layout() {
        let mut a = [0u64; 8];
        a[1] = 3 | (3u64 << 32);
        a[2] = 8;
        a[5..].copy_from_slice(&SAMPLE);
        let mut bad = a;
        bad[1] = 3 | (2u64 << 32);
        assert!(!prepare(&mut bad, PARKING));
        bad[1] = 3 | (4u64 << 32);
        assert!(prepare(&mut bad, PARKING));
        assert_eq!(bad[1], 1 | (4u64 << 32));
        bad = a;
        bad[6] = 0;
        let before = bad;
        assert!(!prepare(&mut bad, PARKING));
        assert_eq!(bad, before);
        assert!(prepare(&mut a, PARKING));
        assert_eq!(a[1] as u32, 1);
        assert_eq!(a[1] >> 32, 3);
        assert_eq!(&a[5..], &[PARKING, 0, 0]);
    }
}
