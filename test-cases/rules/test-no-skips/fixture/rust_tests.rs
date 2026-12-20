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
