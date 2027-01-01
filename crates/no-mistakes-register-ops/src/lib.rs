//! Actions, DynamoDB, queues, tsconfig-gate, and ops rule registration adapters above `no-mistakes-core`.

pub mod actions;
pub mod dynamodb;
pub mod no_git_identity_mutation;
pub mod no_raw_ephemeral_port;
pub mod no_sparse_checkout;
pub mod ops_inline;
pub mod queues;
pub mod shellcheck_runner;
pub mod terraform_iam_no_undocumented_wildcards;
pub mod tsconfig_gate;
pub mod version_pin_consistency;
