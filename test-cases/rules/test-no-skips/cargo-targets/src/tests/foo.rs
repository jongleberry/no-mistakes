mod inner {
    #[path = "harness.rs"]
    pub mod harness;
}

mod child;

#[inner::harness::nested_t]
#[ignore]
async fn ignored_nested_inline_path() {}

#[child::child_t]
#[ignore]
async fn ignored_nested_child_mod() {}

#[inner::harness::decoy_t]
#[ignore]
async fn counter_should_not_hit_parent_decoy() {}
