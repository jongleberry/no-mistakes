mod clock;
mod money;

pub use money::Money;

pub mod prelude {
    pub use crate::clock::Clock;
}

pub mod widget;
pub use base::gauge;
