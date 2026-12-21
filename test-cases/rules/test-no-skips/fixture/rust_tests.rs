#[test]
fn runs_normally() {
    assert_eq!(1 + 1, 2);
}

#[test]
#[ignore]
fn ignored_bare() {}

#[test]
#[ignore = "waiting on fixture"]
fn ignored_reason() {}

#[test]
#[cfg(any())]
fn disabled_cfg_any() {}

#[test]
#[cfg_attr(not(feature = "extra"), ignore)]
fn conditional_ignore() {}

#[test]
// no-mistakes-disable-next-line test-no-skips
#[ignore]
fn suppressed_ignore() {}

#[ignore]
fn helper_not_a_test() {}

pub use tokio::{test as runtime_check, main as entry};

#[runtime_check]
#[ignore]
async fn ignored_alias() {}

#[entry]
#[ignore]
async fn unrelated_alias() {}

mod shim {
    pub use tokio::test as t;
    pub use tokio::main as not_a_test;
    use tokio::test as private_t;
}

use shim::{t, not_a_test};

#[t]
#[ignore]
async fn ignored_reexported_alias() {}

#[not_a_test]
#[ignore]
async fn ignored_reexported_non_test() {}

mod nested_reexport {
    use super::shim::t;

    #[t]
    #[ignore]
    async fn ignored_super_reexport() {}
}

use test_case::test_case;

#[test_case(1)]
#[ignore]
fn external_same_name_macro() {}

mod shadowed_shim {
    pub use tokio::main as test;
}

use shadowed_shim::test as shadowed_entry;

#[shadowed_shim::test]
#[ignore]
async fn ignored_shadowed_qualified_test() {}

#[shadowed_entry]
#[ignore]
async fn ignored_shadowed_imported_test() {}

mod shadowed_local {
    use tokio::main as test;

    #[test]
    #[ignore]
    async fn ignored_shadowed_bare_test() {}
}

mod cfg_test_first {
    #[cfg(feature = "alpha")]
    use tokio::test as runner;
    #[cfg(not(feature = "alpha"))]
    use tokio::main as runner;

    #[runner]
    #[ignore]
    async fn ignored_cfg_test_first() {}
}

mod cfg_non_test_first {
    #[cfg(feature = "alpha")]
    use tokio::main as runner;
    #[cfg(not(feature = "alpha"))]
    use tokio::test as runner;

    #[runner]
    #[ignore]
    async fn ignored_cfg_non_test_first() {}
}

mod cfg_both_non_test {
    #[cfg(feature = "alpha")]
    use tokio::main as runner;
    #[cfg(not(feature = "alpha"))]
    use core::prelude::v1::deprecated as runner;

    #[runner]
    #[ignore]
    async fn ignored_cfg_both_non_test() {}
}

mod crate_private_scope {
    use tokio::test as private_t;

    #[crate::crate_private_scope::private_t]
    #[ignore]
    async fn ignored_crate_private_in_own_mod() {}

    #[self::private_t]
    #[ignore]
    async fn ignored_self_private_in_own_mod() {}
}

#[crate::crate_private_scope::private_t]
#[ignore]
async fn ignored_crate_private_from_outside() {}

#[shim::private_t]
#[ignore]
async fn ignored_shim_private_from_outside() {}
mod ext_shim;
use ext_shim::{deep_t, ext_not_a_test, ext_private_t, ext_t};

#[ext_t]
#[ignore]
async fn ignored_file_reexport() {}

#[deep_t]
#[ignore]
async fn ignored_nested_file_reexport() {}

#[ext_not_a_test]
#[ignore]
async fn ignored_file_reexport_non_test() {}

#[ext_private_t]
#[ignore]
async fn ignored_file_private_reexport() {}

mod dir_shim;
use dir_shim::dir_t;

#[dir_t]
#[ignore]
async fn ignored_dir_mod_reexport() {}

#[path = "custom_shim_file.rs"]
mod custom_shim;
use custom_shim::path_t;

#[path_t]
#[ignore]
async fn ignored_path_attr_reexport() {}

mod absent_unused;
