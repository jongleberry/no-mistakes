//! Lightweight query subcommands (issue #417).
//!
//! These trade the full structural questions of `dependencies`/`dependents`
//! for short queries about named files that an agent can reach for without
//! formulating a graph traversal. Local queries (`resolve-check`, the export
//! list of `exports-of`, `string-literals`, `static-call-properties`) only
//! parse their target files, which may be many; reverse queries (`importers`,
//! `dead-exports`, and the "who imports each" of `exports-of`) project a
//! prepared [`SymbolIndex`] reverse import scan. `call-sites` projects resolved
//! callable identities from the canonical graph; `importers --tests` uses the
//! shared test-impact graph.
//!
//! [`SymbolIndex`]: crate::codebase::dependencies::graph::SymbolIndex

pub mod call_sites;
pub mod dead_exports;
pub mod exports_of;
pub mod importers;
pub mod lang_refs;
pub mod resolve_check;
pub mod sql_relations;
pub mod static_call_properties;
pub mod string_literals;

mod diagnostics;
pub(crate) use diagnostics::jsdoc_gap_may_name_target;
pub use diagnostics::QueryDiagnostics;
#[doc(hidden)]
pub use diagnostics::{glob_may_load, may_load};
mod file_facts;
pub mod render;
mod reverse;
mod shared;
#[cfg(test)]
mod test_support;

pub use call_sites::CallSitesArgs;
pub use dead_exports::DeadExportsArgs;
pub use exports_of::ExportsOfArgs;
pub use importers::ImportersArgs;
pub use resolve_check::ResolveCheckArgs;
pub use sql_relations::SqlRelationsArgs;
pub use static_call_properties::StaticCallPropertiesArgs;
pub use string_literals::StringLiteralsArgs;

fn ensure_module_target(target: &shared::Target, command: &str) -> anyhow::Result<()> {
    // Embedded scripts provide graph edges, but the standalone export parser
    // cannot interpret component markup or compiler-generated exports.
    if target
        .abs_file
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("vue") || ext.eq_ignore_ascii_case("svelte"))
    {
        let file = shared::rel_str(&target.abs_file, &target.root);
        anyhow::bail!(
            "{file}: {command} does not support Vue or Svelte components. Use dependents to find importers."
        );
    }
    Ok(())
}
