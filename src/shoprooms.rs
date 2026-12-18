//! Physical display, camera and first-delivery watcher.
use crate::{modaddr::Addr, shop::call};
use std::sync::{LazyLock, Mutex};
#[path = "shopdelivery.rs"]
mod delivery;
#[path = "shopdisplay.rs"]
mod display;
#[path = "estatemap.rs"]
mod estate_map;
#[path = "estateprices.rs"]
mod estate_prices;
#[path = "pickup.rs"]
pub(crate) mod pickup;
#[path = "shopstock.rs"]
pub(crate) mod stock;
#[derive(Clone, Copy)]
struct Maker {
    thread: u32,
    native: usize,
}
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(
        process: isize,
        at: usize,
        to: *mut u8,
        len: usize,
        read: *mut usize,
    ) -> i32;
}
struct Pool {
    storage: usize,
    stride: usize,
    capacity: usize,
    flags: usize,
    mask: u32,
}
fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x40_0000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults, on
    // memory that cannot be read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |c| {
        u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])
    })
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4)
        .map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(b, at))
}

fn read_u64(at: usize) -> Option<u64> {
    read(at, 8).map(|b| u64_at(&b, 0))
}

fn place(v: [f32; 3]) -> [u64; 2] {
    [
        u64::from(v[0].to_bits()) | u64::from(v[1].to_bits()) << 32,
        u64::from(v[2].to_bits()),
    ]
}

fn unplace(r: &[u64]) -> [f32; 3] {
    [
        f32::from_bits(r[0] as u32),
        f32::from_bits((r[0] >> 32) as u32),
        f32::from_bits(r[1] as u32),
    ]
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn script_block(image: usize) -> Option<usize> {
    let t: usize;
    // SAFETY: reads the thread's own TLS array pointer (gs:[0x58] on x64
    // Windows); nothing is written.
    unsafe {
        std::arch::asm!("mov {}, gs:[0x58]", out(reg) t, options(nostack, readonly, preserves_flags))
    };
    let slots = read(t, 64 * 8)?;
    (0..64).find_map(|i| {
        let b = u64_at(&slots, i * 8) as usize;
        let thread = read_u64(b + 0x1478)? as usize;
        let vt = read_u64(thread)? as usize;
        // Reads only from here on, so any vtable in the title will do; the
        // known ones are logged (thread_kind).
        (vt >= image && vt < image + 0xb20_0000).then_some(b)
    })
}

fn program(image: usize) -> Option<usize> {
    let block = script_block(image)?;
    let thread = read_u64(block + 0x1478)? as usize;
    let h = read(thread, 0x60)?;
    let (base, mut f) = (u64_at(&h, 0x40) as usize, u64_at(&h, 0x48) as usize);
    for _ in 0..64 {
        if f < base || f == 0 {
            return None;
        }
        let fr = read(f, 0x20)?;
        if u64_at(&fr, 0x18) != 0 {
            let prog = u64_at(&fr, 8) as usize;
            let version = read(prog + 0x18, 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
            return (version == 111).then_some(prog);
        }
        f -= 56;
    }
    None
}

fn program_name(prog: usize) -> u32 {
    read(prog + 0x10, 4).map_or(0, |b| u32_at(&b, 0))
}

fn types(prog: usize) -> Vec<(u32, usize, u64)> {
    let mut out = Vec::new();
    let (Some(tab), Some(head)) = (read_u64(prog + 0x148), read(prog + 0x144, 4)) else {
        return out;
    };
    let n = u32_at(&head, 0).min(256) as usize;
    let Some(entries) = read(tab as usize, n * 24) else {
        return out;
    };
    for i in 0..n {
        let m = u64_at(&entries, i * 24) as usize;
        let (first, end) = (u32_at(&entries, i * 24 + 16), u32_at(&entries, i * 24 + 20));
        if end <= first || end - first > 20_000 {
            continue;
        }
        let Some(recs) = read_u64(m + 0x30).map(|v| v as usize) else {
            continue;
        };
        let Some(all) = read(recs, (end - first) as usize * 0x88) else {
            continue;
        };
        for k in 0..(end - first) as usize {
            out.push((
                first + k as u32,
                recs + k * 0x88,
                u64_at(&all, k * 0x88 + 0x10),
            ));
        }
    }
    out
}

fn token_of(prog: usize, hash: u64) -> Option<u32> {
    types(prog).into_iter().find(|t| t.2 == hash).map(|t| t.0)
}

fn import_program(prog: usize, name: u32) -> Option<usize> {
    let (tab, head) = (read_u64(prog + 0x148)? as usize, read(prog + 0x144, 4)?);
    let n = (u32_at(&head, 0) as usize).min(4096);
    let entries = read(tab, n * 24)?;
    (0..n)
        .find(|&i| u32_at(&entries, i * 24 + 8) == name)
        .map(|i| u64_at(&entries, i * 24) as usize)
        .filter(|&p| p != 0)
}

fn script_thread(image: usize) -> Option<usize> {
    let b = script_block(image)?;
    read_u64(b + 0x1478).map(|t| t as usize).filter(|&t| t != 0)
}

unsafe fn with_program<R>(image: usize, prog: usize, f: impl FnOnce() -> R) -> Option<R> {
    let t = script_thread(image)?;
    let h = read(t, 0x98)?;
    let (base, cur, end) = (
        u64_at(&h, 0x40) as usize,
        u64_at(&h, 0x48) as usize,
        u64_at(&h, 0x58) as usize,
    );
    let (locals, stack) = (u64_at(&h, 0x70) as usize, u64_at(&h, 0x90) as usize);
    let code = read_u64(prog + 0xe8)? as usize;
    if base == 0
        || cur == 0
        || locals == 0
        || stack == 0
        || code == 0
        || cur + 56 < base
        || (cur + 56 - base) % 56 != 0
    {
        return None;
    }
    let frame = cur + 56;
    if frame + 56 > end {
        return None;
    }
    // SAFETY: the next frame slot of this thread's own frame area (checked
    // in bounds above), unused while this thread is inside a native call;
    // the current frame pointer is put back before returning.
    unsafe {
        std::ptr::write_bytes(frame as *mut u8, 0, 56);
        *(frame as *mut usize) = code;
        *((frame + 0x08) as *mut usize) = prog;
        *((frame + 0x10) as *mut usize) = stack;
        *((frame + 0x18) as *mut usize) = locals;
        *((frame + 0x20) as *mut usize) = locals;
        *((t + 0x48) as *mut usize) = frame;
    }
    let r = f();
    // SAFETY: as above.
    unsafe { *((t + 0x48) as *mut usize) = cur };
    Some(r)
}

fn pool_from(_rva: usize, owner: usize) -> Option<Pool> {
    let h = read(owner, 0x38)?;
    let p = Pool {
        storage: u64_at(&h, 0) as usize,
        stride: u32_at(&h, 8) as usize,
        capacity: u32_at(&h, 0xc) as usize,
        flags: u64_at(&h, 0x28) as usize,
        mask: u32_at(&h, 0x30),
    };
    (p.storage > 0x1_0000
        && p.storage >> 47 == 0
        && (0x20..=0x4000).contains(&p.stride)
        && (4..=400_000).contains(&p.capacity)
        && p.flags > 0x1_0000
        && p.mask != 0
        && p.mask & p.mask.wrapping_add(1) == 0)
        .then_some(p)
}

fn live(p: &Pool) -> Vec<usize> {
    let Some(f) = read(p.flags, p.capacity * 4) else {
        return Vec::new();
    };
    (0..p.capacity)
        .filter(|&i| u32_at(&f, i * 4) & p.mask == p.mask)
        .collect()
}

fn entity_place(b: &[u8]) -> [f32; 3] {
    [
        f32_at(b, 0x70) + f32::from(i16_at(b, 0x7c)) * 32.0,
        f32_at(b, 0x74) + f32::from(i16_at(b, 0x7e)) * 32.0,
        f32_at(b, 0x78),
    ]
}

pub(crate) fn vehicles_near(image: usize, at: [f32; 3], r: f32) -> Vec<(u64, [f32; 3], usize)> {
    let mut out = Vec::new();
    let Some(p) = read_u64(image + VEHICLE_POOL_OWNER)
        .and_then(|o| pool_from(VEHICLE_POOL_OWNER.0, o as usize))
    else {
        return out;
    };
    for i in live(&p) {
        let e = p.storage + i * p.stride;
        let Some(b) = read(e, 0x90) else { continue };
        let pos = entity_place(&b);
        if pos.iter().all(|v| v.is_finite())
            && ((pos[0] - at[0]).powi(2) + (pos[1] - at[1]).powi(2)).sqrt() < r
        {
            out.push((
                read_u64(u64_at(&b, 0x20) as usize + 0x60).unwrap_or(0),
                pos,
                e,
            ));
        }
    }
    out
}

pub(crate) unsafe fn entity_handle(image: usize, entry: usize) -> [u64; 2] {
    let mut h = [0u64; 2];
    // SAFETY: the title's own function on a live entity of its pool, on a
    // script thread (by contract); it writes 16 bytes.
    let handle: extern "C" fn(usize, *mut u64, i32) =
        unsafe { std::mem::transmute(image + ENTITY_HANDLE) };
    handle(entry, h.as_mut_ptr(), 2);
    h
}

unsafe fn ray(image: usize, a: [f32; 3], b: [f32; 3], flags: u64) -> Option<(f32, [f32; 3])> {
    let (pa, pb) = (place(a), place(b));
    // SAFETY: by contract; buffers of 32 bytes for each out pointer.
    unsafe {
        let h = call(
            image + LOS_PROBE,
            &[pa[0], pa[1], pb[0], pb[1], flags, 0, 0, 7],
        )[0];
        let (mut hit, mut end, mut normal, mut ent) = ([0u64; 4], [0u64; 4], [0u64; 4], [0u64; 4]);
        call(
            image + SHAPE_RESULT,
            &[
                h,
                hit.as_mut_ptr() as u64,
                end.as_mut_ptr() as u64,
                normal.as_mut_ptr() as u64,
                ent.as_mut_ptr() as u64,
                0,
            ],
        );
        if hit[0] & 0xff == 0 {
            return None;
        }
        let e = unplace(&end);
        Some((dist(a, e), e))
    }
}

pub(crate) fn spawn_allowed(image: usize) -> bool {
    match script_pool(image) {
        Some((in_use, capacity)) if capacity > 0 => in_use < capacity as i32 - RESERVE_FOR_GAME,
        _ => true,
    }
}

pub(crate) fn script_pool(image: usize) -> Option<(i32, u32)> {
    let p = read_u64(image + Addr(0x7bc_4fd8))? as usize;
    let b = read(p, 0x40)?;
    Some((u32_at(&b, 0x10) as i32, u32_at(&b, 0x0c)))
}

pub(crate) unsafe fn dims(image: usize, model: u64) -> Option<([f32; 3], [f32; 3])> {
    // Keep the furniture size limit independent from the survey.
    unsafe { measured_box(image, model, 30.0) }
}

pub(crate) fn mm3(text: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    fn fmix(mut k: u64) -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    }
    let d = text.as_bytes();
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = d.len() / 16;
    let word = |b: &[u8]| b.iter().rev().fold(0u64, |a, &x| a << 8 | u64::from(x));
    for i in 0..blocks {
        let k1 = word(&d[i * 16..i * 16 + 8])
            .wrapping_mul(C1)
            .rotate_left(31)
            .wrapping_mul(C2);
        h1 ^= k1;
        h1 = h1
            .rotate_left(27)
            .wrapping_add(h2)
            .wrapping_mul(5)
            .wrapping_add(0x52dc_e729);
        let k2 = word(&d[i * 16 + 8..i * 16 + 16])
            .wrapping_mul(C2)
            .rotate_left(33)
            .wrapping_mul(C1);
        h2 ^= k2;
        h2 = h2
            .rotate_left(31)
            .wrapping_add(h1)
            .wrapping_mul(5)
            .wrapping_add(0x3849_5ab5);
    }
    let tail = &d[blocks * 16..];
    if tail.len() > 8 {
        h2 ^= word(&tail[8..])
            .wrapping_mul(C2)
            .rotate_left(33)
            .wrapping_mul(C1);
    }
    if !tail.is_empty() {
        h1 ^= word(&tail[..tail.len().min(8)])
            .wrapping_mul(C1)
            .rotate_left(31)
            .wrapping_mul(C2);
    }
    h1 ^= d.len() as u64;
    h2 ^= d.len() as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

unsafe fn people_within(image: usize, at: [f32; 3], r: f32) -> Vec<([u64; 2], u64, [f32; 3])> {
    let mut v = Vec::new();
    let Some(p) = read_u64(image + PED_POOL).and_then(|o| pool_from(PED_POOL.0, o as usize)) else {
        return v;
    };
    for i in live(&p) {
        let e = p.storage + i * p.stride;
        let Some(b) = read(e, 0x90) else { continue };
        let place = entity_place(&b);
        if b.get(0x30) != Some(&3) || dist(place, at) > r || dist(place, at) < 0.3 {
            continue;
        }
        let mut h = [0u64; 2];
        // SAFETY: the title's own function on a live ped of its pool, on a
        // script thread; it writes 16 bytes.
        let handle: extern "C" fn(usize, *mut u64, i32) =
            unsafe { std::mem::transmute(image + ENTITY_HANDLE) };
        handle(e, h.as_mut_ptr(), 2);
        if h != [0; 2] {
            v.push((
                h,
                read_u64(u64_at(&b, 0x20) as usize + 0x60).unwrap_or(0),
                place,
            ));
        }
    }
    v
}
fn f(v: f32) -> u64 {
    u64::from(v.to_bits())
}

fn array_u32(slot: u64) -> Vec<u32> {
    read(slot as usize, 0x28)
        .map(|h| (u32_at(&h, 8), u32_at(&h, 0x10)))
        .filter(|&(n, size)| n <= 4096 && (4..=16).contains(&size))
        .and_then(|(n, size)| {
            read(slot as usize + 0x28, (n * size) as usize).map(|d| {
                (0..n as usize)
                    .map(|i| u32_at(&d, i * size as usize))
                    .collect()
            })
        })
        .unwrap_or_default()
}

unsafe fn items_on(image: usize, v: [u64; 2]) -> Vec<u32> {
    let mut slot = 0u64;
    // SAFETY: by contract; the native writes one pointer into the slot.
    unsafe {
        call(
            image + MOD_ITEMS,
            &[v[0], v[1], &mut slot as *mut u64 as u64],
        )
    };
    array_u32(slot)
}

unsafe fn start_vehicle(
    image: usize,
    native: usize,
    key: u64,
    at: [f32; 4],
) -> Option<(usize, [u64; 4])> {
    let token = token_of(native, VEHICLE_TASK)?;
    let q = place([at[0], at[1], at[2] + 0.5]);
    let cells: Vec<u64> = vec![
        key,
        0,
        0,
        0xffff_ffff_0000_0000,
        q[0],
        q[1],
        f(at[3].to_radians()),
        0x1_0100,
        0,
        1,
        0xbf80_0000_0000_0000,
        0,
        0,
        u64::from(token),
    ];
    let mut holder = [0u64; 4];
    // SAFETY: by contract: the title's creation native with the cells its own
    // calls pass (shopphotos.rs), the task pinned until polled done.
    let task = unsafe {
        with_program(image, native, || {
            let r = call(image + CREATE_VEHICLE, &cells);
            let task = r[0] as usize;
            if task != 0 {
                let pin: extern "C" fn(*mut u64, u64) = std::mem::transmute(image + TASK_PIN);
                pin(holder.as_mut_ptr(), task as u64);
            }
            task
        })
    }
    .unwrap_or(0);
    let header = read_u64(task).unwrap_or(0) as usize;
    let typed = (native..native + 0x400_0000).contains(&header);
    (task != 0 && holder[0] as u32 != 0 && typed).then_some((task, holder))
}

unsafe fn poll(
    image: usize,
    task: usize,
    holder: &mut [u64; 4],
    since: u64,
    now: u64,
) -> Option<([u64; 2], u8)> {
    let b = read(task, 0x40)?;
    let status = b.get(0x12).copied().unwrap_or(0);
    if !(status == 5 || status == 6 || status == 7 || now > since + 30_000) {
        return None;
    }
    let entity = [u64_at(&b, 0x28), u64_at(&b, 0x30)];
    // SAFETY: by contract.
    unsafe {
        let unpin: extern "C" fn(*mut u64) = std::mem::transmute(image + TASK_UNPIN);
        unpin(holder.as_mut_ptr());
        let exists =
            entity[0] != 0 && call(image + DOES_EXIST, &[entity[0], entity[1]])[0] & 0xff != 0;
        Some((if exists { entity } else { [0; 2] }, status))
    }
}

unsafe fn settle(image: usize, e: [u64; 2], at: [f32; 4]) -> ([f32; 3], bool) {
    // SAFETY: by contract, throughout.
    unsafe {
        call(image + MISSION_ENTITY, &[e[0], e[1], 1, 1]);
        let q = place([at[0], at[1], at[2] + 0.3]);
        call(
            image + SET_COORDS_NO_OFFSET,
            &[e[0], e[1], q[0], q[1], 0, 0, 0, 0],
        );
        let rot = place([0.0, 0.0, at[3].to_radians()]);
        call(image + SET_ROTATION, &[e[0], e[1], rot[0], rot[1], 2, 1]);
        let grounded = call(image + ON_GROUND, &[e[0], e[1], 0, 0, 0])[0] & 0xff != 0;
        call(image + FREEZE, &[e[0], e[1], 1]);
        call(image + ENGINE_ON, &[e[0], e[1], 0, 1, 0]);
        (
            unplace(&call(image + GET_COORDS, &[e[0], e[1], 1])),
            grounded,
        )
    }
}
unsafe fn parts(image: usize, v: [u64; 2]) -> Option<(usize, usize, usize)> {
    // SAFETY: the title's own lookups (no writes), by contract.
    unsafe {
        let of_handle: extern "C" fn(*const u64) -> usize =
            std::mem::transmute(image + VEHICLE_OF_HANDLE);
        let veh = of_handle(v.as_ptr());
        if veh == 0 {
            return None;
        }
        let id = u32_at(&read(veh + 0x9c, 4)?, 0);
        let modc: extern "C" fn(u32) -> usize = std::mem::transmute(image + MOD_COMPONENT);
        let shc: extern "C" fn(u32) -> usize = std::mem::transmute(image + SHADER_COMPONENT);
        Some((veh, modc(id), shc(id)))
    }
}

pub(super) unsafe fn tie_of(image: usize, v: [u64; 2]) -> (u32, [u32; 4]) {
    // SAFETY: the title's lookups, read only.
    unsafe {
        let Some((veh, _, _)) = parts(image, v) else {
            return (0, [0; 4]);
        };
        let Some(id) = read(veh + 0x9c, 4).map(|b| u32_at(&b, 0)) else {
            return (0, [0; 4]);
        };
        let ext: extern "C" fn(u32) -> usize = std::mem::transmute(image + VEHICLE_EXTENSION);
        let e = ext(id);
        if e == 0 {
            return (0, [0; 4]);
        }
        let Some(b) = read(e + 0x1030, 0x18) else {
            return (0, [0; 4]);
        };
        // FUN_1410ff7b0 turns the script GUID words w0..w3 into the qwords
        // w1|w0<<32 and w3|w2<<32 before FUN_145de4a50 stores them here: the
        // extension holds w1 w0 w3 w2 (run 913: 3f1babaf 40d8afd4 last).
        (
            u32_at(&b, 0),
            [
                u32_at(&b, 12),
                u32_at(&b, 8),
                u32_at(&b, 20),
                u32_at(&b, 16),
            ],
        )
    }
}
static VEHICLES: LazyLock<Vec<(u32, u64)>> = LazyLock::new(|| {
    include_str!("vehicles.tsv")
        .lines()
        .filter_map(|line| {
            let (key, name) = line.split_once('\t')?;
            let item = u32::from_str_radix(key.trim_start_matches("0x"), 16).ok()?;
            Some((
                item,
                crate::shoprooms::mm3(&name.trim().to_ascii_lowercase()),
            ))
        })
        .collect()
});

/// The full model key for matching a physical vehicle with its spec item.
pub(crate) fn vehicle_model(key: u32) -> Option<u64> {
    VEHICLES.iter().find(|v| v.0 == key).map(|v| v.1)
}

const IS_THREAD_ACTIVE: Addr = Addr(0x446_9a40);
#[derive(Default)]
struct State {
    next: u64,
    check: u64,
    maker: Option<Maker>,
}
pub fn tick(image: usize, handler: usize) {
    static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);
    let Ok(mut state) = STATE.try_lock() else {
        return;
    };
    let now = crate::shop::now_ms();
    if image == 0 || handler == 0 || (now < state.next && !crate::shop_events::preview_pending()) {
        return;
    }
    state.next = now + 100;
    // Same script callback and native task ownership as the original showroom.
    unsafe {
        let me = call(handler, &[]);
        let me = [me[0], me[1]];
        if me == [0, 0] {
            return;
        }
        let thread = call(image + THREAD_ID, &[])[0] as u32;
        if thread == 0 {
            return;
        }
        let pos = unplace(&call(image + GET_ENTITY_COORDS, &[me[0], me[1], 1]));
        if !pos.iter().all(|v| v.is_finite()) {
            return;
        }
        if let Some(m) = state.maker
            && now >= state.check
        {
            state.check = now + 2000;
            if call(image + IS_THREAD_ACTIVE, &[u64::from(m.thread), 0])[0] & 0xff == 0 {
                state.maker = None;
            }
        }
        if state.maker.is_none()
            && let Some(prog) = program(image)
        {
            let native = if program_name(prog) == NATIVE_MODULE {
                Some(prog)
            } else {
                import_program(prog, NATIVE_MODULE)
            };
            if let Some(native) = native.filter(|&n| {
                token_of(n, PROP_TASK).is_some() && token_of(n, VEHICLE_TASK).is_some()
            }) {
                tracing::info!("Display thread {thread:#x} ready");
                state.maker = Some(Maker { thread, native });
            }
        }
        if let Some(m) = state.maker.filter(|m| m.thread == thread) {
            pickup::tick(image, m.native, me, pos, now);
            delivery::tick(image, me, now);
            estate_map::tick(image, thread, me, now);
        }
        let waiting = display::tick(image, state.maker, thread, me, pos, now);
        state.next = if waiting {
            0
        } else if pickup::waiting() && state.maker.is_some() {
            // Give the owner thread a chance to poll the pinned creation task.
            if state.maker.is_some_and(|m| m.thread == thread) {
                now + 12
            } else {
                0
            }
        } else {
            display::next_tick(now)
        };
    }
}
const CREATE_VEHICLE: Addr = Addr(0x4a8_0260);
const DELETE_VEHICLE: Addr = Addr(0x4a8_0530);
const DOES_EXIST: Addr = Addr(0x3c0_7510);
const GET_COORDS: Addr = Addr(0x3c0_9d00);
const SET_COORDS_NO_OFFSET: Addr = Addr(0x3c1_36d0);
const SET_ROTATION: Addr = Addr(0x3c1_4d00);
const FREEZE: Addr = Addr(0x3c0_8a00);
const MISSION_ENTITY: Addr = Addr(0x3c1_2f00);
const ON_GROUND: Addr = Addr(0x4a9_4020);
const ENGINE_ON: Addr = Addr(0x4a9_3160);
const REQUEST_MODEL: Addr = Addr(0x446_1060);
const MODEL_RELEASE: Addr = Addr(0x446_0770);
const HAS_MODEL_LOADED: Addr = Addr(0x446_95e0);
const INTERIOR_AT: Addr = Addr(0x3e8_5d40);
const INTERIOR_OF: Addr = Addr(0x3e8_5e00);
const MOD_ITEMS: Addr = Addr(0x4a8_44f0);
const DIRT_SET: Addr = Addr(0x4a9_2aa0);
const PRESETS: Addr = Addr(0x4a8_5620);
const APPLY_PRESET: Addr = Addr(0x4a7_e950);
const VEHICLE_OF_HANDLE: Addr = Addr(0xd3_5050);
const MOD_COMPONENT: Addr = Addr(0x4e6_8150);
const VEHICLE_TASK: u64 = 0xb160_382e_3f59_ff92;
const GET_ENTITY_COORDS: Addr = Addr(0x3c0_9d00);
const GET_ENTITY_MODEL: Addr = Addr(0x3c0_a460);
const THREAD_ID: Addr = Addr(0x446_8ff0);
const LOS_PROBE: Addr = Addr(0x446_2e00);
const SHAPE_RESULT: Addr = Addr(0x445_f390);
const CREATE_CAMERA: Addr = Addr(0x3cc_fe80);
const SET_CAM_COORD: Addr = Addr(0x3cd_6540);
const POINT_CAM_AT_COORD: Addr = Addr(0x3cd_5500);
const SET_CAM_FOV: Addr = Addr(0x3cd_6640);
const SET_CAM_ACTIVE: Addr = Addr(0x3cd_64a0);
const RENDER_SCRIPT_CAMS: Addr = Addr(0x3cd_5ee0);
const DESTROY_CAM: Addr = Addr(0x3cd_00e0);
const SCRIPT_OWNER: Addr = Addr(0x4f6_1e80);
const SCRIPTED_CAMERA: u64 = 0x0192_86a9;
const MODEL_DIMENSIONS: Addr = Addr(0x3e8_67b0);
const PED_POOL: Addr = Addr(0xabb_6918);
const ENTITY_HANDLE: Addr = Addr(0x2a_6520);
const TASK_PIN: Addr = Addr(0x381_a110);
const TASK_UNPIN: Addr = Addr(0x205_d410);
const PROP_TASK: u64 = 0x5a67_ca80_1eb4_3ec7;
const NATIVE_MODULE: u32 = 0x4839_1b87;
const VEHICLE_POOL_OWNER: Addr = Addr(0xabb_e8c8);
pub(crate) const RESERVE_FOR_GAME: i32 = 120;
const SHADER_COMPONENT: Addr = Addr(0x4ec_8c40);
const VEHICLE_EXTENSION: Addr = Addr(0x50d_a490);
unsafe fn measured_box(image: usize, model: u64, limit: f32) -> Option<([f32; 3], [f32; 3])> {
    let mut lo = [0u64; 4];
    let mut hi = [0u64; 4];
    // SAFETY: by contract; the native writes one vector into each buffer.
    unsafe {
        call(
            image + MODEL_DIMENSIONS,
            &[model, lo.as_mut_ptr() as u64, hi.as_mut_ptr() as u64],
        )
    };
    let (lo, hi) = (unplace(&lo), unplace(&hi));
    let ok = (0..3).all(|k| {
        lo[k].is_finite() && hi[k].is_finite() && hi[k] - lo[k] > 0.002 && hi[k] - lo[k] < limit
    });
    ok.then_some((lo, hi))
}

fn i16_at(b: &[u8], at: usize) -> i16 {
    b.get(at..at + 2)
        .map_or(0, |c| i16::from_le_bytes([c[0], c[1]]))
}
