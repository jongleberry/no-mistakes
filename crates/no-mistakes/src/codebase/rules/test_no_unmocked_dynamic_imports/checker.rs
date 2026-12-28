use super::runtime::runtime_deps_excluding_mocks;
use super::{ast, remap_resolved_path, runtime_deps};
use crate::codebase::dependencies::graph::{DepGraph, GraphFiles};
use crate::codebase::ts_resolver::ImportResolution;
use dashmap::DashMap;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::checker::{
    DynamicImportKey, DynamicImportOutcome, Evaluation,
};
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct DynamicCheckContext<'a> {
    pub(super) root: &'a Path,
    pub(super) file: &'a Path,
    pub(super) resolver: &'a dyn ImportResolution,
    pub(super) runtime: super::runtime::Runtime<'a>,
    pub(super) graph: &'a DepGraph,
    pub(super) graph_files: Option<&'a GraphFiles>,
    pub(super) file_universe: Option<&'a crate::fx::PathSet>,
    pub(super) mocks: &'a HashSet<PathBuf>,
    pub(super) dependency_cache: &'a DashMap<PathBuf, Arc<Vec<PathBuf>>>,
    pub(super) findings: &'a mut Vec<RuleFinding>,
}

pub(super) fn check_dynamic_import(ctx: &mut DynamicCheckContext<'_>, import: ast::DynamicImport) {
    let outcome = evaluate_dynamic_import(ctx, import);
    ctx.findings.extend(outcome.findings);
}

pub(super) fn evaluate_dynamic_import(
    ctx: &DynamicCheckContext<'_>,
    import: ast::DynamicImport,
) -> DynamicImportOutcome {
    let overlay = ctx
        .runtime
        .map_or_else(|| ctx.graph.test_runtime_overlay(), |r| r.0);
    let direct = import
        .specifier
        .as_deref()
        .and_then(|name| overlay.dynamic_entry(ctx.file, name));
    if let Some(None) = direct {
        if let Some((_, gaps)) = ctx.runtime {
            gaps.insert(ctx.file.to_path_buf());
        }
        return DynamicImportOutcome {
            key: DynamicImportKey {
                offset: import.offset,
                file: ctx.file.to_path_buf(),
                line: import.line,
                specifier: import.specifier,
            },
            covered: false,
            findings: Vec::new(),
        };
    }
    Evaluation {
        root: ctx.root,
        file: ctx.file,
        mocks: ctx.mocks,
        dependency_cache: ctx.dependency_cache,
    }
    .evaluate(
        import,
        |specifier| {
            if let Some(Some(entry)) = direct {
                return Some(entry.to_path_buf());
            }
            ctx.resolver
                .resolve_for_load(specifier, ctx.file, ImportKind::Dynamic)
                .map(|path| remap_resolved_path(ctx.graph_files, path))
        },
        |target| runtime_deps(ctx.graph, ctx.runtime, target, ctx.file_universe),
        |target| {
            runtime_deps_excluding_mocks(
                ctx.graph,
                ctx.runtime,
                target,
                ctx.file_universe,
                ctx.mocks,
            )
        },
    )
}

pub(super) type TimingGaps = Arc<dashmap::DashSet<(PathBuf, usize)>>;

pub(super) struct Coverage {
    certain: HashSet<PathBuf>,
    possible: HashSet<PathBuf>,
}

impl Coverage {
    pub(super) fn intersect(&mut self, other: &Self) {
        self.certain.retain(|path| other.certain.contains(path));
        self.possible.retain(|path| other.possible.contains(path));
    }

    pub(super) fn uncertain_timing(
        certain: &HashSet<PathBuf>,
        possible: &HashSet<PathBuf>,
    ) -> Self {
        Self {
            certain: certain.clone(),
            possible: possible.clone(),
        }
    }

    // Resolve before intersecting. Two uses can be protected by different
    // registrations, even through different aliases of the same dependency.
    pub(super) fn for_uses(
        mocks: &HashSet<PathBuf>,
        possible: &HashSet<PathBuf>,
        offsets: &[Vec<u32>],
        active: impl Fn(&[u32], bool) -> HashSet<PathBuf>,
    ) -> Option<Self> {
        if offsets.is_empty() && mocks == possible {
            return None;
        }
        let common = |base: &HashSet<PathBuf>, maybe| {
            let mut sets = offsets.iter().map(|offset| active(offset, maybe));
            let mut targets = sets.next().unwrap_or_default();
            for set in sets {
                targets.retain(|target| set.contains(target));
            }
            targets.extend(base.iter().cloned());
            targets
        };
        Some(Self {
            certain: common(mocks, false),
            possible: common(possible, true),
        })
    }
}

pub(super) fn evaluate_timing<'a>(
    ctx: &mut DynamicCheckContext<'a>,
    import: ast::DynamicImport,
    coverage: Option<&'a Coverage>,
    gaps: &TimingGaps,
) -> DynamicImportOutcome {
    let Some(coverage) = coverage else {
        return evaluate_dynamic_import(ctx, import);
    };
    ctx.mocks = &coverage.certain;
    if coverage.certain == coverage.possible {
        return evaluate_dynamic_import(ctx, import);
    }
    let mut outcome = evaluate_dynamic_import(ctx, import.clone());
    if !outcome.findings.is_empty() {
        ctx.mocks = &coverage.possible;
        let optimistic = evaluate_dynamic_import(ctx, import);
        if optimistic.findings != outcome.findings {
            gaps.insert((ctx.file.to_path_buf(), outcome.key.line));
            outcome.findings = optimistic.findings;
        }
    }
    outcome
}
