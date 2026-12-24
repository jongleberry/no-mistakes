// Two platforms import each module. `windows.rs` declares both for a third.
pub mod posix;
pub mod wasi;
#[cfg(target_os = "wasi")]
pub use self::wasi as files;
#[cfg(target_os = "wasi")]
pub use self::wasi as paths;
#[cfg(unix)]
pub use self::posix as files;
#[cfg(unix)]
pub use self::posix as paths;

include!("windows.rs");
