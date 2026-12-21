mod billing;

mod inner {
    #[path = "harness.rs"]
    mod harness;

    use harness::root_inner_t;

    #[root_inner_t]
    #[ignore]
    async fn ignored_root_inline_path() {}
}

#[billing::inner::harness::inner_t]
#[ignore]
async fn ignored_via_non_root_mod_inline_path() {}
