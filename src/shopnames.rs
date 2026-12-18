use crate::modaddr::Addr;
const LOCK: Addr = Addr(0x4b40);
const UNLOCK: Addr = Addr(0x4d9_dab0);
const MAKE: Addr = Addr(0x375_6d50);
const GET_TEXT: Addr = Addr(0x100_b8d0);
const RELEASE: Addr = Addr(0x11e_2830);
const LABEL_VTABLE: Addr = Addr(0x650_1920);
/// The PE time stamp of build 1794606036.
const BUILD: u32 = 0x6af7_83d4;

/// The first bytes of the functions called directly (not natives): this
/// build's, checked before the first call.
const PROLOGUES: [(Addr, &[u8]); 5] = [
    (
        LOCK,
        &[
            0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28,
        ],
    ),
    (UNLOCK, &[0x48, 0x8b, 0x01, 0xff, 0x49, 0x10]),
    (
        MAKE,
        &[0x56, 0x57, 0x48, 0x83, 0xec, 0x48, 0x48, 0x89, 0xce],
    ),
    (GET_TEXT, &[0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20]),
    (RELEASE, &[0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xce]),
];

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
fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x1000 {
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

fn read_u64(at: usize) -> Option<u64> {
    read(at, 8).map(|b| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
}
pub(crate) fn build_check(image: usize) -> Result<(), String> {
    if read(image, 2).as_deref() != Some(b"MZ") {
        return Err("no image header".into());
    }
    let pe = read_u32(image + 0x3c).ok_or("no PE offset")? as usize;
    let stamp = read_u32(image + pe + 8).ok_or("no PE time stamp")?;
    if stamp != BUILD && !crate::modaddr::resolving() {
        return Err(format!(
            "time stamp {stamp:#x}, not build 1794606036's {BUILD:#x}"
        ));
    }
    // With the native trace on, the lock's first bytes are its detour
    // (nativetrace.rs), which takes the lock as before (run 90).
    let traced = std::env::var_os("LARP_NATIVE_TRACE").is_some();
    for (rva, bytes) in PROLOGUES {
        if rva == LOCK && traced {
            continue;
        }
        if read(image + rva, bytes.len()).as_deref() != Some(bytes) {
            return Err(format!("title+{rva:#x} does not start as expected"));
        }
    }
    if read_u64(image + LABEL_VTABLE + 0x18) != Some((image + GET_TEXT) as u64) {
        return Err("the label string's vtable is not as expected".into());
    }
    Ok(())
}
