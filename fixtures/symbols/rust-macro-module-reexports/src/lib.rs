cfg_if::cfg_if! {
    if #[cfg(unix)] {
        mod sys;
    }
}
ext_macros::declare_mod!(mac_sys);
pub use sys::open as open_handle;
pub use crate::sys::close as close_handle;
pub use mac_sys::open as mac_open_handle;
pub use crate::mac_sys::close as mac_close_handle;
use mac_sys::ping;
pub use ping as ping_handle;
pub mod facade;
pub use facade::probe as probe_handle;
pub mod mac_facade;
pub use mac_facade::probe as mac_probe_handle;
pub mod plain;
pub use plain::extra as extra_handle;
mod caller;
mod twin;
