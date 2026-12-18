//! One prepared source hop for a returned first-parameter builder.
use crate::fx::{FxHashMap, FxHashSet};
use crate::query_annotation::heads::{bindings::Bindings, syntax::Syntax, HeadProof, Span};
use no_mistakes_ts_facts::module_facts::{ModuleBinding, TypeScriptModuleFacts};
use std::collections::BTreeSet;
mod source;
use source::source_proof;

#[derive(Clone, Debug)]
pub struct Pending {
    pub span: Span,
    pub imports: Vec<(String, String)>,
    pub proof: HeadProof,
}

pub(in super::super) fn module_projection(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    module: Option<&TypeScriptModuleFacts>,
    executors: &FxHashSet<Span>,
) -> (BTreeSet<String>, Vec<Pending>, Vec<(Span, HeadProof)>) {
    if syntax.returned_params.is_empty() && syntax.returned_param_roots.is_empty() {
        return Default::default();
    }
    let Some(module) = module else {
        return Default::default();
    };
    let roots = module
        .scopes
        .iter()
        .filter(|scope| scope.parent_id.is_none())
        .map(|scope| scope.id)
        .collect::<FxHashSet<_>>();
    let mut locals: FxHashMap<&str, Option<&ModuleBinding>> = FxHashMap::default();
    for binding in module
        .bindings
        .iter()
        .filter(|b| b.runtime && !b.imported && roots.contains(&b.scope_id))
    {
        locals
            .entry(binding.name.as_str())
            .and_modify(|owner| *owner = None)
            .or_insert(Some(binding));
    }
    let mut import_index: FxHashMap<usize, Option<(&str, &str)>> = FxHashMap::default();
    for import in module.imports.iter().filter(|item| !item.type_only) {
        for binding in import
            .bindings
            .iter()
            .filter(|item| !item.type_only && item.imported != "*")
        {
            import_index
                .entry(binding.binding_id)
                .and_modify(|entry| *entry = None)
                .or_insert(Some((import.specifier.as_str(), binding.imported.as_str())));
        }
    }
    let dynamic = {
        let mut values = syntax.dynamic_refs.clone();
        values.sort_unstable();
        values
    };
    let mut exported = BTreeSet::new();
    // Export aliases share one exact owner proof, including failed censuses.
    let mut source_proofs = FxHashMap::default();
    let mut seen = FxHashSet::default();
    let mut ambiguous = FxHashSet::default();
    for export in module.exports.iter().filter(|item| !item.type_only) {
        if !seen.insert(export.exported.as_str()) {
            exported.remove(export.exported.as_str());
            ambiguous.insert(export.exported.as_str());
        }
        if ambiguous.contains(export.exported.as_str()) || export.specifier.is_some() {
            continue;
        }
        let Some(owner) = locals.get(export.local.as_str()).copied().flatten() else {
            continue;
        };
        let declaration = (owner.span.start, owner.span.end);
        let Some(candidate) = syntax.returned_params.get(&declaration) else {
            continue;
        };
        if *source_proofs
            .entry(owner.id)
            .or_insert_with(|| source_proof(syntax, bindings, owner, candidate, &dynamic))
        {
            exported.insert(export.exported.clone());
        }
    }
    let mut pending = Vec::new();
    let mut local_proofs = Vec::new();
    for call in syntax
        .calls
        .iter()
        .filter(|call| executors.contains(&call.span))
    {
        let Some(declaration) = super::lifetime::declaration(syntax, bindings, call) else {
            continue;
        };
        let root = &syntax.returned_param_roots[&declaration];
        let mut imports = Vec::new();
        let proven = !root.sources.is_empty()
            && root.sources.iter().all(|&(callee, tag)| {
                let Some(callee_owner) = bindings.owner(callee) else {
                    return false;
                };
                let Some(tag_owner) = bindings.owner(tag) else {
                    return false;
                };
                if !tag_owner.imported || !bindings.trusted_import(tag_owner.id) {
                    return false;
                }
                if callee_owner.imported {
                    let Some((specifier, imported)) =
                        import_index.get(&callee_owner.id).copied().flatten()
                    else {
                        return false;
                    };
                    imports.push((specifier.to_string(), imported.to_string()));
                    return true;
                }
                let declaration = (callee_owner.span.start, callee_owner.span.end);
                let Some(candidate) = syntax.returned_params.get(&declaration) else {
                    return false;
                };
                source_proof(syntax, bindings, callee_owner, candidate, &dynamic)
            });
        if proven {
            if imports.is_empty() {
                local_proofs.push((call.span, root.proof));
            } else {
                pending.push(Pending {
                    span: call.span,
                    imports,
                    proof: root.proof,
                });
            }
        }
    }
    (exported, pending, local_proofs)
}
