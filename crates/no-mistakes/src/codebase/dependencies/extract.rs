pub use no_mistakes_ts_facts::extract::*;

use crate::codebase::ts_source::facts::TsFactPlan;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::Program;
use std::path::{Path, PathBuf};

pub const VALUE_FLOW_EXCLUDED: &str = "value-flow extraction skipped by valueFlowExclude";

pub(crate) fn extract_import_facts_with_forwarders(
    program: &Program<'_>,
    source: &str,
    plan: TsFactPlan,
    (context, path): (
        &crate::codebase::ts_source::facts::TsFactContext,
        &std::path::Path,
    ),
    forwarders: std::sync::Arc<FxHashSet<u32>>,
    mapper_bindings: FxHashMap<u32, u32>,
) -> ImportFacts {
    let skip = plan.needs_value_flow() && context.value_flow_exclude.contains(path);
    let demands = ExtractDemands {
        resources: plan.resources,
        symbol_references: plan.symbol_references
            || plan.imports
            || plan.resources
            || plan.needs_value_flow(),
        injected_require: context.injected_require,
        per_item_calls: plan.per_item_calls,
        query_chunk_proofs: plan.query_chunk_proofs,
        value_flow: plan.needs_value_flow() && !skip,
        identifier_provenance: plan.identifier_provenance,
        // Query chunk proofs also collect per-item calls. Both paths need dead
        // ranges and parameter spans when tracing callbacks through value flow.
        call_eligibility: plan.call_eligibility
            || ((plan.per_item_calls || plan.query_chunk_proofs) && plan.value_flow),
        scoped_transaction_handles: plan.scoped_transaction_handles,
        held_client_facts: plan.held_client_facts,
        checkout_methods: context.checkout_methods.clone(),
        factory_end_groups: context.factory_end_groups.clone(),
    };
    let mut facts = extract_import_facts_with_prepared_mapper_bindings(
        program,
        source,
        demands,
        forwarders,
        mapper_bindings,
    );
    for (mut site, base, field) in std::mem::take(&mut facts.namespaces.created_loads) {
        if let Some(specifier) = loader_specifier(&base, path, &site.specifier) {
            if site.specifier != specifier {
                facts
                    .namespaces
                    .loader_sources
                    .push((facts.imports.len(), site.specifier));
                site.specifier = specifier;
            }
            // The semantic selector pass handles createRequire(import.meta.url).
            // Other static bases can only be resolved here, with the file path.
            if site.kind == ImportKind::Require && !matches!(base, RequireBase::Module) {
                facts.namespaces.loader_reads.push(facts.imports.len());
            }
            if field {
                facts.instance_field_imports.push(facts.imports.len());
            }
            facts.imports.push(site);
        } else {
            facts.namespaces.incomplete_created_require_target = true;
        }
    }
    if skip {
        facts.value_flow.incomplete_reason = Some(VALUE_FLOW_EXCLUDED.into());
    }
    facts
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "extract/tests/no_object_mutation_literal.rs"]
mod no_object_mutation_literal;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "extract_value_flow/identifier_provenance_demand_tests.rs"]
mod identifier_provenance_demand_tests;

// Keep the original spelling for same-directory loads. A different base must
// never fall through to the importing file's directory.
fn loader_specifier(base: &RequireBase, path: &Path, specifier: &str) -> Option<String> {
    let loader = loader_path(base, path)?;
    let directory = if loader.to_str()?.ends_with(std::path::is_separator) {
        &loader
    } else {
        loader.parent()?
    };
    if directory == path.parent()? {
        return Some(specifier.to_owned());
    }
    let target = crate::codebase::ts_resolver::normalize_path(&directory.join(specifier));
    // Store a portable relative specifier so reports never expose checkout paths.
    for (up, ancestor) in path.parent()?.ancestors().enumerate() {
        if target.starts_with(ancestor) {
            let prefix = if up == 0 {
                "./".to_owned()
            } else {
                "../".repeat(up)
            };
            let suffix = crate::codebase::ts_source::relative_slash_path(ancestor, &target);
            return Some(prefix + &suffix);
        }
    }
    None
}

pub(super) fn loader_path(base: &RequireBase, path: &Path) -> Option<PathBuf> {
    use url::Url;
    match base {
        RequireBase::Module => Some(path.to_owned()),
        RequireBase::RelativeUrl(value) => Url::from_file_path(path)
            .ok()?
            .join(value)
            .ok()?
            .to_file_path()
            .ok(),
        RequireBase::Literal(value) if Path::new(value).is_absolute() => Some(PathBuf::from(value)),
        RequireBase::Literal(value) => Url::parse(value).ok()?.to_file_path().ok(),
        RequireBase::Unknown => None,
    }
}
