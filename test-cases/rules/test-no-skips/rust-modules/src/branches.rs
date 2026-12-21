#[path = "shared_harness.rs"]
mod branch_a;

#[path = "shared_harness.rs"]
mod branch_b;

#[branch_a::shared_t]
#[ignore]
async fn ignored_first_branch() {}

#[branch_b::shared_t]
#[ignore]
async fn ignored_second_branch() {}

#[branch_b::shared_not_a_test]
#[ignore]
async fn non_test_second_branch() {}
