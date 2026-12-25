// Each module brings in all others, and has a `limits` that a build can lack.
pub mod audio;
pub mod battery;
pub mod camera;
pub mod disk;
pub mod display;
pub mod keyboard;
pub mod memory;
pub mod mouse;
pub mod printer;
pub mod radio;
pub mod sensor;
pub mod touchpad;

pub use self::audio::*;
pub use self::battery::*;
pub use self::camera::*;
pub use self::disk::*;
pub use self::display::*;
pub use self::keyboard::*;
pub use self::memory::*;
pub use self::mouse::*;
pub use self::printer::*;
pub use self::radio::*;
pub use self::sensor::*;
pub use self::touchpad::*;
