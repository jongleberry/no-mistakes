#![deny(clippy::redundant_clone)]

pub mod ast;
pub mod builtin_receivers;
pub mod comment_parser;
pub mod commonjs;
pub mod derived_arrays;
pub mod env_reads;
pub mod erased_imports;
pub mod extract;
pub mod fixture_reads;
#[doc(hidden)]
pub mod fx;
pub mod glob_braces;
pub mod hooks;
pub mod jsx;
pub mod module_facts;
pub mod module_resolution;
pub mod node_builtins;
pub mod path_norm;
pub mod runtime_flags;
pub mod syntax_error;
pub mod syntax_helpers;
#[cfg(test)]
pub(crate) mod test_support;
pub mod unread;
pub mod vitest_mock_plan;
