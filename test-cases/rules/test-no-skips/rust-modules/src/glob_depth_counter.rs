mod glob_depth_chain;

use glob_depth_chain::m00::*;

#[glob_depth_chain::m01::deep_t]
#[ignore]
async fn ignored_at_exact_glob_depth_limit() {}

#[glob_depth_chain::m00::deep_t]
async fn non_skipped_past_glob_depth_limit() {}

#[test]
#[ignore]
fn real_test_with_deep_glob_in_scope() {}
