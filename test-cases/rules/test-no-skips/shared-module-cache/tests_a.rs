mod shared_shim;
use shared_shim::shared_t;

#[shared_t]
#[ignore]
async fn skipped_a() {}
