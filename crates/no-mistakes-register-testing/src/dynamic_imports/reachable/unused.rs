use super::ReachableContext;
use no_mistakes_core::codebase::dependencies::extract::{ImportKind, ImportedBindingKind};
use no_mistakes_core::codebase::dependencies::graph::{EdgeKind, NodeId};
use std::collections::HashSet;
use std::path::Path;

// Absence from the call index is not proof of non-use. Only suppress a direct
// export with no local readers and a complete chain of discarded named imports.
pub(super) fn proven(ctx: &ReachableContext<'_>, file: &Path, offset: u32) -> bool {
    let Some(shared) = ctx.shared else {
        return false;
    };
    let Some(facts) = shared.ts.get(file).and_then(|f| f.dynamic_imports.as_ref()) else {
        return false;
    };
    let Some(name) = facts.bun.isolated_exports.get(&offset) else {
        return false;
    };
    let edges = ctx.graph.test_runtime_edges(ctx.runtime.map(|r| r.0));
    let mut pending = vec![(file.to_owned(), name.clone())];
    let mut seen = HashSet::new();
    while let Some((target, name)) = pending.pop() {
        if !seen.insert((target.clone(), name.clone())) {
            return false;
        }
        let Some(readers) = edges.reverse_neighbors(&NodeId::file(&target)) else {
            return false;
        };
        for (node, kind) in readers {
            if *kind != EdgeKind::Import {
                return false;
            }
            let Some(source) = node.as_file() else {
                return false;
            };
            let Some(facts) = shared.ts.get(source) else {
                return false;
            };
            let Some(dynamic) = facts.dynamic_imports.as_ref() else {
                return false;
            };
            let ts = &facts.ts;
            let mut accounted = false;
            for import in ts.imports.iter().filter(|i| {
                ctx.graph.resolved_import_file(source, &i.specifier) == Some(target.as_path())
            }) {
                if import.kind != ImportKind::Static {
                    return false;
                }
                let spec = &import.specifier;
                if import.re_export {
                    if ts.star_reexport_specifiers.contains(spec) {
                        return false;
                    }
                    for export in ts
                        .exported_bindings
                        .iter()
                        .filter(|e| e.specifier.as_ref() == Some(spec))
                    {
                        if export.local != name {
                            return false;
                        }
                        pending.push((source.to_owned(), export.exported.clone()));
                        accounted = true;
                    }
                } else {
                    for binding in ts.imported_bindings.iter().filter(|b| &b.specifier == spec) {
                        if binding.kind != ImportedBindingKind::Named
                            || (binding.imported == name
                                && !dynamic.bun.discarded.contains(&binding.local))
                        {
                            return false;
                        }
                        accounted = true;
                    }
                }
            }
            if !accounted {
                return false;
            }
        }
    }
    true
}
