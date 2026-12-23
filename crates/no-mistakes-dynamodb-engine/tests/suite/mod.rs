//! All integration tests of this crate, linked in one harness.

// The harness belongs to the crate root, which the test-correspondence rule reads from this import.
use no_mistakes_dynamodb_engine as _;

#[path = "../access_safety_tests.rs"]
mod access_safety_tests;
#[path = "../budgets_tests.rs"]
mod budgets_tests;
#[path = "../local_clients_tests.rs"]
mod local_clients_tests;
#[path = "../local_clients_unknown_tests.rs"]
mod local_clients_unknown_tests;
#[path = "../native_batch_paths_tests.rs"]
mod native_batch_paths_tests;
#[path = "../neutral_factory_tests.rs"]
mod neutral_factory_tests;
#[path = "../response_tests.rs"]
mod response_tests;
#[path = "../retry_edges_tests.rs"]
mod retry_edges_tests;
#[path = "../retry_proof_tests.rs"]
mod retry_proof_tests;
#[path = "../review_followup_tests.rs"]
mod review_followup_tests;
#[path = "../review_regressions_tests.rs"]
mod review_regressions_tests;
#[path = "../review_round3_tests.rs"]
mod review_round3_tests;
#[path = "../rust_static_clients_tests.rs"]
mod rust_static_clients_tests;
#[path = "../static_followups.rs"]
mod static_followups;
#[path = "../wrapper_caller_tests.rs"]
mod wrapper_caller_tests;
