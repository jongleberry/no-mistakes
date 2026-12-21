mod inner {
    #[path = "only_in_parent.rs"]
    pub mod harness;
}

#[inner::harness::decoy_t]
#[ignore]
async fn missing_should_not_use_parent_decoy() {}
