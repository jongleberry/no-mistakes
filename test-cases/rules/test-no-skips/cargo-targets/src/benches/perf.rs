mod child;

#[child::bench_t]
#[ignore]
async fn ignored_src_benches_sub() {}
