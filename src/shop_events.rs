//! Small, bounded mailboxes for the VISE plugin. No game calls from callbacks.
use std::{collections::VecDeque, sync::Mutex, time::Instant};

use std::sync::atomic::{AtomicBool, Ordering};

// Keep only the newest stick sample or selection. Never queue previews behind payments.
static PREVIEW: Mutex<Option<(Instant, String)>> = Mutex::new(None);
static DIRTY: AtomicBool = AtomicBool::new(false);
pub(crate) fn preview_pending() -> bool {
    DIRTY.load(Ordering::Acquire)
}
pub(crate) fn preview() -> Option<(Instant, String)> {
    if !preview_pending() {
        return None;
    }
    let mut slot = PREVIEW.lock().unwrap_or_else(|e| e.into_inner());
    DIRTY.store(false, Ordering::Release);
    slot.take()
}

static OUT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static IN: Mutex<VecDeque<(Instant, String)>> = Mutex::new(VecDeque::new());

pub(crate) fn reply(message: String) {
    if message.len() > 4000
        || !message
            .bytes()
            .all(|b| (32..=126).contains(&b) && !matches!(b, b'"' | b'\\'))
    {
        tracing::warn!("shop bridge: invalid reply");
        return;
    }
    let mut q = OUT.lock().unwrap_or_else(|e| e.into_inner());
    if q.len() >= 32 {
        q.pop_front();
    }
    q.push_back(format!("\"{message}\""));
}

pub(crate) fn command() -> Option<String> {
    let mut q = IN.lock().unwrap_or_else(|e| e.into_inner());
    while let Some((at, s)) = q.pop_front() {
        if at.elapsed().as_secs() < 3 {
            return Some(s);
        }
    }
    None
}

// SAFETY: the companion plugin passes a borrowed VISE JSON string, valid only during the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn vice_shop_request_v1(p: *const u8, n: usize) {
    if p.is_null() || !(3..=160).contains(&n) {
        return;
    }
    let bytes = unsafe { std::slice::from_raw_parts(p, n) };
    let Ok(s) = std::str::from_utf8(bytes) else {
        return;
    };
    let Some(s) = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return;
    };
    if let Some(page) = s.strip_prefix("page|") {
        if page
            .bytes()
            .all(|b| (32..=126).contains(&b) && !matches!(b, b'"' | b'\\'))
        {
            crate::phone::request(page);
        }
        return;
    }
    if s.starts_with("v3|")
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'|' | b':' | b'-'))
    {
        let mut slot = PREVIEW.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Some((Instant::now(), s.to_owned()));
        DIRTY.store(true, Ordering::Release);
        return;
    }
    if s == "ping" {
        reply("pong".into());
        return;
    }
    if !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'|') {
        return;
    }
    let mut q = IN.lock().unwrap_or_else(|e| e.into_inner());
    if q.len() < 8 {
        q.push_back((Instant::now(), s.to_string()));
    }
}

// SAFETY: the caller provides a writable buffer of at least cap bytes.
#[unsafe(no_mangle)]
unsafe extern "C" fn vice_shop_event_v1(buf: *mut u8, cap: usize) -> usize {
    if buf.is_null() {
        return 0;
    }
    let Ok(mut q) = OUT.try_lock() else { return 0 };
    let Some(s) = q.pop_front() else { return 0 };
    if s.len() > cap {
        return 0;
    }
    unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), buf, s.len()) };
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn send(msg: &str) {
        let json = format!("\"{msg}\"");
        unsafe { vice_shop_request_v1(json.as_ptr(), json.len()) };
    }
    #[test]
    fn previews_replace_older_input_and_leave_the_market_queue_alone() {
        send("list");
        for n in 1..=64 {
            send(&format!("v3|0|{n}|primo|o|10|-20|0|1:futo"));
        }
        assert!(preview_pending());
        assert_eq!(preview().unwrap().1, "v3|0|64|primo|o|10|-20|0|1:futo");
        assert!(!preview_pending());
        send("v3|0|65|futo|o|0|0|0|1");
        send("v3|0|65|futo|x|0|0|0|2");
        assert!(preview().unwrap().1.contains("|x|"));
        assert!(preview().is_none());
        assert_eq!(command().as_deref(), Some("list"));
        assert_eq!(command(), None);
    }
}
