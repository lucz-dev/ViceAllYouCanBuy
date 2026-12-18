//! Only first-delivery state and matching bank snapshots belong to this mod.
use crate::modaddr::Addr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use larp_hle::modules::xgamesave::{self, SaveSeen};

const VERSION: u32 = 3;
const INVENTORY_ID_FROM_PED: Addr = Addr(0x3e8_a2d0);
/// Earlier states kept for a commit: this old at most, this many at most.
const KEEP_MS: u128 = 60_000;
const KEEP: usize = 40;

/// The state of the save in play has been read (or there is no save).
static READY: AtomicBool = AtomicBool::new(false);
// The title saves on another thread. Post the warning from a game tick.
static WRITE_FAILED: AtomicBool = AtomicBool::new(false);
/// Counts the loads applied (each owner restores once per new value).
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Held while a load is applied and while a save is written, so a save
/// never sees half of a load. Taken BEFORE an owner's own lock, never after.
static WRITE: Mutex<()> = Mutex::new(());

struct Store {
    /// Loads seen (xgamesave), when a new one was noticed in the world, and
    /// the player's ped then.
    loads: u64,
    noticed: Option<Instant>,
    ped: [u64; 2],
    /// The container whose state is in play, and its version when read.
    container: Option<String>,
    version: u64,
}

static STORE: Mutex<Store> = Mutex::new(Store {
    loads: 0,
    noticed: None,
    ped: [0; 2],
    container: None,
    version: 0,
});
static NEXT_MS: AtomicU64 = AtomicU64::new(0);

/// A sampled state: when, the inventory's cash total, the owners' lines.
#[derive(Clone)]
struct Point {
    at: Instant,
    cash: i64,
    lines: Vec<String>,
}

/// The states sampled since the last load (a leaf lock: taken last).
static POINTS: Mutex<Vec<Point>> = Mutex::new(Vec::new());
static SAMPLE_NEXT: AtomicU64 = AtomicU64::new(0);
static SAMPLE_ENDED: AtomicU64 = AtomicU64::new(u64::MAX);
/// Whether the state of the save in play has been read.
pub(crate) fn ready() -> bool {
    READY.load(Ordering::Acquire)
}

/// Starts the store (with the shop): the title's commits are watched. Once.
pub(crate) fn install() {
    xgamesave::on_write(saved);
}

fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn file_of(seen: &SaveSeen) -> PathBuf {
    seen.mod_dir.join(format!("state-{}.txt", safe(&seen.name)))
}
fn owners_lines() -> Vec<String> {
    let mut lines = crate::shoprooms::stock::save_lines();
    lines.extend(crate::shop::market::save_lines());
    lines
}

fn strip(l: &str) -> String {
    l.split('#').next().unwrap_or("").trim().to_owned()
}

/// The file's text: the state now (`lines`, with the cash total it goes
/// with if known) and the earlier states (newest first, one per total).
fn compose(
    seen: &SaveSeen,
    from: &str,
    lines: &[String],
    cash: Option<i64>,
    earlier: &[(i64, u128, Vec<String>)],
) -> String {
    let mut text = format!(
        "larp-mod-state {VERSION}\ncontainer {} version {}\nfrom {from}\ncash {}\n",
        seen.name,
        seen.version,
        cash.map_or_else(|| "-".to_owned(), |c| c.to_string())
    );
    for l in lines {
        text.push_str(l);
        text.push('\n');
    }
    for (k, (c, age, ls)) in earlier.iter().enumerate() {
        text.push_str(&format!("alt {} cash {c} age {age}\n", k + 1));
        for l in ls {
            text.push_str(&format!("@{} {l}\n", k + 1));
        }
    }
    text
}

/// The title committed a save (its saving thread): the state is written
/// beside it, if it is the state of the game in play.
fn saved(seen: &SaveSeen) {
    // Story saves only (the title also commits its profile, `Player`).
    if !seen.name.starts_with("SARC") {
        return;
    }
    let _write = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    if !READY.load(Ordering::Acquire) {
        tracing::info!(
            "mod state: the title saved {} v{} before the state of the save in play was read; nothing written",
            seen.name,
            seen.version
        );
        return;
    }
    let from = {
        let s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        s.container
            .as_ref()
            .map_or_else(|| "-".to_owned(), |c| format!("{c} version {}", s.version))
    };
    let mut lines = owners_lines();
    // The cash total the state now goes with (the newest sample, if it is
    // this state), and the earlier states of the last minute, newest first,
    // one per cash total.
    let (cash, earlier) = {
        let points = POINTS.lock().unwrap_or_else(|e| e.into_inner());
        // The newest sample's total is the state now's, unless a money
        // request ended after it (the state may hold that request's
        // outcome, the sample not): then unknown. A change of the state with
        // no money (a load picked up) leaves the total as it was.
        let fresh = SAMPLE_ENDED.load(Ordering::Relaxed) == crate::shopmoney::ended();
        // Save callbacks run off the script thread. Only pair the
        // BuckMe record with the very same inventory observation.
        let latest = points.last().filter(|_| fresh);
        if let Some(p) = latest {
            lines.extend(p.lines.iter().filter(|l| l.starts_with("buckme ")).cloned());
        }
        let cash = latest.map(|p| p.cash);
        let mut earlier: Vec<(i64, u128, Vec<String>)> = Vec::new();
        for p in points.iter().rev() {
            let age = p.at.elapsed().as_millis();
            if age > KEEP_MS || earlier.len() >= KEEP {
                break;
            }
            if Some(p.cash) == cash || earlier.iter().any(|e| e.0 == p.cash) {
                continue;
            }
            earlier.push((p.cash, age, p.lines.clone()));
        }
        (cash, earlier)
    };
    let text = compose(seen, &from, &lines, cash, &earlier);
    let path = file_of(seen);
    let tmp = path.with_extension("tmp");
    let done = std::fs::create_dir_all(&seen.mod_dir)
        .and_then(|()| std::fs::write(&tmp, text.as_bytes()))
        .and_then(|()| std::fs::rename(&tmp, &path));
    match done {
        Ok(()) => {
            // The save in play is this container now (a save to another slot).
            let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
            s.container = Some(seen.name.clone());
            s.version = seen.version;
            drop(s);
            WRITES.fetch_add(1, Ordering::AcqRel);
            tracing::info!(
                "mod state: the title saved {} v{}; state written to {} ({} lines, cash {cash:?}, {} earlier states {:?}): {}",
                seen.name,
                seen.version,
                path.display(),
                lines.len(),
                earlier.len(),
                earlier.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(),
                lines.join("; ")
            );
        }
        Err(e) => {
            tracing::warn!(
                "mod state: state for {} not written to {}: {e}",
                seen.name,
                path.display()
            );
            WRITE_FAILED.store(true, Ordering::Release);
        }
    }
}

/// A state file, read.
#[derive(Debug, Default, PartialEq)]
struct Parsed {
    version: u32,
    /// The container version it was written with.
    written: Option<u64>,
    /// The state now and its cash total.
    lines: Vec<String>,
    cash: Option<i64>,
    /// The earlier states: (cash total, lines).
    earlier: Vec<(i64, Vec<String>)>,
}

fn parse(text: &str) -> Parsed {
    let mut p = Parsed::default();
    for line in text.lines() {
        let line = strip(line);
        let mut words = line.split_whitespace();
        match words.next() {
            Some("larp-mod-state") => {
                p.version = words.next().and_then(|v| v.parse().ok()).unwrap_or(0)
            }

            Some("container") => {
                p.written = words
                    .nth(1)
                    .filter(|w| *w == "version")
                    .and_then(|_| words.next())
                    .and_then(|v| v.parse().ok())
            }
            Some("cash") => p.cash = words.next().and_then(|v| v.parse().ok()),
            Some("from") => {}
            Some("alt") => {
                let w: Vec<&str> = words.collect();
                if let Some(c) = field::<i64>(&w, "cash") {
                    p.earlier.push((c, Vec::new()));
                }
            }
            Some(at) if at.starts_with('@') => {
                let k: usize = at[1..].parse().unwrap_or(0);
                if let Some(e) = k.checked_sub(1).and_then(|k| p.earlier.get_mut(k)) {
                    e.1.push(words.collect::<Vec<_>>().join(" "));
                }
            }
            Some(_) => p.lines.push(line.clone()),
            None => {}
        }
    }
    p
}

/// Which state of a file goes with a save whose inventory holds `cash`:
/// the state now when its total matches (or is unknown and nothing else
/// matches), else the newest earlier state with that total. Its lines and
/// a word for the log.
fn choose(p: &Parsed, cash: Option<i64>) -> (Vec<String>, String) {
    let Some(cash) = cash else {
        return (
            p.lines.clone(),
            "the state now (the save's cash not read)".into(),
        );
    };
    if p.cash == Some(cash) {
        return (
            p.lines.clone(),
            format!("the state now (cash {cash} matches)"),
        );
    }
    if let Some((k, e)) = p.earlier.iter().enumerate().find(|(_, e)| e.0 == cash) {
        return (
            e.1.clone(),
            format!(
                "EARLIER STATE {} (cash {cash} matches it; the state now was at {:?}): the save was taken before the mod's last money action(s)",
                k + 1,
                p.cash
            ),
        );
    }
    if p.cash.is_none() && p.earlier.is_empty() {
        return (
            p.lines.clone(),
            format!(
                "the state now (a version {} file: no cash recorded)",
                p.version
            ),
        );
    }
    (
        p.lines.clone(),
        format!(
            "the state now, but NO recorded state has the save's cash {cash} (the state now: {:?}; earlier: {:?}): the player's own money moved too; check",
            p.cash,
            p.earlier.iter().map(|e| e.0).collect::<Vec<_>>()
        ),
    )
}

#[derive(Default, Debug)]
struct Slot {
    buckme: Option<crate::shopmoney::buckme::Snapshot>,
    lines: Vec<String>,
}

fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Only an absent slot may fall back. A damaged or newer DLL file must
/// never be replaced with an older built-in copy on the next autosave.
fn read_slot(seen: &SaveSeen, cash: Option<i64>) -> Result<Option<Slot>, String> {
    let path = file_of(seen);
    let Some(text) = read_optional(&path)? else {
        return Ok(None);
    };
    let p = parse(&text);
    let container = text
        .lines()
        .find_map(|line| line.strip_prefix("container ")?.split_whitespace().next());
    if !(1..=VERSION).contains(&p.version)
        || p.written.is_none()
        || container != Some(seen.name.as_str())
    {
        return Err(format!(
            "{} has an invalid header, unsupported version or different slot",
            path.display()
        ));
    }
    if let Some(w) = p.written.filter(|w| *w < seen.version) {
        tracing::warn!(
            "mod state: {} was written at v{w}, the save read is v{}; the older state is used",
            path.display(),
            seen.version
        );
    }
    // Recover only from a matching revision in this DLL slot. A stale
    // file, imported state or different sum cannot change the account.
    let (effective, buckme) = match cash {
        Some(c) if p.written == Some(seen.version) && p.cash != Some(c) => p
            .cash
            .map(|v| (v, &p.lines))
            .into_iter()
            .chain(p.earlier.iter().map(|(v, lines)| (*v, lines)))
            .find_map(|(v, lines)| {
                if v == c {
                    return Some((cash, None));
                }
                crate::shopmoney::buckme::Snapshot::matched(lines, v, c).map(|b| (Some(v), Some(b)))
            })
            .unwrap_or((cash, None)),
        _ => (cash, None),
    };
    let (lines, why) = choose(&p, effective);
    tracing::info!(
        "mod state: state of {} (read v{}) from {} (version {}): {why}; {} lines: {}",
        seen.name,
        seen.version,
        path.display(),
        p.version,
        lines.len(),
        lines.join("; ")
    );
    Ok(Some(Slot { lines, buckme }))
}
fn load_slot(seen: Option<&SaveSeen>, cash: Option<i64>) -> Result<Slot, String> {
    let Some(seen) = seen else {
        return Ok(Slot::default());
    };
    Ok(read_slot(seen, cash)?.unwrap_or_default())
}
unsafe fn apply(seen: Option<SaveSeen>, image: usize, inventory: u32) {
    // SAFETY: the caller verified that the new inventory is ready.
    let all = unsafe { crate::shopmoney::stacks(image, inventory) };
    let cash = Some(crate::shopmoney::total(&all));
    let _write = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    READY.store(false, Ordering::Release);
    let loaded = load_slot(seen.as_ref(), cash);
    let mut valid = loaded.is_ok();
    let Slot { lines, buckme } = loaded.unwrap_or_else(|why| {
        tracing::warn!("mod state: {why}; writes blocked until another slot is loaded");
        Slot::default()
    });
    if let Some(saved) = buckme {
        // SAFETY: validated slot, matching inventory snapshot, script thread.
        valid = unsafe { saved.restore(image, inventory, &all) };
        if valid {
            tracing::info!(
                "mod state: restored the saved BuckMe balance after the game applied its limit"
            );
        } else {
            tracing::warn!(
                "mod state: could not verify BuckMe on load; writes blocked until another slot is loaded"
            );
        }
    }
    {
        let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        s.container = seen.as_ref().map(|v| v.name.clone());
        s.version = seen.as_ref().map_or(0, |v| v.version);
    }
    crate::shoprooms::stock::restore(&lines);
    crate::shop::market::restore(&lines);
    let read: Vec<String> = lines
        .iter()
        .filter(|l| ["stock1 ", "asset1 "].iter().any(|t| l.starts_with(t)))
        .map(|l| strip(l))
        .filter(|l| l != "s amount 0")
        .collect();
    let held: Vec<String> = owners_lines().iter().map(|l| strip(l)).collect();
    let same = read.iter().all(|l| held.contains(l)) && held.iter().all(|l| read.contains(l));
    tracing::info!(
        "mod state: applied; the owners hold {} lines, {} the lines taken: {}",
        held.len(),
        if same {
            "the same as"
        } else {
            "NOT the same as"
        },
        held.join("; ")
    );
    POINTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    SAMPLE_NEXT.store(0, Ordering::Relaxed);
    GENERATION.fetch_add(1, Ordering::AcqRel);
    READY.store(valid, Ordering::Release);
    if !valid {
        crate::shop::showroom::report(
            "Vice All you Can Buy could not read this save. Check the save files before reloading."
                .into(),
        );
    }
}

/// State files written so far (one per story save the title commits).
static WRITES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// On the hook's calls: the first time in the world, the state of the save
/// read whole (or none); a save read whole later counts as a load once the
/// player's ped is another (the world made anew); a read with the same ped
/// (the title checking a slot) is left alone after a minute. While ready:
/// the state sampled with its cash total (after each money request that
/// ended, and once a second) when no request is out.
///
/// # Safety
/// On the hook's script thread inside a native call (as `shop::call`).
pub(crate) unsafe fn tick(image: usize, handler: usize, now: u64) {
    if now < NEXT_MS.load(Ordering::Relaxed) || image == 0 || handler == 0 {
        return;
    }
    NEXT_MS.store(now + 100, Ordering::Relaxed);
    if WRITE_FAILED.swap(false, Ordering::AcqRel) {
        crate::shop::showroom::report("Vice All you Can Buy could not save your purchases. Check the save folder and disk space.".into());
    }
    // SAFETY: by contract, throughout.
    let me = unsafe { crate::shop::call(handler, &[]) };
    let me = [me[0], me[1]];
    if me == [0, 0] {
        return;
    }
    // SAFETY: by contract.
    let inventory =
        unsafe { crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]]) }[0] as u32;
    // SAFETY: by contract.
    if !unsafe { crate::shopmoney::inventory_ready(image, inventory) } {
        return;
    }
    let (loads, seen) = xgamesave::last_load();
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let first = !READY.load(Ordering::Acquire)
        && s.noticed.is_none()
        && GENERATION.load(Ordering::Acquire) == 0;
    if first {
        s.loads = loads;
        s.ped = me;
        drop(s);
        // SAFETY: by contract.
        unsafe { apply(seen, image, inventory) };
        return;
    }
    if loads != s.loads {
        let since = *s.noticed.get_or_insert_with(|| {
            tracing::info!("mod state: a save was read whole ({:?}) while in the world; waiting for the world to be made anew", seen.as_ref().map(|v| (&v.name, v.version)));
            Instant::now()
        });
        if me != s.ped {
            // A new world: nothing is acted on until its state is read.
            READY.store(false, Ordering::Release);
            if since.elapsed().as_secs() < 5 {
                return;
            }
            s.loads = loads;
            s.ped = me;
            s.noticed = None;
            drop(s);
            // SAFETY: by contract.
            unsafe { apply(seen, image, inventory) };
            return;
        } else if since.elapsed().as_secs() >= 60 {
            tracing::info!(
                "mod state: the read of {:?} was no load (same player ped a minute on); state kept",
                seen.as_ref().map(|v| &v.name)
            );
            s.loads = loads;
            s.noticed = None;
        }
    }
    s.ped = me;
    drop(s);
    let ended = crate::shopmoney::ended();
    if READY.load(Ordering::Acquire)
        && (now >= SAMPLE_NEXT.load(Ordering::Relaxed)
            || ended != SAMPLE_ENDED.load(Ordering::Relaxed))
        && crate::shopmoney::idle()
    {
        // A native save may have captured the cash just before a deposit.
        // Keep both observations until its callback can choose by cash.
        // Never wait on the saving thread from a game native.
        let Ok(_write) = WRITE.try_lock() else { return };
        SAMPLE_NEXT.store(now + 1000, Ordering::Relaxed);
        SAMPLE_ENDED.store(ended, Ordering::Relaxed);
        // SAFETY: the same idle inventory and script thread throughout.
        unsafe {
            let all = crate::shopmoney::stacks(image, inventory);
            sample(image, inventory, &all);
        }
    }
}

/// # Safety
/// On the script thread, with the save guard and an idle cash sample.
unsafe fn sample(image: usize, inventory: u32, all: &[crate::shop::Item]) {
    let cash = crate::shopmoney::total(all);
    let mut lines = owners_lines();
    // SAFETY: by contract.
    lines.extend(unsafe { crate::shopmoney::buckme::sample(image, inventory, all) });
    let mut points = POINTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = points
        .last_mut()
        .filter(|p| p.cash == cash && p.lines == lines)
    {
        p.at = Instant::now();
        return;
    }
    points.push(Point {
        at: Instant::now(),
        cash,
        lines,
    });
    points.retain(|p| p.at.elapsed().as_millis() <= KEEP_MS * 2);
    let n = points.len();
    if n > KEEP * 2 {
        points.drain(..n - KEEP * 2);
    }
}

/// The words after `tag` of each line of `lines` that starts with it.
pub(crate) fn tagged<'a>(
    lines: &'a [String],
    tag: &str,
) -> impl Iterator<Item = Vec<&'a str>> + 'a {
    let tag = tag.to_owned();
    lines.iter().filter_map(move |l| {
        let mut w = l.split_whitespace();
        (w.next() == Some(tag.as_str())).then(|| w.collect())
    })
}

/// The value after `name` in `words` (name value pairs), parsed.
pub(crate) fn field<T: std::str::FromStr>(words: &[&str], name: &str) -> Option<T> {
    words
        .windows(2)
        .find(|p| p[0] == name)
        .and_then(|p| p[1].parse().ok())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keep_only_the_matching_vehicle_state_for_a_save() {
        let seen = SaveSeen {
            name: "TEST_SLOT".into(),
            version: 2,
            mod_dir: PathBuf::new(),
        };
        let current = vec!["stock1 1 2 3 4 5".to_owned()];
        let earlier = vec!["stock1 1 2 3 4 6".to_owned()];
        let parsed = parse(&compose(
            &seen,
            "test",
            &current,
            Some(111),
            &[(333, 1, earlier.clone())],
        ));
        assert_eq!(parsed.written, Some(2));
        assert_eq!(choose(&parsed, Some(111)).0, current);
        assert_eq!(choose(&parsed, Some(333)).0, earlier);
        assert_eq!(file_of(&seen), PathBuf::from("state-TEST_SLOT.txt"));
    }
}
