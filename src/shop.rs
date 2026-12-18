//! Vehicle orders, inventory and garage delivery. Adapted from PandaMart v6.
use crate::catalog as menu;
use crate::modaddr::Addr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;
#[path = "estates.rs"]
pub(crate) mod estates;

/// Handlers by their offsets in the image (build 1794606036).
const PLAYER_PED_ID: Addr = Addr(0x450_4480);
const GET_ENTITY_COORDS: Addr = Addr(0x3c0_9d00);
pub(crate) const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
pub(crate) const ADD_REQUEST: Addr = Addr(0x3e8_9820);
const ADD_TYPE: u64 = 0xf6d4_fcb9_b1a6_f05f;
const ADD_KIND: u32 = 0x05a6_c39d;
pub(crate) const COST_KEY: u32 = 0xf845_93a4;
const PERSONAL_STORAGE_CITY: [u32; 4] = [0x8000_0000, 0, 0x40d8_afd4, 0xcf45_7ea7];
const SLOT_VEHICLE_0: u32 = 0x2255_fa35;
pub(crate) fn cells(n: usize) -> &'static mut [u64] {
    Box::leak(vec![0u64; n].into_boxed_slice())
}

/// A script array as the natives read it: count at +8, stride at +0x10,
/// elements from +0x28.
fn array(count: u32, stride: u32, data: &[u8]) -> *const u64 {
    let a = cells(5 + data.len().div_ceil(8) + 1);
    a[1] = u64::from(count) | u64::from(count) << 32;
    a[2] = u64::from(stride);
    // SAFETY: `a` has room for the header's 0x28 bytes and `data` after it.
    unsafe {
        std::ptr::copy_nonoverlapping(
            data.as_ptr(),
            a.as_mut_ptr().cast::<u8>().add(0x28),
            data.len(),
        )
    };
    a.as_ptr()
}

/// The cost key that takes nothing (a Manchez had with it unpaid, run 51).
pub(crate) const FREE_KEY: u32 = 0x82f1_e033;
/// The add request's struct for `count` of item `key` under `parent` in
/// `slot`, asked with `cost_key`, paid from the cash items `payers` in turn
/// (none: unpaid). Uses no shared setting (shopmoney.rs builds with it).
pub(crate) fn add_struct_paid(
    key: u32,
    count: u32,
    parent: [u32; 4],
    slot: u32,
    cost_key: u32,
    payers: &[[u32; 4]],
) -> *const u64 {
    ADD_SENT.store(
        STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1,
        Ordering::Relaxed,
    );
    let kind = cells(4);
    kind[2] = ADD_TYPE;
    let mut place = Vec::new();
    for w in parent {
        place.extend_from_slice(&w.to_le_bytes());
    }
    place.extend_from_slice(&slot.to_le_bytes());
    let places = array(1, 0x14, &place);
    let mut to = [0u8; 16];
    to[8..].copy_from_slice(&(places as u64).to_le_bytes());
    let destinations = array(1, 0x10, &to);
    let s = cells(16);
    s[0] = kind.as_ptr() as u64;
    s[1] = u64::from(ADD_KIND);
    s[2] = u64::from(key) << 32;
    s[3] = u64::from(count) | u64::from(cost_key) << 32;
    s[5] = destinations as u64;
    // The cash items that pay, as the game's registration names them
    // (currency_cash, then the items' GUIDs).
    if !payers.is_empty() {
        let mut guid = Vec::new();
        for p in payers {
            for w in p {
                guid.extend_from_slice(&w.to_le_bytes());
            }
        }
        let list = array(payers.len() as u32, 0x10, &guid);
        let mut cost = [0u8; 16];
        cost[..4].copy_from_slice(&0x7c40_7083u32.to_le_bytes());
        cost[8..].copy_from_slice(&(list as u64).to_le_bytes());
        s[7] = array(1, 0x10, &cost) as u64;
    }
    s.as_ptr()
}
const GET_ITEM: Addr = Addr(0x3e8_a4b0);
const ITEM_CHILD: Addr = Addr(0x3e8_a3f0);
const GUID_FROM_ITEMID: Addr = Addr(0x3e8_a200);
#[derive(Clone, Copy)]
pub(crate) struct Item {
    pub(crate) guid: [u32; 4],
    pub(crate) id: u32,
    pub(crate) parent: [u32; 4],
    pub(crate) slot: u32,
    pub(crate) count: i64,
}

fn item_of(out: &[u32; 64]) -> Item {
    Item {
        guid: [out[0], out[1], out[2], out[3]],
        id: out[4],
        parent: [out[5], out[6], out[7], out[8]],
        slot: out[9],
        count: i64::from(out[12]) | i64::from(out[13]) << 32,
    }
}

/// The item with `guid`, if the inventory has it.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn get_item(image: usize, inventory: u32, guid: [u32; 4]) -> Option<Item> {
    let mut key = [0u32; 16];
    key[..4].copy_from_slice(&guid);
    let mut out = [0u32; 64];
    // SAFETY: by contract; both buffers are larger than what the native uses.
    let ok = unsafe {
        call(
            image + GET_ITEM,
            &[
                u64::from(inventory),
                key.as_mut_ptr() as u64,
                out.as_mut_ptr() as u64,
                0,
            ],
        )
    };
    (ok[0] & 0xff != 0 && out[0] == 0x8000_0000).then(|| item_of(&out))
}

/// The children of `guid`, at most 1024.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn children(image: usize, inventory: u32, guid: [u32; 4]) -> Vec<Item> {
    let mut all = Vec::new();
    for index in 0..1024u64 {
        let mut key = [0u32; 16];
        key[..4].copy_from_slice(&guid);
        let mut out = [0u32; 64];
        // SAFETY: by contract; both buffers are larger than what the native uses.
        let ok = unsafe {
            call(
                image + ITEM_CHILD,
                &[
                    u64::from(inventory),
                    key.as_mut_ptr() as u64,
                    index,
                    out.as_mut_ptr() as u64,
                ],
            )
        };
        if ok[0] & 0xff == 0 || out[0] != 0x8000_0000 {
            break;
        }
        all.push(item_of(&out));
    }
    all
}
const MOVE_REQUEST: Addr = Addr(0x3e8_afa0);
const MOVE_TYPE: u64 = 0x9d55_8bed_baf4_7087;
const MOVE_KIND: u32 = 0xdfad_cfb3;
const MOVE_WORD: u32 = 0x74b3_1be3;
/// garage_01, garage_02, garage_03 with the vehicle spots each is said to
/// have, and slotid_vehicle_0..2.
pub(crate) const GARAGES: [(u32, usize); 3] =
    [(0xb614_395b, 1), (0x87d5_5cde, 2), (0xfb90_4456, 3)];
const VEHICLE_SLOTS: [u32; 3] = [0x2255_fa35, 0x1142_580e, joaat(b"slotid_vehicle_2")];

/// The title's name hash (Jenkins one-at-a-time, lower case).
pub(crate) const fn joaat(name: &[u8]) -> u32 {
    let mut h = 0u32;
    let mut i = 0;
    while i < name.len() {
        h = h.wrapping_add(name[i].to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// The move request's struct: `item` under `parent` in `slot`.
fn move_struct(item: [u32; 4], parent: [u32; 4], slot: u32) -> *const u64 {
    move_struct_count(item, parent, slot, 1)
}

/// The move request's struct, `count` of the item (shopprobe.rs: part of a
/// cash stack into another account), and the native.
pub(crate) fn move_struct_count(
    item: [u32; 4],
    parent: [u32; 4],
    slot: u32,
    count: u32,
) -> *const u64 {
    let kind = cells(4);
    kind[2] = MOVE_TYPE;
    let s = cells(16);
    s[0] = kind.as_ptr() as u64;
    let mut words = [0u32; 32];
    words[2] = MOVE_KIND;
    words[4] = MOVE_WORD;
    words[5..9].copy_from_slice(&item);
    words[9..13].copy_from_slice(&parent);
    words[13] = slot;
    words[14] = count;
    for (i, pair) in words.chunks(2).enumerate().skip(1) {
        s[i] = u64::from(pair[0]) | u64::from(pair[1]) << 32;
    }
    s.as_ptr()
}

/// The request the title sends on a vehicle item when it is registered
/// (flag 1) or stored (flag 0): native 0x14CF9C31606769B5, struct type
/// 0x79458ebd7706446f, kind 0x5fc0cebb, the item's GUID, the flag. The
/// phone's personal list reads the bit it sets (0x0AAC99DD4E228B5E).
pub(crate) const EQUIP_REQUEST: Addr = Addr(0x3e8_b790);
pub(crate) fn equip_struct(item: [u32; 4], on: bool, data: u64) -> *const u64 {
    let kind = cells(4);
    kind[2] = 0x7945_8ebd_7706_446f_u64.wrapping_neg();
    let s = cells(16);
    s[0] = kind.as_ptr() as u64;
    let mut words = [0u32; 32];
    words[2] = 0x5fc0_cebb;
    words[4] = MOVE_WORD;
    words[5..9].copy_from_slice(&item);
    words[9] = u32::from(on);
    for (i, pair) in words.chunks(2).enumerate().skip(1) {
        s[i] = u64::from(pair[0]) | u64::from(pair[1]) << 32;
    }
    // +0x28: the item's attached data (a script struct), or none.
    s[5] = data;
    s.as_ptr()
}

/// _INVENTORY_GET_FULL_INVENTORY_ITEM_DATA (inventory, GUID*): the address
/// of the item's attached data as a script struct, or 0.
const FULL_DATA: Addr = Addr(0x3e8_a5d0);

/// A property can have two identical containers. Only the regular
/// container supplies player spaces. The ambient container supplies scenery.
pub(crate) fn player_bays(holder_slot: u32, garage: &Item) -> Option<usize> {
    if holder_slot != joaat(b"slotid_garage_container") || garage.slot != joaat(b"slotid_garage") {
        return None;
    }
    GARAGES.iter().find(|g| g.0 == garage.id).map(|g| g.1)
}

/// Some saves park several vehicles in the same numbered slot. Check
/// occupancy as well as the slot hashes before claiming a free bay.
fn available_slot(id: u32, used: &[u32]) -> Option<u32> {
    let cap = GARAGES.iter().find(|g| g.0 == id)?.1;
    if used.len() >= cap {
        return None;
    }
    VEHICLE_SLOTS[..cap]
        .iter()
        .copied()
        .find(|s| !used.contains(s))
}

fn no_parking() -> String {
    "Garages full. Free a space in My Vehicles. The Parking Lot is separate.".into()
}

/// Every garage item at or below `guid` (`depth` levels), with the slots
/// its children take.
///
/// # Safety
/// As `call`.
unsafe fn garages(
    image: usize,
    inventory: u32,
    guid: [u32; 4],
    depth: usize,
    found: &mut Vec<(Item, Vec<u32>)>,
) {
    // SAFETY: by contract.
    let below = unsafe { children(image, inventory, guid) };
    for c in below {
        if c.id == 0x7c40_7083 {
            continue;
        }
        if GARAGES.iter().any(|g| g.0 == c.id) {
            // SAFETY: read the garage's immediate holder, whose slot
            // distinguishes the player's garage from the ambient one.
            let Some(holder) = (unsafe { get_item(image, inventory, c.parent) }) else {
                continue;
            };
            if player_bays(holder.slot, &c).is_none() {
                continue;
            }
            let taken = unsafe { children(image, inventory, c.guid) }
                .iter()
                .map(|v| v.slot)
                .collect();
            found.push((c, taken));
        } else if depth > 0 {
            // SAFETY: by contract.
            unsafe { garages(image, inventory, c.guid, depth - 1, found) };
        }
    }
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
fn peek(at: usize, len: usize) -> String {
    if at < 0x1_0000 || at >> 47 != 0 {
        return "not a pointer".into();
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults, on
    // memory that cannot be read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    if ok == 0 || got != len {
        return "unreadable".into();
    }
    to.chunks(8)
        .map(|c| c.iter().map(|b| format!("{b:02x}")).collect::<String>() + " ")
        .collect()
}
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static IMAGE: AtomicUsize = AtomicUsize::new(0);
static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// What a native handler is given: the argument cells, the result cells,
/// the number of argument cells.
#[repr(C)]
struct Context {
    args: *mut u64,
    results: *mut u64,
    argc: i32,
    reserved: u32,
}

/// Calls the native handler at `at` with `args`; its four result cells.
///
/// # Safety
/// On a script thread of the title, inside a native call; `at` is a native
/// handler and `args` are what it takes.
pub(crate) unsafe fn call(at: usize, args: &[u64]) -> [u64; 4] {
    if at < 0x1_0000 {
        return [0; 4];
    }
    let mut cells = [0u64; 32];
    cells[..args.len()].copy_from_slice(args);
    let mut results = [0u64; 4];
    let mut context = Context {
        args: cells.as_mut_ptr(),
        results: results.as_mut_ptr(),
        argc: args.len() as i32,
        reserved: 0,
    };
    // SAFETY: by contract.
    let handler: extern "C" fn(*mut Context) = unsafe { std::mem::transmute(at) };
    handler(&mut context);
    results
}
extern "C" fn player_ped_id(context: *mut Context) {
    let original = ORIGINAL.load(Ordering::Acquire);
    // SAFETY: the handler as it was (the detour's trampoline).
    let handler: extern "C" fn(*mut Context) = unsafe { std::mem::transmute(original) };
    handler(context);

    if BUSY.swap(true, Ordering::Acquire) {
        return;
    }
    let image = IMAGE.load(Ordering::Acquire);
    let now = now_ms();
    unsafe {
        crate::modsave::tick(image, original, now);
        crate::shopmoney::tick(image);
    }
    crate::modaddr::tick(image, original);
    buy_tick();
    BUSY.store(false, Ordering::Release);
}
static BUSY: AtomicBool = AtomicBool::new(false);
pub(crate) fn install(image: usize) -> bool {
    crate::modsave::install();
    IMAGE.store(image, Ordering::Relaxed);
    let at = image + PLAYER_PED_ID;
    // SAFETY: a native handler of this exact image; the displaced bytes are
    // found by decoding and refused if they hold or are the target of a
    // branch; the hook has the handler's signature; no title code runs yet.
    match unsafe {
        larp_loader::detour_found(
            at,
            at + 0x30,
            player_ped_id as *const () as usize,
            &ORIGINAL,
        )
    } {
        Ok(()) => {}
        Err(e) => {
            tracing::warn!(
                "shop probe: PLAYER_PED_ID at title+{PLAYER_PED_ID:#x} not detoured: {e}"
            );
            return false;
        }
    }
    estates::install(image);
    let gate = image + UNLOCK_GATE;
    // SAFETY: a whole function of the loaded title; the hook has its shape.
    if let Err(e) = unsafe {
        larp_loader::detour_found(
            gate,
            gate + 0x60,
            unlock_gate as *const () as usize,
            &UNLOCK_GATE_ORIGINAL,
        )
    } {
        tracing::warn!("shop: the unlock question at title+{UNLOCK_GATE:#x} not detoured: {e}");
    }
    let room = image + ROOM_CHECK;
    // SAFETY: a whole function of the loaded title; the hook has its shape.
    if let Err(e) = unsafe {
        larp_loader::detour_found(
            room,
            room + 0x60,
            room_check as *const () as usize,
            &ROOM_CHECK_ORIGINAL,
        )
    } {
        tracing::warn!("shop: the room check at title+{ROOM_CHECK:#x} not detoured: {e}");
    }
    true
}
fn garage_eligible(key: u32) -> Result<(), String> {
    menu::vehicle_price(key)
        .map(|_| ())
        .ok_or_else(|| "Vehicle not for sale.".into())
}
fn price_of(_image: usize, key: u32) -> Option<u32> {
    menu::vehicle_price(key)
}
/// A purchase under way: what is waited for.
enum Step {
    /// The add request; the vehicle items personal storage had before it.
    Add { had: Vec<[u32; 4]> },
    /// The request that gives the bought item its parked-vehicle data.
    Data,
    /// The move into the garage.
    Move,
}

struct Buy {
    step: Step,
    inventory: u32,
    key: u32,
    request: u64,
    since: Instant,
    bought: [u32; 4],
    garage: [u32; 4],
    slot: u32,
    property: u32,
    /// Only the type descriptor is shared between garage records.
    vehicle_type: u64,
    save: u64,
}

static BUY: std::sync::Mutex<Option<Buy>> = std::sync::Mutex::new(None);
static BUY_NEXT_MS: AtomicU64 = AtomicU64::new(0);

/// The state of request `sent` of `inventory`: None when its record is gone.
///
/// # Safety
/// As `call`.
unsafe fn request_state(image: usize, inventory: u32, sent: u64) -> Option<i32> {
    // SAFETY: the title's two lookups, which only read; on a script thread.
    unsafe {
        let inventories = *((image + Addr(0xa92_2bd8)) as *const usize);
        let find_inventory: extern "C" fn(usize, u32) -> usize =
            std::mem::transmute(image + Addr(0xb4_4d50));
        let find_request: extern "C" fn(usize, u32) -> usize =
            std::mem::transmute(image + Addr(0xc3_8260));
        let inv = find_inventory(inventories, inventory);
        if inv == 0 {
            return None;
        }
        let record = find_request(*((inv + 0x10) as *const usize), sent as u32);
        if record != 0 && matches!(*((record + 0xec) as *const i32), 5 | 6) {
            let key = (record, *((record + 0xec) as *const i32));
            let mut seen = RECORDS_SEEN.lock().unwrap();
            if !seen.contains(&key) {
                seen.push(key);
                tracing::info!(
                    "shop record: request {sent:#x} state {}: {}",
                    key.1,
                    peek(record, 0x180)
                );
            }
        }
        (record != 0).then(|| *((record + 0xec) as *const i32))
    }
}

static RECORDS_SEEN: std::sync::Mutex<Vec<(usize, i32)>> = std::sync::Mutex::new(Vec::new());

pub(crate) unsafe fn cash_items(
    image: usize,
    inventory: u32,
    guid: [u32; 4],
    depth: usize,
    found: &mut Vec<Item>,
) {
    // SAFETY: by contract.
    for c in unsafe { children(image, inventory, guid) } {
        if c.id == 0x7c40_7083 {
            found.push(c);
        } else if depth > 0 && !GARAGES.iter().any(|g| g.0 == c.id) {
            // SAFETY: by contract.
            unsafe { cash_items(image, inventory, c.guid, depth - 1, found) };
        }
    }
}

/// Vehicle inventory data, including personal cars whose property is zero.
///
/// # Safety
/// As `call`.
unsafe fn vehicle_data(image: usize, inventory: u32, guid: [u32; 4]) -> Option<[u64; 14]> {
    let mut key = [0u64; 8];
    key[0] = u64::from(guid[0]) | u64::from(guid[1]) << 32;
    key[1] = u64::from(guid[2]) | u64::from(guid[3]) << 32;
    // SAFETY: by contract; the result is the title's block of 0x70 bytes.
    unsafe {
        let at = call(
            image + FULL_DATA,
            &[u64::from(inventory), key.as_ptr() as u64],
        )[0] as usize;
        if at < 0x1_0000 || at >> 47 != 0 {
            return None;
        }
        let mut data = [0u64; 14];
        data.copy_from_slice(std::slice::from_raw_parts(at as *const u64, 14));
        (data[0] != 0).then_some(data)
    }
}

/// Only parked records can be donors for garage operations.
///
/// # Safety
/// As `call`.
pub(crate) unsafe fn data_of(image: usize, inventory: u32, guid: [u32; 4]) -> Option<[u64; 14]> {
    // SAFETY: by contract.
    unsafe { vehicle_data(image, inventory, guid) }.filter(|d| d[5] as u32 != 0)
}

#[path = "shopregistration.rs"]
pub(crate) mod registration;
/// The start of a purchase of item `key`: where it will go, what pays, and
/// the add request sent. The reason when it cannot start.
///
/// # Safety
/// As `call`.
unsafe fn buy_start(image: usize, key: u32) -> Result<Buy, String> {
    garage_eligible(key)?;
    // SAFETY: by contract; all reads but the add request at the end.
    unsafe {
        let me = call(ORIGINAL.load(Ordering::Acquire), &[]);
        if me[0] == 0 && me[1] == 0 {
            return Err("Wait until you are in the game world.".into());
        }
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        let mut top = storage_for_purchase(image, inventory)?;
        while let Some(i) = get_item(image, inventory, top) {
            if i.parent[2] == 0 && i.parent[3] == 0
                || get_item(image, inventory, i.parent).is_none()
            {
                break;
            }
            top = i.parent;
        }
        let mut all = Vec::new();
        garages(image, inventory, top, 4, &mut all);
        let mut target = None;
        let mut donor = None;
        for (g, taken) in &all {
            if target.is_none() {
                target = available_slot(g.id, taken).map(|s| (g.guid, s));
            }
            if donor.is_none() {
                donor = children(image, inventory, g.guid)
                    .into_iter()
                    .find_map(|v| data_of(image, inventory, v.guid));
            }
        }
        let Some((garage, slot)) = target else {
            return Err(no_parking());
        };
        if let Some(d) = donor {
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::Relaxed) {
                tracing::info!(
                    "shop buy: a parked vehicle's data type is at {:#x} (title at {image:#x}): {}",
                    d[0],
                    peek(d[0] as usize, 0x20)
                );
            }
        }
        // With no parked vehicle to take the data type from, our own copy
        // of the descriptor a parked one's block pointed at in run 75
        // (the native checks the hash at +0x10). The rest of the block is
        // written by the data step.
        let vehicle_type = donor.map(|d| d[0]).unwrap_or_else(|| {
            static OURS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            let at = *OURS.get_or_init(|| {
                Box::leak(Box::new([
                    0u64,
                    0x1a1,
                    0x97d4_e296_cbed_e33a,
                    0x0972_8d11_0abc,
                    0,
                    0,
                    0,
                    0,
                ]))
                .as_ptr() as usize
            });
            tracing::info!("shop buy: no parked vehicle here: the data type is our own copy");
            at as u64
        });
        let mut property = 0;
        if let Some(p) = get_item(image, inventory, garage)
            .and_then(|g| get_item(image, inventory, g.parent))
            .and_then(|h| get_item(image, inventory, h.parent))
        {
            property = p.id;
        }
        if property == 0 {
            return Err("Your garage was not found. Nothing was taken.".into());
        }
        let had = children(image, inventory, personal_storage())
            .into_iter()
            .map(|c| c.guid)
            .collect();
        // The ways the database lets this item be had: the cash one the
        // shop uses, and one that takes nothing (run 51).
        let n = (call(image + COSTS_COUNT, &[u64::from(key), 0])[0] as u32).min(8);
        let mut keys = Vec::new();
        for i in 0..n {
            let mut out = [0u64; 64];
            if call(
                image + COST,
                &[u64::from(key), u64::from(i), out.as_mut_ptr() as u64, 0, 0],
            )[0] & 0xff
                != 0
            {
                keys.push(out[0] as u32);
            }
        }
        if keys.is_empty() && lend_costs(image) {
            let n = (call(image + COSTS_COUNT, &[u64::from(key), 0])[0] as u32).min(8);
            for i in 0..n {
                let mut out = [0u64; 64];
                if call(
                    image + COST,
                    &[u64::from(key), u64::from(i), out.as_mut_ptr() as u64, 0, 0],
                )[0] & 0xff
                    != 0
                {
                    keys.push(out[0] as u32);
                }
            }
        }
        tracing::info!("shop buy: item {key:#x}: cost keys {keys:x?}");
        if keys.is_empty() {
            // Runs 52 and 53: asked for with any cost or none, it is refused.
            return Err("This vehicle is not for sale. Nothing was taken.".into());
        }
        let paid = PAID
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|p| p.0 == key);
        if paid && !keys.contains(&FREE_KEY) {
            return Err("This vehicle cannot be delivered. Nothing was taken.".into());
        }

        if !paid {
            return Err("No payment confirmation.".into());
        }

        // Payment was verified by prepay_tick. Register the item once, without
        // asking the game to charge a second time.
        let row = add_struct_paid(key, 1, personal_storage(), storage_slot(key), FREE_KEY, &[]);
        let request =
            call(image + ADD_REQUEST, &[u64::from(inventory), row as u64])[0] & 0xffff_ffff;
        tracing::info!("Prepaid vehicle {key:#x}, request {request:#x}, garage slot {slot:#x}");
        if request == 0 {
            return Err("The game refused the purchase.".into());
        }
        Ok(Buy {
            step: Step::Add { had },
            inventory,
            key,
            request,
            since: Instant::now(),
            bought: [0; 4],
            garage,
            slot,
            property,
            vehicle_type,
            save: crate::modsave::generation(),
        })
    }
}
/// The spec item of a catalogue model name (vehicles.tsv), if listed.
pub(crate) fn spec_item_of(model: &str) -> Option<u32> {
    include_str!("vehicles.tsv")
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .find(|(_, m)| m.trim().eq_ignore_ascii_case(model))
        .and_then(|(k, _)| u32::from_str_radix(k.trim_start_matches("0x"), 16).ok())
}
/// Fresh garage data for a purchase. A parked car may have an owner,
/// repair bill, saved parts key and preset of its own. Only its type
/// descriptor belongs in a different car's record (runs 34 and 35).
fn purchase_data(vehicle_type: u64, slot: u32, serial: u32, property: u32) -> [u64; 14] {
    let mut data = [0; 14];
    data[0] = vehicle_type;
    data[1] = u64::from(slot) << 32;
    data[2] = u64::from(registration::serial(serial)) << 32;
    data[4] = u64::from(registration::PARKED) << 32;
    data[5] = u64::from(property);
    data[6] = 1 << 32;
    data
}

/// The purchase's next step once its request has ended well; Ok(true) when
/// the purchase is complete.
///
/// # Safety
/// As `call`.
unsafe fn buy_next(image: usize, b: &mut Buy) -> Result<bool, String> {
    // SAFETY: by contract.
    unsafe {
        let sent = match &b.step {
            Step::Add { had } => {
                let new = children(image, b.inventory, personal_storage())
                    .into_iter()
                    .find(|c| c.id == b.key && !had.contains(&c.guid));
                let Some(new) = new else {
                    // The inventory can appear a few frames after the request result.
                    // Poll the original request without registering a second vehicle.
                    if b.since.elapsed().as_secs() < 3 {
                        return Ok(false);
                    }
                    return Err("The game did not confirm the vehicle. Check My Vehicles.".into());
                };
                // The temporary personal slot may be full. Never extend
                // its exception into the garage move or a later delivery.
                OVERFILL.store(0, Ordering::Relaxed);
                b.bought = new.guid;
                let data = Box::leak(Box::new(purchase_data(
                    b.vehicle_type,
                    b.slot,
                    new.guid[3],
                    b.property,
                )));
                b.step = Step::Data;
                call(
                    image + EQUIP_REQUEST,
                    &[
                        u64::from(b.inventory),
                        equip_struct(new.guid, false, data.as_ptr() as u64) as u64,
                    ],
                )
            }
            Step::Data => {
                b.step = Step::Move;
                call(
                    image + MOVE_REQUEST,
                    &[
                        u64::from(b.inventory),
                        move_struct(b.bought, b.garage, b.slot) as u64,
                    ],
                )
            }
            Step::Move => {
                // A vanished request is not proof of parking. Allow the
                // replicated inventory to catch up before reporting failure.
                let parked = get_item(image, b.inventory, b.bought)
                    .is_some_and(|v| v.id == b.key && v.parent == b.garage && v.slot == b.slot);
                if !parked {
                    if b.since.elapsed().as_secs() < 3 {
                        return Ok(false);
                    }
                    return Err("The game did not confirm the garage spot. Check My Vehicles before trying again.".into());
                }
                tracing::info!(
                    "shop buy: garage confirmed for {:08x}:{:08x} slot {:08x}",
                    b.bought[2],
                    b.bought[3],
                    b.slot
                );
                registration::parked(image, b.inventory, b.bought, b.key);
                crate::shoprooms::stock::purchased(b.bought, b.key);
                return Ok(true);
            }
        };
        b.request = sent[0] & 0xffff_ffff;
        b.since = Instant::now();
        tracing::info!(
            "shop buy: item {:08x}:{:08x}: next request {:#x}",
            b.bought[2],
            b.bought[3],
            b.request
        );
        if b.request == 0 {
            Err("The game refused the purchase. Look for the vehicle in My Vehicles.".into())
        } else {
            Ok(false)
        }
    }
}

#[path = "market.rs"]
pub(crate) mod market;
#[path = "showroom.rs"]
pub(crate) mod showroom;
fn buy_tick() {
    let now = STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64;
    if now < BUY_NEXT_MS.load(Ordering::Relaxed) {
        return;
    }
    showroom::display(now);
    let image = IMAGE.load(Ordering::Relaxed);
    if unsafe { prepay_tick(image) } {
        BUY_NEXT_MS.store(now + 5, Ordering::Relaxed);
        return;
    }
    let Ok(mut guard) = BUY.try_lock() else {
        return;
    };
    BUY_NEXT_MS.store(
        now + if guard.is_some() { 5 } else { 100 },
        Ordering::Relaxed,
    );
    let name = |key: u32| {
        menu::catalog()
            .iter()
            .find(|e| e.key == key)
            .map_or_else(|| format!("{key:#x}"), menu::shown)
    };
    // SAFETY: inside a script's call of a native, on its thread; the
    // handlers are this image's and take these arguments.
    unsafe {
        let Some(b) = guard.as_mut() else {
            if !market::tick(image, now) {
                showroom::dispatch(image, now);
            }
            return;
        };

        if !same_save(
            b.save,
            crate::modsave::generation(),
            crate::modsave::ready(),
        ) {
            let _ = PAID.lock().unwrap_or_else(|e| e.into_inner()).take();
            showroom::finish(
                b.key,
                false,
                "Save changed. Check your balance and garage before trying again.",
            );
            *guard = None;
            return;
        }
        let state = request_state(image, b.inventory, b.request);
        let result = match state {
            Some(6) => Err("The game refused the purchase.".to_owned()),
            Some(5) | None => buy_next(image, b),
            Some(_) if b.since.elapsed().as_secs() >= 30 => {
                Err("The game did not answer. Try again.".to_owned())
            }
            Some(_) => return,
        };
        match result {
            Ok(false) => {}
            Ok(true) => {
                let parked =
                    get_item(image, b.inventory, b.bought).is_some_and(|i| i.parent == b.garage);
                let prepaid = PAID
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                    .filter(|x| x.0 == b.key);

                let price = prepaid
                    .map(|(_, price)| format!("for {}", crate::shopmoney::money(i64::from(price))))
                    .unwrap_or_default();
                let text = if parked {
                    format!(
                        "{} is now yours, {price}. Find it in My Vehicles, under Garage.",
                        name(b.key)
                    )
                } else {
                    format!(
                        "{} is now yours, {price}. It is not in your garage: look in My Vehicles.",
                        name(b.key)
                    )
                };
                tracing::info!("shop buy: done: {text}");
                showroom::finish(b.key, parked, &text);
                *guard = None;
                menu::status(text);
            }
            Err(why) => {
                tracing::warn!("shop buy: item {:#x} failed: {why}", b.key);
                let back = give_back(image, b.inventory, b.key);
                let text = format!("{} not bought. {why}{back}", name(b.key));
                showroom::finish(b.key, false, &text);
                *guard = None;
                menu::status(text);
            }
        }
    }
}
static PREPAY: std::sync::Mutex<Option<(u32, u32, u64, u64)>> = std::sync::Mutex::new(None);
static PAID: std::sync::Mutex<Option<(u32, u32)>> = std::sync::Mutex::new(None);
unsafe fn prepay_start(image: usize, key: u32) -> bool {
    let name = menu::catalog()
        .iter()
        .find(|e| e.key == key)
        .map_or_else(|| format!("{key:#x}"), menu::shown);
    // SAFETY: by contract, throughout.
    unsafe {
        let me = call(ORIGINAL.load(Ordering::Acquire), &[]);
        if me[0] == 0 && me[1] == 0 {
            return false;
        }
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        let Some(price) = price_of(image, key) else {
            tracing::info!("shop pay: {name} ({key:#x}): no price in the cost table; as before");
            return false;
        };
        // What would refuse the item after the payment is looked at first
        // (a large price may not fit back into accounts with limits).
        lend_costs(image);
        if let Err(why) = vehicle_check(image, inventory, key) {
            tracing::warn!("shop pay: {name}: not bought: {why}");
            menu::status(format!("{name} not bought. {why}"));
            return true;
        }
        let save = crate::modsave::generation();
        match crate::shopmoney::start(
            image,
            inventory,
            crate::shopmoney::Ask::Charge(price),
            "a shop purchase",
        ) {
            Ok(ticket) => {
                tracing::info!(
                    "shop pay: {name} ({key:#x}): taking the game's price {} first",
                    crate::shopmoney::money(i64::from(price))
                );
                *PREPAY.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some((key, price, ticket, save));
                menu::status(format!(
                    "Paying {} for {name}.",
                    crate::shopmoney::money(i64::from(price))
                ));
            }
            Err(why) => {
                tracing::warn!("shop pay: {name}: not bought: {why}");
                menu::status(format!("{name} not bought. {why}"));
            }
        }
        true
    }
}
unsafe fn prepay_tick(image: usize) -> bool {
    let mut pre = PREPAY.lock().unwrap_or_else(|e| e.into_inner());
    let Some((key, price, ticket, save)) = *pre else {
        return false;
    };
    let Some(o) = crate::shopmoney::take(ticket) else {
        return true;
    };
    *pre = None;
    drop(pre);
    let name = menu::catalog()
        .iter()
        .find(|e| e.key == key)
        .map_or_else(|| format!("{key:#x}"), menu::shown);
    if !same_save(save, crate::modsave::generation(), crate::modsave::ready()) {
        showroom::finish(
            key,
            false,
            "Save changed. Check your balance and garage before trying again.",
        );
        return false;
    }
    if !o.charged() {
        tracing::warn!(
            "shop pay: {name}: the price was not taken: {} (cash moved {})",
            o.why(),
            o.delta()
        );
        let why = o.why();
        menu::status(format!("{name} not bought: {why}. Nothing was taken."));
        showroom::finish(key, false, &menu::status_text());
        return false;
    }
    tracing::info!(
        "shop pay: {name}: {} taken; now the item, the game's free way",
        crate::shopmoney::money(i64::from(price))
    );
    *PAID.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, price));
    // SAFETY: by contract.
    unsafe {
        match buy_start(image, key) {
            Ok(b) => {
                *BUY.lock().unwrap_or_else(|e| e.into_inner()) = Some(b);
                menu::status(format!("Paid. Buying {name}."));
            }
            Err(why) => {
                let back = give_back(image, 0, key);
                menu::status(format!("{name} not bought. {why}{back}"));
                showroom::finish(key, false, &menu::status_text());
            }
        }
    }
    false
}
unsafe fn vehicle_check(image: usize, inventory: u32, key: u32) -> Result<(), String> {
    garage_eligible(key)?;
    // SAFETY: by contract; reads.
    unsafe {
        let mut top = storage_for_purchase(image, inventory)?;
        while let Some(i) = get_item(image, inventory, top) {
            if i.parent[2] == 0 && i.parent[3] == 0
                || get_item(image, inventory, i.parent).is_none()
            {
                break;
            }
            top = i.parent;
        }
        let mut all = Vec::new();
        garages(image, inventory, top, 4, &mut all);
        let with_space = all
            .iter()
            .filter(|(g, taken)| available_slot(g.id, taken).is_some())
            .count();
        tracing::info!(
            "shop garages: save {} inventory {inventory:#x}, {} player garages, {with_space} with space",
            crate::modsave::generation(),
            all.len()
        );
        if all.is_empty() {
            return Err("No personal garage found. Purchases cannot go to the Parking Lot.".into());
        }
        if with_space == 0 {
            return Err(no_parking());
        }
        let n = (call(image + COSTS_COUNT, &[u64::from(key), 0])[0] as u32).min(8);
        let has_free = (0..n).any(|i| {
            let mut out = [0u64; 64];
            call(
                image + COST,
                &[u64::from(key), u64::from(i), out.as_mut_ptr() as u64, 0, 0],
            )[0] & 0xff
                != 0
                && out[0] as u32 == FREE_KEY
        });
        if !has_free {
            return Err("This vehicle cannot be delivered. Nothing was taken.".into());
        }
        Ok(())
    }
}

/// A paid purchase of `key` failed: its price is given back (shopmoney
/// income). The words for the status line.
///
/// # Safety
/// As `call`.
unsafe fn give_back(image: usize, inventory: u32, key: u32) -> String {
    let Some((_, price)) = PAID
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .filter(|p| p.0 == key)
    else {
        return String::new();
    };
    if price == 0 {
        return String::new();
    }
    // SAFETY: by contract.
    unsafe {
        let inventory = if inventory != 0 {
            inventory
        } else {
            let me = call(ORIGINAL.load(Ordering::Acquire), &[]);
            call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32
        };
        // The money job may still be finishing; a moment later is fine.
        match crate::shopmoney::start(
            image,
            inventory,
            crate::shopmoney::Ask::Income(price),
            "a refund",
        ) {
            Ok(_) => {
                tracing::info!(
                    "shop pay: {key:#x}: the {} taken is given back",
                    crate::shopmoney::money(i64::from(price))
                );
                format!(
                    " Refund requested for {}. Check your balance.",
                    crate::shopmoney::money(i64::from(price))
                )
            }
            Err(e) => {
                tracing::warn!(
                    "shop pay: {key:#x}: the {} taken could not be given back now: {e}",
                    crate::shopmoney::money(i64::from(price))
                );
                format!(
                    " Your {} was not returned yet. {e}",
                    crate::shopmoney::money(i64::from(price))
                )
            }
        }
    }
}
pub(crate) fn now_ms() -> u64 {
    STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64
}
const PROPERTIES_CITY: [u32; 4] = [0x8000_0000, 0, 0x40d8_afd4, 0xcf45_7eaa];
const COSTS_COUNT: Addr = Addr(0x3e8_d040);
const COST: Addr = Addr(0x3e8_cfd0);
const SECOND_COLLECTION: u32 = 0xf773_fc77;
pub(crate) unsafe fn second_collection(image: usize, inventory: u32) -> Option<[u32; 4]> {
    let find = |parent: [u32; 4], id: u32, slot: u32| -> Option<[u32; 4]> {
        let mut key = [0u32; 16];
        key[..4].copy_from_slice(&parent);
        let mut out = [0u32; 64];
        // SAFETY: by contract; both buffers are larger than what the native uses.
        let ok = unsafe {
            call(
                image + GUID_FROM_ITEMID,
                &[
                    u64::from(inventory),
                    key.as_mut_ptr() as u64,
                    u64::from(id),
                    u64::from(slot),
                    out.as_mut_ptr() as u64,
                ],
            )
        };
        (ok[0] & 0xff != 0 && out[0] == 0x8000_0000).then(|| [out[0], out[1], out[2], out[3]])
    };
    find([0; 4], 0x48c5_8e62, 0xa121_2100).and_then(|top| find(top, SECOND_COLLECTION, 0x7802_a00f))
}
pub(crate) const VEHICLE_DONOR: u32 = 0x2077_09b7;
pub(crate) unsafe fn lend_costs(image: usize) -> bool {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.swap(true, Ordering::Relaxed) {
        return false;
    }
    // SAFETY: by contract.
    unsafe {
        let base = *((image + Addr(0xabb_9aa8)) as *const usize);
        if base == 0 {
            DONE.store(false, Ordering::Release);
            return false;
        }
        let table = *((base + 0x30) as *const usize);
        let count = usize::from(*((base + 0x38) as *const u16));
        if table == 0 || count == 0 {
            DONE.store(false, Ordering::Release);
            return false;
        }
        let old = std::slice::from_raw_parts(table as *const [u8; 0x28], count);
        let key_of = |e: &[u8; 0x28]| u32::from_le_bytes([e[0], e[1], e[2], e[3]]);
        let find = |k: u32| old.binary_search_by_key(&k, key_of).ok().map(|i| old[i]);

        let Some(car) = find(VEHICLE_DONOR) else {
            DONE.store(false, Ordering::Release);
            return false;
        };
        let mut all = old.to_vec();
        let mut added = 0;
        for e in menu::catalog() {
            if find(e.key).is_none() {
                let mut new = car;
                new[..4].copy_from_slice(&e.key.to_le_bytes());
                all.push(new);
                added += 1;
            }
        }
        if all.len() >= 0xffff {
            return false;
        }
        crate::shopmoney::lend_cash(&mut all, car);
        all.sort_by_key(key_of);
        let n = all.len() as u16;
        let ours = Box::leak(all.into_boxed_slice());
        *((base + 0x30) as *mut usize) = ours.as_ptr() as usize;
        *((base + 0x38) as *mut [u16; 2]) = [n, n];
        tracing::info!(
            "shop lend: {added} items the title does not sell have a cost entry now (table of {count} -> {n}, in memory only)"
        );
        true
    }
}
type Collections = ([u32; 4], [u32; 4]);
#[derive(Default)]
struct PlaceCache {
    generation: u64,
    collections: Option<Collections>,
}

impl PlaceCache {
    fn for_save(&mut self, generation: u64) -> Option<Collections> {
        if self.generation != generation {
            self.collections = None;
            self.generation = generation;
        }
        self.collections
    }
}

static PLACES: std::sync::Mutex<PlaceCache> = std::sync::Mutex::new(PlaceCache {
    generation: 0,
    collections: None,
});

/// Validate before charging and again before adding the item. A character
/// switch can change the inventory even within a single save generation.
unsafe fn storage_for_purchase(image: usize, inventory: u32) -> Result<[u32; 4], String> {
    let old = personal_storage();
    // SAFETY: same current script thread and inventory as vehicle_check.
    if unsafe { get_item(image, inventory, old) }.is_some() {
        return Ok(old);
    }
    {
        let mut cache = PLACES.lock().unwrap_or_else(|e| e.into_inner());
        if cache.collections.is_some_and(|p| p.0 == old) {
            cache.collections = None;
        }
    }
    let new = personal_storage();
    tracing::info!("shop places: retry inventory {inventory:#x}, storage {old:x?} -> {new:x?}");
    // SAFETY: validate the replacement against the same inventory.
    unsafe { get_item(image, inventory, new) }
        .map(|_| new)
        .ok_or_else(|| {
            "Vehicle storage unavailable for this save. Wait for loading to finish.".to_owned()
        })
}

/// This save's personal storage (vehicles) item.
pub(crate) fn personal_storage() -> [u32; 4] {
    places().0
}

/// This save's property collection item.
pub(crate) fn properties() -> [u32; 4] {
    places().1
}

/// Both collections: the city save's addresses when they are items, else
/// found by item id and slot from the top of the inventory (runs 70-71:
/// top 48c58e62 in slot a1212100; below it bad2e902 in 7802a00f, and
/// 87c367a9 in 54952067 with 9d966c16 in 55a21112 below that).
/// Looked for again on every call until found; on a script thread only.
fn places() -> ([u32; 4], [u32; 4]) {
    let mut guard = PLACES.lock().unwrap_or_else(|e| e.into_inner());
    let generation = crate::modsave::generation();
    if let Some(p) = guard.for_save(generation) {
        return p;
    }
    let fallback = (PERSONAL_STORAGE_CITY, PROPERTIES_CITY);
    let image = IMAGE.load(Ordering::Relaxed);
    let handler = ORIGINAL.load(Ordering::Acquire);
    if image == 0 || handler == 0 {
        return fallback;
    }
    // SAFETY: called from the shop's ticks, inside a script's native call.
    unsafe {
        let me = call(handler, &[]);
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if get_item(image, inventory, PERSONAL_STORAGE_CITY).is_some()
            && get_item(image, inventory, PROPERTIES_CITY).is_some()
        {
            guard.collections = Some(fallback);
            tracing::info!(
                "shop places: save {generation}, inventory {inventory:#x}, verified default collections"
            );
            return fallback;
        }
        let find = |parent: [u32; 4], id: u32, slot: u32| -> Option<[u32; 4]> {
            let mut key = [0u32; 16];
            key[..4].copy_from_slice(&parent);
            let mut out = [0u32; 64];
            let ok = call(
                image + GUID_FROM_ITEMID,
                &[
                    u64::from(inventory),
                    key.as_mut_ptr() as u64,
                    u64::from(id),
                    u64::from(slot),
                    out.as_mut_ptr() as u64,
                ],
            );
            (ok[0] & 0xff != 0 && out[0] == 0x8000_0000).then(|| [out[0], out[1], out[2], out[3]])
        };
        let top = find([0; 4], 0x48c5_8e62, 0xa121_2100);
        let ps = top
            .and_then(|t| find(t, 0x87c3_67a9, 0x5495_2067))
            .and_then(|m| find(m, 0x9d96_6c16, 0x55a2_1112));
        let pr = top.and_then(|t| find(t, 0xbad2_e902, 0x7802_a00f));
        static SAID: AtomicBool = AtomicBool::new(false);
        match (ps, pr) {
            (Some(a), Some(b)) => {
                tracing::info!(
                    "shop places: save {generation}, inventory {inventory:#x}, personal storage {a:x?}, properties {b:x?}"
                );
                guard.collections = Some((a, b));
                (a, b)
            }
            _ => {
                if !SAID.swap(true, Ordering::Relaxed) {
                    tracing::warn!(
                        "shop places: not found yet: top {top:x?}, personal storage {ps:x?}, properties {pr:x?}"
                    );
                }
                // A missing property collection must not mask a valid vehicle
                // collection. Never cache partial results while loading.
                (ps.unwrap_or(fallback.0), pr.unwrap_or(fallback.1))
            }
        }
    }
}
const UNLOCK_GATE: Addr = Addr(0x2ec_3ca0);
static UNLOCK_GATE_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// When the shop last built an add request (ms since start, +1), 0 never.
static ADD_SENT: AtomicU64 = AtomicU64::new(0);

/// The title's answer, but "yes" for 3 s after the shop sent an add.
extern "C" fn unlock_gate(key: u32, mask: *const u8, result: usize) -> u8 {
    // SAFETY: the function as it was, with its own arguments.
    let answer = unsafe {
        let original: extern "C" fn(u32, *const u8, usize) -> u8 =
            std::mem::transmute(UNLOCK_GATE_ORIGINAL.load(Ordering::Acquire));
        original(key, mask, result)
    };
    let sent = ADD_SENT.load(Ordering::Relaxed);
    let now = STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64;
    if sent != 0 && now < sent + 3000 && (showroom::active(key) || key == crate::shopmoney::CASH) {
        static SAID: AtomicU64 = AtomicU64::new(0);
        if answer == 0 && SAID.fetch_add(1, Ordering::Relaxed) < 40 {
            // SAFETY: the caller's mask byte.
            tracing::info!(
                "shop gate: item {key:08x} mask {:#x}: the title says no; passed for the shop's add",
                unsafe { *mask }
            );
        }
        return 1;
    }
    answer
}

/// FUN_140b9bb40(op, result, allow_full): whether the destination slot of
/// one inventory operation has room; refusal code 0x18f226cb.
const ROOM_CHECK: Addr = Addr(0xb9_bb40);
static ROOM_CHECK_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// The item whose add may over-fill its slot (no slot had room), 0 none.
static OVERFILL: AtomicU32 = AtomicU32::new(0);

/// The slot of personal storage the bought vehicle `key` is added to: the
/// first of its slots with room (run 79: on a save whose first vehicle
/// slot is taken the title refuses the add with 0x18f226cb). With none,
/// the first vehicle slot, and the room check lets this one item in.
pub(crate) fn storage_slot(key: u32) -> u32 {
    let image = IMAGE.load(Ordering::Relaxed);
    let parent = personal_storage();
    OVERFILL.store(0, Ordering::Relaxed);
    // SAFETY: called while a purchase starts, inside a script's native call; reads.
    unsafe {
        let me = call(ORIGINAL.load(Ordering::Acquire), &[]);
        let inventory = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        let Some(storage) = get_item(image, inventory, parent) else {
            return SLOT_VEHICLE_0;
        };
        let below = children(image, inventory, parent);
        // The slot list natives answer nothing for this item (run 80), so
        // room is judged by what is there: one vehicle per slot.
        let _ = storage;
        let pick = VEHICLE_SLOTS[..2]
            .iter()
            .copied()
            .find(|s| !below.iter().any(|c| c.slot == *s));
        if pick != Some(SLOT_VEHICLE_0) {
            tracing::info!(
                "shop slot: personal storage's first vehicle slot is taken; picked {pick:x?}"
            );
        }
        pick.unwrap_or_else(|| {
            OVERFILL.store(key, Ordering::Relaxed);
            SLOT_VEHICLE_0
        })
    }
}

/// The title's room check, but "room" for the one item the shop is adding
/// when no slot had room (within 3 s of the add being built).
extern "C" fn room_check(op: usize, result: usize, allow_full: u8) -> u8 {
    let key = OVERFILL.load(Ordering::Relaxed);
    let sent = ADD_SENT.load(Ordering::Relaxed);
    let now = STARTED.get_or_init(Instant::now).elapsed().as_millis() as u64;
    // SAFETY: the operation the title passed: +0x20 count change, +0x38 item id.
    if key != 0
        && sent != 0
        && now < sent + 3000
        && unsafe { *((op + 0x38) as *const u32) == key && *((op + 0x20) as *const i64) > 0 }
    {
        tracing::info!("shop slot: no slot had room; item {key:08x} is let in");
        return 1;
    }
    // SAFETY: the function as it was, with its own arguments.
    unsafe {
        let original: extern "C" fn(usize, usize, u8) -> u8 =
            std::mem::transmute(ROOM_CHECK_ORIGINAL.load(Ordering::Acquire));
        original(op, result, allow_full)
    }
}
#[cfg(test)]
mod purchase_tests {
    use super::*;

    #[test]
    fn switching_save_discards_both_collection_ids() {
        let first = (
            [0x80000000, 0, 0xafed3445, 1],
            [0x80000000, 0, 0xafed3445, 2],
        );
        let second = (
            [0x80000000, 0, 0x302bbd3f, 3],
            [0x80000000, 0, 0x302bbd3f, 4],
        );
        let mut cache = PlaceCache {
            generation: 1,
            collections: Some(first),
        };
        assert_eq!(cache.for_save(1), Some(first));
        assert_eq!(cache.for_save(2), None);
        assert_eq!(cache.for_save(2), None);
        cache.collections = Some(second);
        assert_eq!(cache.for_save(2), Some(second));
        assert_eq!(cache.for_save(3), None);
    }

    #[test]
    fn garage_capacity_ignores_ambient_spaces_and_duplicate_slot_ids() {
        let g = Item {
            guid: [0; 4],
            id: GARAGES[1].0,
            parent: [0; 4],
            slot: 0x48c2_6615,
            count: 1,
        };
        assert_eq!(player_bays(0xbbaa_729f, &g), None);
        assert_eq!(player_bays(0x8d67_a626, &g), Some(2));
        assert_eq!(available_slot(g.id, &[]), Some(VEHICLE_SLOTS[0]));
        assert_eq!(
            available_slot(g.id, &[VEHICLE_SLOTS[0]]),
            Some(VEHICLE_SLOTS[1])
        );
        assert_eq!(available_slot(g.id, &[VEHICLE_SLOTS[0]; 2]), None);
        assert_eq!(available_slot(GARAGES[0].0, &[VEHICLE_SLOTS[0]; 4]), None);
    }

    #[test]
    fn new_car_has_only_its_own_parking_data() {
        let data = purchase_data(0x1234_5678_9abc_def0, 0x2255_fa35, 0xbeef_0011, 0x8239_8b06);
        assert_eq!(
            data,
            [
                0x1234_5678_9abc_def0,
                0x2255_fa35_0000_0000,
                0xe53e_e984_0000_0000,
                0,
                0x60_0000_0000,
                0x8239_8b06,
                0x1_0000_0000,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ]
        );
    }
}

fn same_save(start: u64, current: u64, ready: bool) -> bool {
    ready && start == current
}
#[test]
fn no_delivery_or_refund_in_a_different_save() {
    assert!(same_save(1, 1, true));
    assert!(!same_save(1, 2, true));
    assert!(!same_save(1, 1, false));
}
