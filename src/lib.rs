//! Vice All you Can Buy. See CREDITS.md for source attribution.
mod catalog;
mod front;
mod hud;
mod modaddr;
mod modsave;
mod shop;
mod shop_events;
mod phonescreen;
mod phone;
mod shopmoney;
mod shopnames;
mod shoprooms;

use std::ffi::c_void;

use windows_sys::Win32::Foundation::HINSTANCE;
use windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: our own module handle.
        unsafe { DisableThreadLibraryCalls(module) };
        front::attach(module as usize);
    }
    1
}
