//! The DLL's start: settings, log, the title, the addresses, the hooks.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
pub fn attach(module: usize) {
    // Share only the single-instance lock with older installations to avoid double hooks.
    let name: Vec<u16> = format!("Local\\phonemod-{}", std::process::id())
        .encode_utf16()
        .chain(Some(0))
        .collect();
    // SAFETY: a named mutex of our own, kept for the process's life.
    let first = unsafe {
        let m =
            windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        !m.is_null()
            && windows_sys::Win32::Foundation::GetLastError()
                != windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS
    };
    if !first {
        return;
    }
    let dir = dll_dir(module).unwrap_or_else(|| PathBuf::from("."));
    let _ = std::thread::Builder::new()
        .name("vice-dealers".into())
        .spawn(move || run(&dir));
}

fn dll_dir(module: usize) -> Option<PathBuf> {
    larp_hle::runtime::image_path(module).and_then(|p| p.parent().map(Path::to_path_buf))
}
fn home(dir: &Path) -> PathBuf {
    std::env::var_os("LARP_DATA_DIR").map_or_else(|| dir.to_path_buf(), PathBuf::from)
}

fn init_log(dir: &Path) {
    let path = home(dir).join("vice-all-you-can-buy.log");
    if let Ok(file) = std::fs::File::create(&path) {
        let _ = tracing_subscriber::fmt()
            .with_writer(std::sync::Mutex::new(file))
            .with_ansi(false)
            .with_target(true)
            .try_init();
    }
}

fn run(dir: &Path) {
    init_log(dir);
    tracing::info!("Vice All you Can Buy {}: loaded", env!("CARGO_PKG_VERSION"));
    let started = Instant::now();
    let base = loop {
        if let Some(b) = larp_hle::title::find() {
            break b;
        }
        if started.elapsed() > Duration::from_secs(600) {
            tracing::warn!("Vice All you Can Buy: no title image appeared in 10 minutes: off");
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let file = larp_hle::runtime::image_path(base);
    tracing::info!(
        "Vice All you Can Buy: the title is at {base:#x} after {} ms ({})",
        started.elapsed().as_millis(),
        file.as_deref()
            .map_or("no file".into(), |f| f.display().to_string())
    );
    if let Err(e) = crate::modaddr::init(base, file.as_deref(), true) {
        tracing::warn!("Vice All you Can Buy: off: {e}");
        return;
    }

    crate::modaddr::set_in_dll(crate::shoprooms::tick);
    if let Err(e) =
        larp_hle::modules::xgamesave::install(base, home(dir).join("vice-all-you-can-buy"))
    {
        tracing::error!("Save tracking unavailable, dealerships disabled ({e})");
        return;
    }
    if crate::shop::install(base) {
        tracing::info!(
            "Vice All you Can Buy ready, {} vehicles",
            crate::catalog::catalog().len()
        );
    }
}
