mod parse;
mod parse_bindings;
mod parse_conditional;
mod parse_helpers;
mod parse_invocations;
mod parse_items;
mod parse_patterns;
mod parse_receiver;
mod resolve;
mod resolve_ctx;
mod resolve_helpers;
mod types;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod parse_tests;

pub(crate) use parse::extract_csharp_invocations;
pub(crate) use resolve::resolve_dotnet_invocations;
pub(crate) use types::CSharpFileInvocations;
