pub mod core_api;
mod relay;
pub use relay::*;
mod client;
mod lamp;
#[cfg(feature = "primary")]
pub use core_api::Signal as Out;
#[cfg(not(feature = "primary"))]
pub use alternate::Signal as Out;
mod alternate {
    pub trait Signal {
        fn tick(&self);
        type Mode;
    }
}
mod bells;
pub trait Gong {
    fn tick(&self);
}
