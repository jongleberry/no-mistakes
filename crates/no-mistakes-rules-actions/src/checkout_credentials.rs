//! `github-actions-checkout-credentials` evaluation on caller-provided
//! workflow YAML. Callers own option validation (`defaultBranch`), file
//! selection, `SourceStore` reads, and suppression.

pub mod checkout;
mod events;
mod findings;
mod inputs;
mod permissions;
mod refs;
pub mod uses;

pub use checkout::analyze_with_default_branch;

pub const RULE_ID: &str = no_mistakes_actions_engine::ids::GITHUB_ACTIONS_CHECKOUT_CREDENTIALS;

#[cfg(test)]
mod tests;
