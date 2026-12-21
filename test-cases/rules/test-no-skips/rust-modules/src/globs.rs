mod glob_source {
    pub use tokio::main as glob_not_a_test;
    use tokio::test as glob_private_t;
    pub use tokio::test as glob_t;
}

mod glob_reexport {
    pub use super::glob_source::*;
}

mod private_glob_reexport {
    use super::glob_source::*;
}

mod tokio_glob {
    pub use tokio::*;
}

mod rstest_glob {
    pub use rstest::*;
}

mod shadowed_glob {
    pub use tokio::main as test;
    pub use tokio::*;
}

mod ext_glob_harness;

mod glob_cycle_a {
    pub use super::glob_cycle_b::*;
}

mod glob_cycle_b {
    pub use super::glob_cycle_a::*;
}

mod cfg_glob_alias {
    pub use super::glob_source::*;
}

#[cfg(feature = "a")]
use cfg_glob_alias::missing_name as chosen;
#[cfg(not(feature = "a"))]
use cfg_glob_alias::glob_t as chosen;

#[glob_reexport::glob_t]
#[ignore]
async fn ignored_local_glob_reexport() {}

mod via_use_glob {
    use super::glob_reexport::*;

    #[glob_t]
    #[ignore]
    async fn ignored_imported_glob_reexport() {}
}

#[tokio_glob::test]
#[ignore]
async fn ignored_tokio_glob_reexport() {}

#[rstest_glob::rstest]
#[ignore]
fn ignored_rstest_glob_reexport() {}

#[ext_glob_harness::shared_t]
#[ignore]
async fn ignored_external_file_glob_reexport() {}

#[chosen]
#[ignore]
async fn ignored_cfg_second_glob_branch() {}

#[glob_reexport::glob_not_a_test]
#[ignore]
async fn counter_glob_non_test() {}

#[glob_reexport::glob_private_t]
#[ignore]
async fn counter_glob_private_target() {}

#[private_glob_reexport::glob_t]
#[ignore]
async fn counter_private_glob_reexport() {}

#[tokio_glob::main]
#[ignore]
async fn counter_tokio_glob_main() {}

#[shadowed_glob::test]
#[ignore]
async fn counter_named_shadows_glob() {}

#[glob_cycle_a::unknown]
#[ignore]
async fn counter_glob_cycle_terminates() {}

use external_unknown::*;

#[external_attr]
#[ignore]
fn counter_external_unknown_glob() {}
