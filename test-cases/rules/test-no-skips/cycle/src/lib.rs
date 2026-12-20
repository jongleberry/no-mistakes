#[cfg(any())]
#[path = "../src/lib.rs"]
mod again;

mod helper;
use helper::helper_t;

#[helper_t]
#[ignore]
async fn ignored_after_cycle() {}
