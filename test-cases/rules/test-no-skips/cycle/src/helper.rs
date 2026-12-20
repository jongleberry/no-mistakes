#[cfg(any())]
#[path = "../src/lib.rs"]
mod back_to_root;

#[cfg(any())]
#[path = "./sub/../../src/helper.rs"]
mod self_through_parent;

pub use tokio::test as helper_t;
