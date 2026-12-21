mod child;

#[child::other_bin_t]
#[ignore]
async fn ignored_src_other_bin_sub() {}
