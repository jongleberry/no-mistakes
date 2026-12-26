#[cfg(feature = "alt")]
mod sys {
    pub use crate::unix_impl::now;
}
#[cfg(not(feature = "alt"))]
mod sys {
    pub use crate::other_impl::now;
}

pub fn read_time() -> u8 {
    sys::now()
}

#[cfg(feature = "alt")]
mod backend_hub {
    pub use crate::unix_impl as backend;
}
#[cfg(not(feature = "alt"))]
mod backend_hub {
    pub use crate::other_impl as backend;
}

pub fn read_via_glob() -> u8 {
    use backend_hub::backend::*;
    now()
}

#[cfg(feature = "alt")]
mod mixed_sys {
    pub fn now() -> u8 {
        9
    }
}
#[cfg(not(feature = "alt"))]
mod mixed_sys {
    pub use crate::other_impl::now;
}

pub fn read_mixed() -> u8 {
    mixed_sys::now()
}

#[cfg(feature = "alt")]
mod shared_sys {
    pub use crate::shared_impl::steady;
}
#[cfg(not(feature = "alt"))]
mod shared_sys {
    pub use crate::shared_impl::steady;
}

pub fn read_steady() -> u8 {
    shared_sys::steady()
}
