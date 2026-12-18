//! Only own the native objective line while a dealership message is visible.
use crate::{modaddr::Addr, shop::call};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
#[derive(Default)]
struct Hud {
    image: usize,
    told: Option<(String, Instant)>,
    saved: Option<String>,
    refused: Option<String>,
}
pub fn show(image: usize, text: Option<String>) {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    static STATE: Mutex<Option<Hud>> = Mutex::new(None);
    let Ok(mut state) = STATE.try_lock() else {
        return;
    };
    if state.is_none() && text.is_none() {
        return;
    }
    if !*ENABLED.get_or_init(|| {
        build_check(image)
            .map_err(|why| tracing::warn!("HUD disabled {why}"))
            .is_ok()
    }) {
        return;
    }
    let h = state.get_or_insert_with(|| Hud {
        image,
        ..Default::default()
    });
    unsafe {
        if let Some(text) = text {
            tell(h, &text);
        } else {
            untell(h, false);
        }
    }
}
const BUILD: u32 = 0x6af7_83d4;
const CLEAR_OBJECTIVE: (Addr, u64) = (Addr(0x44b_c7a0), 0xd884_be07_200f_2be8);
const SHOW_OBJECTIVE: (Addr, u64) = (Addr(0x44c_d4f0), 0xbb8c_275a_f34a_2e1e);
const PRINT_OBJECTIVE: (Addr, u64) = (Addr(0x44c_cca0), 0x2138_e9ff_1666_faad);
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

/// `len` bytes at `at`, or none if any of them cannot be read.
pub(crate) fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x2000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults, on
    // memory that cannot be read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

fn read_u32(at: usize) -> Option<u32> {
    read(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Why this image is not the one the offsets are for, if it is not.
fn build_check(image: usize) -> Result<(), String> {
    if read(image, 2).as_deref() != Some(b"MZ") {
        return Err("no image header".into());
    }
    let pe = read_u32(image + 0x3c).ok_or("no PE offset")? as usize;
    let stamp = read_u32(image + pe + 8).ok_or("no PE time stamp")?;
    // With the resolver on, the natives below are found by id in any build.
    if stamp != BUILD && !crate::modaddr::resolving() {
        return Err(format!(
            "time stamp {stamp:#x}, not build 1794606036's {BUILD:#x}"
        ));
    }
    for (rva, id) in NATIVES {
        let body =
            read(image + rva, 0x100).ok_or_else(|| format!("title+{rva:#x} cannot be read"))?;
        if !body.windows(8).any(|w| w == id.to_le_bytes()) {
            return Err(format!("title+{rva:#x} is not native {id:#018x}"));
        }
    }
    Ok(())
}
/// A text the title's text natives read (see the module's comment).
#[repr(C)]
struct TextObject {
    vtable: *const TextFn,
    text: [u8; 512],
}

type TextFn = extern "C" fn(*const TextObject, u32) -> *const u8;

extern "C" fn text_of(object: *const TextObject, _flag: u32) -> *const u8 {
    // SAFETY: only ever called on a TextObject made by `with_text`, while
    // it lives (the title copies the string inside the native call).
    unsafe { (*object).text.as_ptr() }
}

extern "C" fn no_text(_object: *const TextObject, _flag: u32) -> *const u8 {
    std::ptr::null()
}

/// Slot 3 gives the text; the others are never called by the paths used
/// (FUN_142055010 calls slot 3 only) and give nothing if they were.
static VTABLE: [TextFn; 8] = [
    no_text, no_text, no_text, text_of, no_text, no_text, no_text, no_text,
];

/// The script value: +0x18 holds the text object.
#[repr(C)]
struct TextValue {
    unused: [u64; 3],
    object: *const TextObject,
}

/// Calls `f` with a script value holding `text` (at most 511 bytes; cut at
/// a character boundary).
pub(crate) fn with_text<R>(text: &str, f: impl FnOnce(u64) -> R) -> R {
    let mut object = TextObject {
        vtable: VTABLE.as_ptr(),
        text: [0; 512],
    };
    let mut end = text.len().min(511);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    object.text[..end].copy_from_slice(&text.as_bytes()[..end]);
    // '~' starts the title's text markup (button icons, colours): never ours.
    for b in &mut object.text[..end] {
        if *b == b'~' {
            *b = b'-';
        }
    }
    let value = TextValue {
        unused: [0; 3],
        object: &object,
    };
    f(&value as *const TextValue as u64)
}
const HUD_LOG: Addr = Addr(0x9e2_4de8);
const TOLD_MS: u64 = 5000;
const TOLD_LEAST: Duration = Duration::from_millis(2500);
const NATIVES: [(Addr, u64); 3] = [SHOW_OBJECTIVE, PRINT_OBJECTIVE, CLEAR_OBJECTIVE];
fn objective(image: usize) -> Option<(String, bool)> {
    let at = read(image + HUD_LOG, 8)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))? as usize;
    let text = read(at + 0x130, 0x200)?;
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    let shows = read(at + 0x535, 1)?[0] == 1;
    Some((String::from_utf8_lossy(&text[..end]).into_owned(), shows))
}

unsafe fn tell(h: &mut Hud, text: &str) -> bool {
    let image = h.image;
    // The objective fades after five seconds. Refresh an actionable hold
    // while the driver waits, still yielding to the game's own objective.
    if h.told.as_ref().is_some_and(|t| {
        t.0 == text
            && (!text.starts_with("Hold Y")
                || t.1.elapsed() < Duration::from_millis(TOLD_MS - 1000))
    }) {
        return true;
    }
    let Some((now, shows)) = objective(image) else {
        return false;
    };
    let ours = h.told.as_ref().is_some_and(|t| t.0 == now);
    if shows && !ours && !now.is_empty() {
        if h.refused.as_deref() != Some(text) {
            tracing::info!("hud: the title's objective shows ({now}); not replaced by {text}");
            h.refused = Some(text.to_owned());
        }
        return false;
    }
    h.refused = None;
    // SAFETY: by contract.
    unsafe {
        with_text(text, |v| call(image + SHOW_OBJECTIVE.0, &[v]));
        call(image + PRINT_OBJECTIVE.0, &[TOLD_MS]);
    }
    // The title's cached objective (a mission's) is put back when ours is done.
    let saved = if ours {
        h.saved.take()
    } else {
        Some(now).filter(|t| !t.is_empty())
    };
    h.saved = saved;
    tracing::info!("hud: objective line: {text}");
    h.told = Some((text.to_owned(), Instant::now()));
    true
}

unsafe fn untell(h: &mut Hud, now: bool) {
    let Some((text, since)) = h.told.as_ref() else {
        return;
    };
    if !now && since.elapsed() < TOLD_LEAST {
        return;
    }
    let image = h.image;
    let Some((cached, shows)) = objective(image) else {
        return;
    };
    if cached == *text {
        // SAFETY: by contract.
        unsafe {
            match h.saved.take() {
                // Put back while ours no longer shows, so it is not printed.
                Some(saved) if !shows => {
                    with_text(&saved, |v| call(image + SHOW_OBJECTIVE.0, &[v]))
                }
                Some(saved) => {
                    h.saved = Some(saved);
                    return;
                }
                None => call(image + CLEAR_OBJECTIVE.0, &[]),
            };
        }
    }
    h.told = None;
}
