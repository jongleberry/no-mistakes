mod inner {
    #[path = "harness.rs"]
    pub mod harness;
}

#[inner::harness::decoy_t]
#[ignore]
async fn ignored_custom_target_root() {}

#[inner::harness::nested_t]
#[ignore]
async fn counter_custom_target_root() {}
