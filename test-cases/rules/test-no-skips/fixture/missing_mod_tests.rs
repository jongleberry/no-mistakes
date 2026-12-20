mod missing_shim;
use missing_shim::missing_t;

#[missing_t]
#[ignore]
async fn ignored_missing_module_alias() {}
