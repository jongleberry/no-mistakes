use super::{ResolvedCallSite, KnownCallTargetRef, KnownCallTarget, ResolvedCallCandidate, ResolvedCallTarget, ResolvedCallAlternatives};

/// Retain authored branch metadata and every known candidate. Escaped uncertainty
/// adds no synthetic legacy branch, whose all-branches selector policy differs.
pub(super) fn widen(interner: &crate::codebase::analysis_session::PathInterner, site: &mut ResolvedCallSite) {
    let known = site
        .targets()
        .map(|candidate| {
            let target = match candidate.target {
                KnownCallTargetRef::Global { name } => {
                    KnownCallTarget::Global { name: interner.intern_str(name) }
                }
                KnownCallTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    repository_target,
                    callable_id,
                } => KnownCallTarget::ModuleExport {
                    specifier: interner.intern_str(specifier),
                    export_path: interner.intern_str(export_path),
                    callable_id,
                    repository_target: repository_target.map(|(path, name)| {
                        Box::new((interner.intern_path(path), interner.intern_str(name)))
                    }),
                },
                KnownCallTargetRef::RepositoryFunction { file, scope } => {
                    KnownCallTarget::RepositoryFunction {
                        file: interner.intern_path(file),
                        scope: interner.intern_str(scope),
                    }
                }
            };
            ResolvedCallCandidate {
                target,
                node: candidate.node.cloned(),
            }
        })
        .collect::<Vec<_>>();
    site.target = if known.is_empty() {
        ResolvedCallTarget::Unknown
    } else {
        ResolvedCallTarget::Alternatives(std::sync::Arc::new(ResolvedCallAlternatives::new(
            known, true,
        )))
    };
    site.target_node = None;
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "possible_targets_tests.rs"]
mod tests;
