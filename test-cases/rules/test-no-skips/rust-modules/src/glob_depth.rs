mod glob_depth_chain;

use glob_depth_chain::m00 as deep_root;

#[deep_root::deep_t]
#[ignore]
async fn ignored_past_glob_depth_limit() {}
