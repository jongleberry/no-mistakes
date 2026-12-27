use super::super::checker::{check_dynamic_import, evaluate_timing, DynamicCheckContext};
use super::super::{reachable, runtime::resolve_loads, RULE_ID};
use super::PerTestResult;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphFiles};
use crate::codebase::ts_resolver::ScopedImportResolver;
use crate::codebase::ts_source::{has_disable_comment, has_disable_file_comment};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use dashmap::DashMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) mod helper_mocks;

pub(super) struct Request<'a> {
    pub(super) audit: &'a super::receivers::ReceiverAudit,
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) resolver: &'a ScopedImportResolver<'a>,
    pub(super) runtime: super::super::runtime::Runtime<'a>,
    pub(super) graph: &'a DepGraph,
    pub(super) graph_files: &'a GraphFiles,
    pub(super) visible_files: &'a crate::fx::PathSet,
    pub(super) manual_mocks: &'a HashSet<PathBuf>,
    pub(super) setup_files: &'a [PathBuf],
    pub(super) setup_mocks: &'a HashSet<PathBuf>,
    pub(super) shared: &'a CheckFactMap,
    pub(super) dependency_cache: &'a DashMap<PathBuf, Arc<Vec<PathBuf>>>,
    pub(super) defer_suppression: bool,
    pub(super) named_roots: &'a [PathBuf],
}

pub(super) fn analyze(request: Request<'_>, file: PathBuf) -> Result<PerTestResult> {
    let Request {
        audit,
        root,
        config,
        resolver,
        graph,
        runtime,
        graph_files,
        visible_files,
        manual_mocks,
        setup_files,
        setup_mocks,
        shared,
        dependency_cache,
        defer_suppression,
        named_roots,
    } = request;
    let Some(file_facts) = shared.ts.get(&file) else {
        anyhow::bail!("missing shared facts for {}", file.display());
    };
    let Some(source) = file_facts.source.as_deref() else {
        anyhow::bail!("missing source facts for {}", file.display());
    };
    let file_disabled = has_disable_file_comment(source, RULE_ID);
    // A file-disabled parse error cannot yield findings for audit mode, but
    // must not abort unrelated test files.
    if file_disabled && (file_facts.parse_error.is_some() || !defer_suppression) {
        return Ok(PerTestResult::default());
    }
    if let Some(error) = &file_facts.parse_error {
        anyhow::bail!(no_mistakes_ts_facts::syntax_error::located(
            file.display(),
            error
        ));
    }
    let Some(facts) = file_facts.dynamic_imports.as_ref() else {
        anyhow::bail!("missing dynamic import facts for {}", file.display());
    };
    audit.record(shared, &file);
    if !facts.bun.unread.is_empty() {
        return Ok(PerTestResult::default());
    }
    let mut mocks = manual_mocks.clone();
    mocks.extend(setup_mocks.iter().cloned());
    mocks.extend(resolve_loads(
        &facts.mock_specifiers,
        &file,
        resolver,
        graph_files,
        runtime.map_or_else(|| graph.test_runtime_overlay(), |r| r.0),
    ));
    let Some(registrations) = helper_mocks::collect(
        helper_mocks::Request {
            audit,
            test_file: &file,
            graph,
            graph_files,
            visible_files,
            resolver,
            shared,
            excluded: &mocks,
        },
        runtime,
    )?
    else {
        return Ok(PerTestResult::default());
    };
    mocks.extend(registrations);
    let edges = runtime.map_or_else(|| graph.test_runtime_overlay(), |r| r.0);
    let resolve =
        |names: &[String], path: &Path| resolve_loads(names, path, resolver, graph_files, edges);
    let possible = super::bun::possible_preloads(shared, setup_files, &mocks, resolve);
    let coverage = |offsets: &[(u32, u32)]| {
        if facts.bun.registrations.is_empty() && mocks == possible {
            return None;
        }
        let active = |offset, maybe| resolve(&facts.bun.active(offset, maybe), &file);
        super::super::checker::Coverage::for_uses(&mocks, &possible, offsets, active)
    };
    let mut direct_findings = Vec::new();
    for import in &facts.dynamic_imports {
        if !defer_suppression && has_disable_comment(source, import.line as u32, RULE_ID) {
            continue;
        }
        let mut check_context = DynamicCheckContext {
            runtime,
            root,
            file: &file,
            resolver,
            graph,
            graph_files: Some(graph_files),
            file_universe: Some(visible_files),
            mocks: &mocks,
            dependency_cache,
            findings: &mut direct_findings,
        };
        let active = coverage(
            facts
                .bun
                .direct
                .get(&import.offset)
                .map(Vec::as_slice)
                .unwrap_or(&[(import.offset, import.offset)]),
        );
        if active.is_none() {
            check_dynamic_import(&mut check_context, import.clone());
            continue;
        }
        let outcome = evaluate_timing(
            &mut check_context,
            import.clone(),
            active.as_ref(),
            &audit.1,
        );
        check_context.findings.extend(outcome.findings);
    }
    let mut delayed = reachable::Delayed {
        common: coverage(&[(u32::MAX, u32::MAX)]),
        eager: coverage(&[]),
        gaps: audit.1.clone(),
        ..Default::default()
    };
    let mut uses = std::collections::HashMap::<&Path, Vec<(u32, u32)>>::new();
    for (specifier, offsets) in &facts.bun.uses {
        if let Some(loader) = graph.resolved_import_file(&file, specifier) {
            uses.entry(loader).or_default().extend_from_slice(offsets);
        }
    }
    for (loader, offsets) in uses {
        if let Some(active) = coverage(&offsets) {
            delayed.by_loader.insert(loader.to_path_buf(), active);
        }
    }
    let reachable = reachable::collect_with_deferred_suppression(
        reachable::ReachableContext {
            runtime,
            root,
            config,
            resolver,
            graph,
            graph_files: Some(graph_files),
            file_universe: Some(visible_files),
            shared: Some(shared),
            file_cache: None,
            named_roots,
        },
        &file,
        &mocks,
        delayed,
        dependency_cache,
        defer_suppression,
    )?;

    Ok(PerTestResult {
        direct_findings,
        reachable_findings: reachable.findings,
        reachable_suppression_file: file_disabled
            .then(|| crate::codebase::ts_source::relative_slash_path(root, &file)),
        covered_reachable_imports: if file_disabled {
            HashSet::new()
        } else {
            reachable.covered
        },
    })
}
