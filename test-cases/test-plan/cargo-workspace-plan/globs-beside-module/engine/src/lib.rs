// Every build has `colors`, so it hides the one that the glob brings in.
mod defaults;
pub use self::defaults::*;
pub mod colors;

// The second glob goes through a module that the first one brings in.
#[cfg(not(windows))]
mod posix;
#[cfg(not(windows))]
pub use self::posix::*;
#[cfg(windows)]
#[path = "hub_windows.rs"]
pub mod hub;
pub use self::hub::*;
#[cfg(windows)]
#[path = "timers_windows.rs"]
pub mod timers;

// The file itself says that only some builds have it.
pub mod sounds;

// Each device brings in every name of the crate again.
#[cfg(windows)]
#[path = "limits_windows.rs"]
pub mod limits;
#[cfg(not(windows))]
pub mod audio {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::audio::*;
#[cfg(not(windows))]
pub mod battery {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::battery::*;
#[cfg(not(windows))]
pub mod camera {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::camera::*;
#[cfg(not(windows))]
pub mod disk {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::disk::*;
#[cfg(not(windows))]
pub mod display {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::display::*;
#[cfg(not(windows))]
pub mod keyboard {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::keyboard::*;
#[cfg(not(windows))]
pub mod memory {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::memory::*;
#[cfg(not(windows))]
pub mod mouse {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::mouse::*;
#[cfg(not(windows))]
pub mod printer {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::printer::*;
#[cfg(not(windows))]
pub mod radio {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::radio::*;
#[cfg(not(windows))]
pub mod sensor {
    pub use crate::*;
}
#[cfg(not(windows))]
pub use self::sensor::*;
#[cfg(not(windows))]
pub mod touchpad {
    pub use crate::*;
    pub mod limits;
}
#[cfg(not(windows))]
pub use self::touchpad::*;
