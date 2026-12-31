use super::{CheckFactMap, DepGraph, NodeId, Path, TsFactLookup};
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::ts_source::module_facts::BindingReference;
use no_mistakes_core::codebase::ts_symbols::{Export, ExportKind, FileSymbols};

/// One graph node may expose both a local alias and a value. Plain barrels
/// forward both until a local alias takes over the type namespace.
pub(crate) fn paired_alias(symbols: &FileSymbols, export: &Export) -> bool {
    matches!(export.kind, ExportKind::TypeAlias)
        && symbols.exports.iter().any(|other| {
            other.name == export.name && !other.is_type_only && other.kind == ExportKind::Const
        })
}

pub(super) fn shadows(facts: &CheckFactMap, relay: &NodeId) -> bool {
    let Some((path, name)) = relay.as_symbol() else {
        return false;
    };
    facts
        .get_ts_facts(path)
        .and_then(|ts| ts.symbols.as_ref())
        .is_some_and(|symbols| {
            symbols
                .exports
                .iter()
                .any(|export| export.name == name && paired_alias(symbols, export))
        })
}

/// Selector edges combine all uses of a named import. Inspect its resolved
/// references for mixed uses and erased value queries such as `typeof X`.
pub(super) fn reads_alias(
    graph: &DepGraph,
    facts: &CheckFactMap,
    importer: &Path,
    node: &NodeId,
    typed: bool,
    type_selector: bool,
) -> Option<bool> {
    let (target, name) = node.as_symbol()?;
    let module = facts.get_ts_facts(importer)?.module_bindings.as_ref()?;
    let mut matched = false;
    let mut reads = false;
    for import in &module.imports {
        // The selector accounts for erased bindings and namespace type members.
        let resolved = if type_selector {
            graph.type_selector_target(importer, &import.specifier)
        } else {
            graph.resolved_import_file_for_kind(importer, &import.specifier, ImportKind::Static)
        };
        if resolved != Some(target) {
            continue;
        }
        if import.qualifier.as_deref() == Some(name) {
            matched = true;
            reads |= !module.import_type_queries.contains(&import.span.start);
        }
        for binding in &import.bindings {
            if binding.kind == "namespace" {
                let Some(members) = &binding.namespace_members else {
                    continue;
                };
                let type_members = if binding.type_only {
                    members
                } else {
                    &binding.namespace_type_members
                };
                if type_members.iter().any(|member| member == name) {
                    matched = true;
                    let refs = &module.bindings.get(binding.binding_id)?.references;
                    reads |= namespace_reads_type(type_members, refs)?;
                } else {
                    matched |= members.iter().any(|member| member == name);
                }
                continue;
            }
            if binding.imported != name {
                continue;
            }
            matched = true;
            let local = module.bindings.get(binding.binding_id)?;
            reads |= local.references.is_empty()
                && (typed || type_selector || binding.type_only || import.type_only);
            reads |= local.references.iter().any(|r| {
                r.type_only
                    && !r.type_query
                    && !module.exports.iter().any(|e| {
                        e.specifier.is_none()
                            && e.local == binding.local
                            && e.span.start <= r.span.start
                            && r.span.end <= e.span.end
                    })
            });
        }
    }
    matched.then_some(reads)
}

// The prepared member lists combine annotations and erased value queries.
// With several names, a query cannot be attributed to a particular member.
fn namespace_reads_type(type_members: &[String], refs: &[BindingReference]) -> Option<bool> {
    if !refs.iter().any(|r| r.type_query) {
        return Some(true);
    }
    if type_members.windows(2).any(|pair| pair[0] != pair[1]) {
        return None;
    }
    Some(refs.iter().any(|r| r.type_only && !r.type_query))
}
