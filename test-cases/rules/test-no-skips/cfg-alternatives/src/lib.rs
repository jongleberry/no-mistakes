#[cfg(unix)]
#[path = "alpha.rs"]
mod first;
#[cfg(windows)]
#[path = "beta.rs"]
mod first;

#[cfg(unix)]
#[path = "gamma.rs"]
mod second;
#[cfg(windows)]
#[path = "delta.rs"]
mod second;

#[cfg(unix)]
mod mixed {
    use core::prelude::v1::test as local;

    #[local]
    #[ignore]
    fn inline_skip() {}

    #[local]
    fn inline_clean() {}
}
#[cfg(windows)]
#[path = "external.rs"]
mod mixed;

#[cfg(unix)]
#[path = "absent.rs"]
mod partial;
#[cfg(windows)]
#[path = "present.rs"]
mod partial;

mod outside;
mod uncertain;
