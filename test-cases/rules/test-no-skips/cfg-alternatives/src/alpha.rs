pub use core::prelude::v1::test as case;

#[case]
#[ignore]
fn alpha_skip() {}

#[case]
fn alpha_clean() {}

#[self::case]
#[ignore]
fn self_skip() {}

#[crate::first::case]
#[ignore]
fn crate_skip() {}

mod nested {
    use super::case;

    #[case]
    #[ignore]
    fn super_skip() {}

    #[case]
    fn super_clean() {}
}
