mod broken;
use broken::t;

#[t]
#[ignore]
async fn ignored_broken_module_alias() {}
