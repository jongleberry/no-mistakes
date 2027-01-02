use crate::codebase::analysis_session::PathInterner;
use super::{ResolvedCallSite, ResolvedCallTarget, KnownCallTargetRef, KnownCallTarget, ResolvedCallCandidate, ResolvedCallAlternatives};

// Preserve #2071's branch metadata while sharing its callable nodes with the
// existing occurrence edge-replacement projection (not a second graph).
pub(super) fn target(interner: &PathInterner, sites: &[ResolvedCallSite]) -> ResolvedCallTarget {
    combine(interner, sites)
}

impl ResolvedCallSite {
    /// Keep one occurrence and all its canonical targets across compilations.
    pub(crate) fn merge_compilation(&mut self, interner: &PathInterner, other: &Self) {
        self.target = combine(interner, [&*self, other]);
        self.target_node = None;
    }
}

fn combine<'a>(interner: &PathInterner, sites: impl IntoIterator<Item = &'a ResolvedCallSite>) -> ResolvedCallTarget {
    let mut known = Vec::new();
    let mut unknown = false;
    for site in sites {
        unknown |= site.has_unknown_target();
        for candidate in site.targets() {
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
                    repository_target: repository_target.map(|(file, scope)| {
                        Box::new((interner.intern_path(file), interner.intern_str(scope)))
                    }),
                    callable_id,
                },
                KnownCallTargetRef::RepositoryFunction { file, scope } => {
                    KnownCallTarget::RepositoryFunction {
                        file: interner.intern_path(file),
                        scope: interner.intern_str(scope),
                    }
                }
            };
            known.push(ResolvedCallCandidate {
                target,
                node: candidate.node.cloned(),
            });
        }
    }
    if known.is_empty() {
        return ResolvedCallTarget::Unknown;
    }
    ResolvedCallTarget::Alternatives(std::sync::Arc::new(ResolvedCallAlternatives::new(
        known, unknown,
    )))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "choice_targets_tests.rs"]
mod tests;
