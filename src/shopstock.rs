//! One-time trim selection for newly purchased showroom models.
//! Only the pending serials are part of the dealership's per-save state.
use super::{APPLY_PRESET, MOD_ITEMS, PRESETS, array_u32, call, items_on};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

// 1.0.2.1: base-spec item, standard trim candidate from the model's own kit.
// Check availability again on the delivered vehicle. Never use a random preset.
// (catalog item, vehicle preset, fingerprint of its parts excluding trackers).
const TRIMS: &[(u32, u32, u64)] = &[
    (0x318d0040, 0x4c3af444, 0x11c317cd037423e4), // primo
    (0x9f3dee85, 0x050a92b4, 0x97cb4b3fbc8e50e5), // futo
    (0x207709b7, 0xf51b5067, 0xe26c04dcbf2724e8), // sultan
    (0x70b62180, 0x2d3ac520, 0xb11a3a9af7f24431), // cypher
    (0xe7812671, 0xdf17b9e4, 0x873b2e9af04b67ed), // sentinelclassic2
    (0xaf9d338f, 0x3a6350ee, 0x42d8d46d5fe52f3e), // reblagts
    (0x6f41c811, 0x931d854c, 0x90aa44feb22b8f61), // zion2
    (0x2c9fe006, 0x23c13e99, 0xf1239b98ff16fa17), // comet7
    (0xfd5f2fcb, 0xe801baef, 0x278e811c45a67fe8), // growler
    (0x66a60ae5, 0x53f3e3cd, 0x1ee7d2b730a22630), // banshee
    (0x7632b9c2, 0x749ec1da, 0x5e05fa194bbabf51), // buffalo
    (0x893f984b, 0xa56f3daf, 0xdeac7cc6797caec6), // dominator
    (0x85d66b73, 0x6d2bbc93, 0x2b066f7ad30d62c8), // schafter3
    (0x025f4e84, 0xba1bf8c9, 0x1cfd926b7d4b9bc5), // drafter
    (0x5d8d764d, 0x112c0a29, 0x7fe796a538c0f265), // tailgater2
    (0x51957fdf, 0x5b03e578, 0xdcbc9cf1f2e3fcdf), // astron
    (0xd496e859, 0xa67cc151, 0xd794e3156acbcbba), // neon
    (0xb96cacea, 0xd2ac1e87, 0xe4bb0637effc6430), // paragon
    (0xeef17f72, 0xd02aa729, 0xe1b23d2d91b1acd5), // carbonizzare
    (0x30261540, 0x16e031c4, 0x9e5ab176fa490a53), // tempesta
    (0x92ed7092, 0xd2f779f4, 0x57ee0ed2cca5de1f), // emerus
    (0xcac34113, 0x4492c785, 0x658839c0e2a2e664), // asterope2
    (0x866fc728, 0xc7b88f23, 0x82d29139c7df9e76), // impaler5
    (0xa4dbfa98, 0x9f560850, 0x0d46707034881f3c), // minivan
    (0x417b2ee2, 0xacb0caac, 0x5dfe00147f5aca07), // ruiner
    (0x91bd3041, 0x5d2358c8, 0xf786204715227174), // penumbra
    (0xd29f94cd, 0xf320acba, 0x7f31c455c7c64ff4), // bison
    (0xb11851f8, 0xb65e0be5, 0xc391d8a995a577ac), // granger
    (0x8e8123fa, 0x6d2a3a42, 0x2abf21aa130d7437), // fr36
    (0xf0ed4bfc, 0x3d34e686, 0x0430893e80d290fc), // sugoi
    (0xff93b502, 0xb60d5265, 0x88f7794fcd583a20), // tulip
    (0x6f433a91, 0x5d7f7774, 0x0eefc1f9cfdcf480), // phoenix
    (0xff4fb00a, 0x2123e17b, 0xb016a33718ef17db), // vamos
    (0x09f8d750, 0x908ba1fd, 0xf1b52aec37e9744d), // hermes
    (0x38b94886, 0xa8aea859, 0x6808d6166b9a4c16), // coquette
    (0x981cf7ea, 0x3c665714, 0x94ed3f0861cf06cd), // gauntlet4
    (0x0d9c71b0, 0x0a85b9a4, 0x31b59e874b96cb2c), // vstr
    (0x2c4d4706, 0xbd5ad269, 0x30ee4d2912b83081), // vigero3
    (0x35aa3a7c, 0xf3f0b96e, 0x62b3ca6573d18a17), // coquette2
    (0xbb488490, 0xe9cd46d0, 0xdee5ba53d7326a21), // sanchez
    (0x00a63ca2, 0x87f99462, 0x38120a6ef372cc6a), // manchez
    (0xed00efba, 0x73a17abc, 0xcc83989887ef3177), // cliffhanger
    (0x0569912b, 0xdb6b21e9, 0xb869fdf698362106), // esskey
    (0xfb64cd11, 0xe9eded1b, 0x509c6f448415b2e0), // double
    (0x228f88c8, 0xa84a34fb, 0x1cf748c33b314a9d), // fcr
    (0xa0abd19c, 0x997fa260, 0x71ed635d3dc226cb), // carbonrs
    (0xf44e8ee3, 0x6c167d11, 0xf496cff0bd77aa76), // avarus
    (0x4aa25307, 0x7ed69b7f, 0xcbf4250f92708a46), // zombieb
    (0xe41b75b3, 0xaf55545f, 0xe6ef05548fabda36), // italirsx
    (0x5bab7d3f, 0x769f351e, 0x7851b0a0e6a28ea9), // windsor2
    (0x689e38fb, 0x155d71e1, 0x9c0121e53d52bc5a), // baller2
    (0xbcacc6fb, 0x187d9459, 0xef258d4eeb492466), // landstalker2
    (0x332ff6e4, 0x93ac190b, 0x74f1e8cfc41ee569), // aleutian
    (0x667e1ad0, 0xd8fbb21a, 0xf0683870e63967c1), // cavalcade3
    (0x3262a68d, 0xff1e623b, 0x88ec96d31ca896aa), // baller8
    (0xf578f9d4, 0x25520c8f, 0x67bf14f66d967bb9), // dubsta
    (0x5f9464ca, 0x7acf4d35, 0x39aa90d553dc21b9), // jubilee
    (0xaa3b9841, 0x37f1fc00, 0x3f1db8cf94597b00), // emperor
    (0xc806c320, 0xf469668d, 0x6cb0d3f8905c18ee), // stanier
    (0x29b6c8bc, 0x9dbc138d, 0x1c2ba10de85b163f), // intruder
    (0x7a64f672, 0x2159fa61, 0x79fc6c34dc4cbc5c), // youga2
    (0x6cce2d16, 0x642c9039, 0xdd4b9ded9478405f), // dorado
    (0x99d65c7a, 0x9155623a, 0x5cd39ed96d68c31f), // mesa
    (0x42a39b7a, 0x9d117893, 0x4ba9920677cc5183), // vivanite
    (0xb53451e9, 0xea14beb4, 0x4d4e649eb792912a), // bobcatxl
    (0x57884951, 0x47560a33, 0x1070773a16557bbb), // rebel
    (0x8a88cb61, 0x5bef8764, 0x66d5dbac163c0337), // riata
    (0xe7f24dfc, 0x0919d6ae, 0x865c1ed17fc3a9d1), // coquette4
    (0x3d3fa7d9, 0x8f53ca20, 0x1ee318eaf515bcef), // picador
    (0xf58270e3, 0x15a37956, 0xdf80b1b3095727ec), // buccaneer
    (0x7a0c9e46, 0x100e3fb0, 0x501e1e8770c0d13d), // chino
    (0xca1cb05d, 0x0ee0d406, 0xacf6b7ef67134a8c), // hustler
    (0xdeb9baa9, 0x74282f87, 0x1a1bb661db8e2cd9), // infernus2
    (0x7a068821, 0x83f18ce9, 0x6e99d897c8b981eb), // furia
    (0xea61b00b, 0x76aba5aa, 0xa642ff3cdcae0f1f), // zorrusso
    (0x31cd4faf, 0xfe87bf74, 0xc521a8346dcad97d), // thrax
];

type Guid = [u32; 4];
type Key = (Guid, u32);
pub(super) fn preset(spec: u32) -> Option<u32> {
    TRIMS.iter().find(|t| t.0 == spec).map(|t| t.1)
}

// Fingerprints of the selected vehicleinfo.zmt part lists. The registration
// code manages trackers separately, so they don't count as trim differences.
fn matches_trim(trim: u32, parts: &[u32]) -> bool {
    let Some(&(_, _, expected)) = TRIMS.iter().find(|row| row.1 == trim) else {
        return false;
    };
    let mut ids = parts.to_vec();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter()
        .filter(|id| !matches!(*id, 0x8bc8be8d | 0x3a402c7e | 0xbcd8a25f | 0x6cfddd3e))
        .fold(0xcbf29ce484222325_u64, |h, id| {
            (h ^ u64::from(id)).wrapping_mul(0x100000001b3)
        })
        == expected
}

#[derive(Default)]
struct Pending {
    orders: BTreeSet<Key>,
    first_seen: BTreeMap<Key, ([u64; 2], Instant)>,
    checks: BTreeMap<Key, ([u64; 2], Vec<u32>)>,
}

impl Pending {
    fn in_window(&mut self, key: Key, h: [u64; 2], now: Instant) -> bool {
        if !self.orders.contains(&key) {
            return false;
        }
        let (handle, start) = *self.first_seen.entry(key).or_insert((h, now));
        if h != handle || now.duration_since(start) >= Duration::from_secs(10) {
            self.orders.remove(&key);
            self.first_seen.remove(&key);
            return false;
        }
        true
    }

    fn add(&mut self, g: Guid, spec: u32) {
        if g[0] == 0x80000000 && g[2..] != [0, 0] && preset(spec).is_some() {
            self.orders.insert((g, spec));
        }
    }

    fn lines(&self) -> Vec<String> {
        self.orders
            .iter()
            .filter(|key| !self.first_seen.contains_key(key))
            .map(|([a, b, c, d], spec)| format!("stock1 {a} {b} {c} {d} {spec}"))
            .collect()
    }

    fn load(lines: &[String]) -> Self {
        let mut state = Self::default();
        for w in crate::modsave::tagged(lines, "stock1") {
            let Ok(v) = w
                .iter()
                .map(|s| s.parse::<u32>())
                .collect::<Result<Vec<_>, _>>()
            else {
                continue;
            };
            if let [a, b, c, d, spec] = v[..] {
                state.add([a, b, c, d], spec);
            }
        }
        state
    }
}

static PENDING: LazyLock<Mutex<Pending>> = LazyLock::new(Default::default);

pub(crate) fn purchased(g: Guid, spec: u32) {
    if preset(spec).is_some() && crate::modsave::ready() {
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .add(g, spec);
        tracing::info!(
            "showroom stock: queued {:08x}:{:08x} spec {spec:08x}",
            g[2],
            g[3]
        );
    }
}
pub(crate) fn save_lines() -> Vec<String> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).lines()
}
pub(crate) fn restore(lines: &[String]) {
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = Pending::load(lines);
}

/// # Safety
/// Only from registration::Watch::live after checking the exact personal
/// inventory item, serial, physical vehicle, owner, model and current save.
pub(crate) unsafe fn first_delivery(
    image: usize,
    generation: u64,
    h: [u64; 2],
    g: Guid,
    spec: u32,
) {
    let Some(trim) = preset(spec) else { return };
    let key = (g, spec);
    let Ok(mut state) = PENDING.try_lock() else {
        return;
    };
    let current = || crate::modsave::ready() && generation == crate::modsave::generation();
    if !current() || image + MOD_ITEMS == 0 {
        return;
    }
    // SAFETY: script-thread calls and managed array reader shared with D10 delivery.
    unsafe {
        if let Some((handle, before)) = state.checks.remove(&key) {
            if h == handle {
                let mut after = items_on(image, h);
                after.sort_unstable();
                tracing::info!(
                    "showroom stock: readback {spec:08x} preset {trim:08x}, {} -> {} parts, changed={}, match={}",
                    before.len(),
                    after.len(),
                    before != after,
                    matches_trim(trim, &after)
                );
            }
            return;
        }
        if !state.in_window(key, h, Instant::now())
            || image + PRESETS == 0
            || image + APPLY_PRESET == 0
        {
            return;
        }
        let mut before = items_on(image, h);
        if before.is_empty() {
            return;
        }
        let mut out = 0u64;
        call(image + PRESETS, &[h[0], h[1], &mut out as *mut u64 as u64]);
        let choices = array_u32(out);
        if choices.is_empty() || !current() {
            return;
        }
        // Consume once, even on an incompatible kit. Do not overwrite later tuning.
        state.orders.remove(&key);
        state.first_seen.remove(&key);
        if matches_trim(trim, &before) {
            tracing::info!("showroom stock: {spec:08x} already matches preset {trim:08x}");
            return;
        }
        if !choices.contains(&trim) {
            tracing::warn!(
                "showroom stock: skipped incompatible preset {trim:08x} for {spec:08x}, available {choices:x?}"
            );
            return;
        }
        before.sort_unstable();
        state.checks.insert(key, (h, before));
        drop(state);
        call(image + APPLY_PRESET, &[h[0], h[1], u64::from(trim)]);
        tracing::info!(
            "showroom stock: requested preset {trim:08x} for {:08x}:{:08x} spec {spec:08x}",
            g[2],
            g[3]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_late_reset_or_replacement_handle() {
        let now = Instant::now();
        let key = ([0x80000000, 0, 123, 456], TRIMS[0].0);
        for (h, secs) in [([1, 2], 11), ([1, 3], 1)] {
            let mut s = Pending::default();
            s.add(key.0, key.1);
            assert!(s.in_window(key, [1, 2], now));
            assert!(s.lines().is_empty());
            assert!(!s.in_window(key, h, now + Duration::from_secs(secs)));
            assert!(s.orders.is_empty());
        }
    }
    #[test]
    fn trims_cover_every_dealer_model_once() {
        let mut specs = BTreeSet::new();
        let mut presets = BTreeSet::new();
        let mut models = BTreeSet::new();
        for &model in crate::shop::showroom::STOCK.iter().copied().flatten() {
            if !models.insert(model) {
                assert!(
                    model == "cypher" || crate::shop::showroom::MOTORCYCLES.contains(&model),
                    "unexpected shared model {model}"
                );
                continue;
            }
            let spec = crate::shop::spec_item_of(model).expect(model);
            assert!(specs.insert(spec), "duplicate model {model}");
            let trim = preset(spec).expect(model);
            assert!(presets.insert(trim), "duplicate trim {model}");
        }
        assert_eq!(specs.len(), TRIMS.len());
        assert_eq!(preset(0xe7f24dfc), Some(0x0919d6ae)); // Coquette D10
        assert_eq!(preset(0xe0a7310b), None); // ambulance
    }
    #[test]
    fn only_a_new_serial_survives_the_same_save() {
        let mut s = Pending::default();
        let car = [0x80000000, 0, 123, 456];
        let (spec, _, _) = TRIMS[0];
        s.add(car, spec);
        s.add(car, spec);
        s.add([0; 4], spec);
        s.add(car, 0);
        let mut lines = s.lines();
        assert_eq!(lines.len(), 1);
        lines.extend(["stock1 0 1 2 3 4".into(), "stock1 1 bad".into()]);
        let mut saved = Pending::load(&lines);
        assert!(!saved.orders.contains(&([0x80000000, 0, 123, 457], spec)));
        assert!(saved.orders.remove(&(car, spec)));
        assert!(!saved.orders.remove(&(car, spec)));
        assert!(saved.lines().is_empty());
        assert!(Pending::load(&[]).orders.is_empty());
    }
}
