mod missing_glob_target;

mod missing_glob_shim {
    pub use super::missing_glob_target::*;
}

#[missing_glob_shim::missing_t]
#[ignore]
async fn ignored_through_missing_glob() {}
