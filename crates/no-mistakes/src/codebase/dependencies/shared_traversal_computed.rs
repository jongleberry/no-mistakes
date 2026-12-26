// Forward import-only traversals can publish facts lazily. Inspect both sources
// before the pending facts are merged into the shared traversal context.
fn computed_import_diagnostics(
    shared: &SharedTraversalContext,
    direction: Direction,
    answered: &[&Path],
    wants: impl Fn(EdgeKind) -> bool,
) -> Vec<crate::codebase::ts_resolver::TsConfigDiagnostic> {
    use crate::codebase::dependencies::extract::ImportKind;
    use crate::codebase::ts_resolver::{TsConfigDiagnostic, TsConfigDiagnosticKind};

    let pending = shared
        .pending_lazy_facts
        .lock()
        .expect("lazy fact sink is poisoned");
    let mut gaps = Vec::new();
    let files = match direction {
        Direction::Deps => answered.to_vec(),
        Direction::Dependents => shared
            .graph_files
            .indexable()
            .iter()
            .map(PathBuf::as_path)
            .collect(),
    };
    for file in files {
        let Some(facts) = pending
            .as_ref()
            .and_then(|map| map.get(file))
            .or_else(|| shared.facts.as_ref()?.get(file))
        else {
            continue;
        };
        for import in facts.imports.iter().filter(|import| import.computed) {
            let kind = match import.kind {
                ImportKind::Dynamic => EdgeKind::DynamicImport,
                ImportKind::Require => EdgeKind::Require,
                _ => continue,
            };
            if !wants(kind) {
                continue;
            }
            let glob = facts
                .namespaces
                .computed_globs
                .iter()
                .find(|glob| glob.line == import.line && glob.specifier == import.specifier);
            if matches!(direction, Direction::Dependents)
                && !answered.iter().any(|target| {
                    file != *target
                        && match glob {
                            Some(glob) => {
                                crate::codebase::queries::glob_may_load(file, glob, target)
                            }
                            None => {
                                crate::codebase::queries::may_load(file, &import.specifier, target)
                            }
                        }
                })
            {
                continue;
            }
            gaps.push(TsConfigDiagnostic {
                kind: TsConfigDiagnosticKind::ComputedImport,
                config: None,
                file: Some(file.to_owned()),
                line: Some(import.line),
                detail: "This traversal is partial because a module path is computed at runtime"
                    .into(),
                candidates: Vec::new(),
            });
            break;
        }
    }
    gaps
}
