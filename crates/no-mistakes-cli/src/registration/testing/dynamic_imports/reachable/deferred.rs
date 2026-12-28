use super::super::checker::{evaluate_timing, DynamicCheckContext};
use super::super::runtime::runtime_deps_excluding_mocks;
use super::super::{runtime_deps, RULE_ID};
use super::{get_or_cache_file, is_under_skipped_dir};
use super::{ReachableContext, ReachableResult};
use anyhow::Result;
use dashmap::DashMap;
use no_mistakes_core::codebase::ts_source::{has_disable_comment, has_disable_file_comment};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn collect(
    ctx: ReachableContext<'_>,
    test_file: &Path,
    mocks: &HashSet<PathBuf>,
    mut delayed: super::Delayed,
    dependency_cache: &DashMap<PathBuf, Arc<Vec<PathBuf>>>,
    defer_suppression: bool,
) -> Result<ReachableResult> {
    let mut traversal = mocks.clone();
    delayed.retain_exclusive(&ctx, test_file);
    traversal.extend(delayed.cuts.iter().cloned());
    reachable::collect(
        &Adapter {
            ctx,
            mocks,
            delayed,
            dependency_cache,
        },
        ReachableResult {
            findings: Vec::new(),
            covered: HashSet::new(),
        },
        test_file,
        &traversal,
        dependency_cache,
        defer_suppression,
    )
}
use super::super::ast;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::reachable;
struct Adapter<'a> {
    ctx: ReachableContext<'a>,
    mocks: &'a HashSet<PathBuf>,
    delayed: super::Delayed,
    dependency_cache: &'a DashMap<PathBuf, Arc<Vec<PathBuf>>>,
}
impl reachable::Host for Adapter<'_> {
    type Report = ReachableResult;
    fn dependencies(&self, file: &Path, mocks: &HashSet<PathBuf>) -> Vec<PathBuf> {
        if mocks.is_empty() {
            runtime_deps(
                self.ctx.graph,
                self.ctx.runtime,
                file.to_path_buf(),
                self.ctx.file_universe,
            )
        } else {
            runtime_deps_excluding_mocks(
                self.ctx.graph,
                self.ctx.runtime,
                file.to_path_buf(),
                self.ctx.file_universe,
                mocks,
            )
        }
    }
    fn selected(&self, file: &Path) -> bool {
        no_mistakes_core::codebase::dependencies::extract::is_indexable(file)
            && !is_under_skipped_dir(&self.ctx, file)
    }
    fn with_imports(
        &self,
        file: &Path,
        visit: impl FnOnce(&str, &[ast::DynamicImport]),
    ) -> Result<()> {
        let ctx = &self.ctx;
        if let Some(shared) = ctx.shared {
            let Some(file_facts) = shared.ts.get(file) else {
                return Ok(());
            };
            if file_facts.parse_error.is_some() {
                return Ok(());
            }
            // A prepared request is authoritative, including incomplete or
            // failed entries. Falling back to disk would violate one-pass
            // ownership and can produce findings from facts outside the
            // request's declared inventory.
            let Some(source) = file_facts.source.as_deref() else {
                return Ok(());
            };
            let Some(facts) = file_facts.dynamic_imports.as_ref() else {
                return Ok(());
            };

            visit(source, &facts.dynamic_imports);
        } else {
            let cached = get_or_cache_file(file, ctx.file_cache)?;
            visit(&cached.source, &cached.facts.dynamic_imports);
        }
        Ok(())
    }
    fn disabled(&self, source: &str, line: Option<u32>) -> bool {
        match line {
            Some(line) => has_disable_comment(source, line, RULE_ID),
            None => has_disable_file_comment(source, RULE_ID),
        }
    }
    fn evaluate(&self, file: &Path, import: ast::DynamicImport, result: &mut Self::Report) {
        let ctx = &self.ctx;
        let loader = self
            .delayed
            .by_loader
            .get(&(file.to_path_buf(), import.offset));
        let unknown = import.deferred && self.delayed.track_loaders && loader.is_none();
        if unknown && super::unused::proven(ctx, file, import.offset) {
            return;
        }
        let mut local_findings = Vec::new();
        let coverage = if import.deferred && !unknown {
            match loader {
                Some(loader) => loader.as_ref(),
                None => self.delayed.common.as_ref(),
            }
        } else {
            self.delayed
                .before
                .get(file)
                .or(self.delayed.eager.as_ref())
        };
        let mut check_context = DynamicCheckContext {
            root: ctx.root,
            file,
            resolver: ctx.resolver,
            runtime: ctx.runtime,
            graph: ctx.graph,
            graph_files: ctx.graph_files,
            file_universe: ctx.file_universe,
            mocks: self.mocks,
            dependency_cache: self.dependency_cache,
            findings: &mut local_findings,
        };
        super::collect_outcome(
            result,
            evaluate_timing(&mut check_context, import, coverage, &self.delayed.gaps),
        );
    }
}

impl super::Delayed {
    // An independent static or transitive path can still run the initializer.
    fn retain_exclusive(&mut self, ctx: &ReachableContext<'_>, test: &Path) {
        use no_mistakes_core::codebase::dependencies::graph::{EdgeKind, NodeId};
        if self.cuts.is_empty() {
            return;
        }
        let edges = ctx.graph.test_runtime_edges(ctx.runtime.map(|r| r.0));
        let reachable = runtime_deps_excluding_mocks(
            ctx.graph,
            ctx.runtime,
            test.to_owned(),
            ctx.file_universe,
            &self.cuts,
        )
        .into_iter()
        .collect::<HashSet<_>>();
        self.cuts.retain(|path| {
            edges
                .reverse_neighbors(&NodeId::file(path))
                .is_some_and(|neighbors| {
                    neighbors.iter().all(|(node, kind)| match node.as_file() {
                        Some(file) if file == test => *kind == EdgeKind::DynamicImport,
                        Some(file) => !reachable.contains(file),
                        None => false,
                    })
                })
        });
    }
}
