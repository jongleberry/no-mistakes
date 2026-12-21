#[path = "top_harness.rs"]
mod top_harness;

#[top_harness::top_not_a_test]
#[ignore]
async fn counter_top_level_path_no_stem() {}

pub mod inner {
    #[path = "harness.rs"]
    pub mod harness;

    use harness::{inner_not_a_test, inner_t};

    #[inner_t]
    #[ignore]
    async fn ignored_inline_path_in_non_root() {}

    #[inner_not_a_test]
    #[ignore]
    async fn counter_inline_path_non_test() {}
}

pub mod missing_inner {
    #[path = "decoy_only.rs"]
    pub mod decoy;
}
