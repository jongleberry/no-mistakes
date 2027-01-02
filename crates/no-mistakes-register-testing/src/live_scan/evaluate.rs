use super::{
    assets, enumerators, findings, node_loaders, owned, provenance, reachable, requires,
    subprocess, Options,
};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::ts_source::module_facts::arguments::PathAnchor;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use no_mistakes_core::perf_trace::trace;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use provenance::Verdict;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

pub(super) struct Evaluation<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub application: &'a RuleDef,
    pub options: &'a Options,
    pub graph: &'a DepGraph,
    pub scope: &'a reachable::Scope,
    pub active: &'a super::sources::Active<'a>,
    pub facts: &'a dyn TsFactLookup,
    pub graph_files: &'a [PathBuf],
    pub resolution: &'a owned::Resolution<'a>,
    pub setups: &'a owned::setups::ConfiguredSetups,
    pub fixture_dirs: &'a [&'a str],
    pub policy: Unanalyzable,
}

pub(super) struct EvalState<'a, 'b, 'p, 'g> {
    pub analyzers: &'a subprocess::Gate<'b>,
    pub asset_paths: &'a assets::AssetPaths<'p>,
    pub sites: &'a mut requires::Sites,
    pub owners: &'a OnceCell<owned::Owners<'g>>,
    pub callers: &'a mut findings::CallerFindings,
    pub diagnostics: &'a mut AnalysisDiagnostics,
}

pub(super) fn evaluate_sites<'a, 'g>(
    ctx: &Evaluation<'g>,
    selected: impl Iterator<Item = &'a ResolvedCallSite>,
    state: &mut EvalState<'_, '_, '_, 'g>,
) {
    let EvalState {
        analyzers,
        asset_paths,
        sites,
        owners,
        callers,
        diagnostics,
    } = state;
    let (asset_paths, sites, callers, diagnostics) = (
        *asset_paths,
        &mut **sites,
        &mut **callers,
        &mut **diagnostics,
    );
    trace("test-no-live-repository-scan.evaluate", || {
        for site in selected {
            analyzers.note(diagnostics, site, ctx.policy);
            let loads = node_loaders::findings(
                ctx.root,
                ctx.application,
                site,
                ctx.facts,
                &ctx.options.enumerators,
            );
            findings::unresolved_findings(diagnostics, ctx.options.unresolved_root).extend(loads);
            let scan = enumerators::scan_of(site, &ctx.options.enumerators);
            sites.visit(site, &ctx.options.enumerators, scan);
            let Some(scan) = scan else {
                continue;
            };
            let ts = ctx.facts.get_ts_facts(&site.file);
            if ts
                .and_then(owned::path_provenance)
                .and_then(|provenance| provenance.pass_through.get(&site.offset))
                .is_some_and(|spied| enumerators::spied_enumerator(spied, &ctx.options.enumerators))
            {
                continue;
            }
            let std::ops::ControlFlow::Continue(origin) =
                asset_paths.scan_origin(ts, site, ctx.options, ctx.fixture_dirs)
            else {
                continue;
            };
            let origin = origin.as_deref();
            let (verdict, check_ownership) =
                ctx.scope
                    .verdict(scan, origin, site, ctx.fixture_dirs, ctx.root, ctx.facts);
            let ownership = ((matches!(verdict, Verdict::Unresolved(_))
                || origin.is_some_and(|origin| {
                    origin.anchor == PathAnchor::SharedTemp && origin.environment().is_some()
                }))
                && check_ownership
                && provenance::ownership_glob_safe(origin, site, ctx.root, ts))
            .then_some(origin)
            .flatten()
            .map(|origin| {
                owners
                    .get_or_init(|| {
                        trace("test-no-live-repository-scan.ownership-index", || {
                            owned::Owners::new(
                                ctx.graph,
                                ctx.scope,
                                ctx.facts,
                                ctx.graph_files,
                                ctx.resolution,
                                ctx.setups.clone(),
                                owned::Environment {
                                    active: ctx.active,
                                    root: ctx.root,
                                    config: ctx.config,
                                    fixture_dirs: ctx
                                        .fixture_dirs
                                        .iter()
                                        .map(|d| (*d).to_owned())
                                        .collect(),
                                },
                            )
                        })
                    })
                    .ownership(origin, site, ctx.facts, ctx.fixture_dirs)
            });
            let owned = matches!(ownership.as_ref(), Some(owned::Ownership::Yes));
            match verdict {
                Verdict::Allowed => {}
                _ if owned => {}
                Verdict::Live(why) => {
                    if !origin.is_some_and(|origin| {
                        asset_paths.covers(origin, site, ts, &ctx.options.runtime_assets)
                    }) {
                        diagnostics.findings.push(findings::live(
                            ctx.root,
                            ctx.application,
                            site,
                            why,
                            origin,
                        ));
                    }
                }
                Verdict::Unresolved(why) => {
                    let finding = match ownership {
                        Some(owned::Ownership::Parameter(cause)) => {
                            callers.record(ctx.root, ctx.application, site, &cause);
                            continue;
                        }
                        Some(owned::Ownership::Environment(cause)) => {
                            findings::environment(ctx.root, ctx.application, site, &cause)
                        }
                        _ if origin.is_none() && scan == enumerators::Scan::Resolved
                            && ts.is_some_and(requires::commonjs_exports) => findings::unresolved(
                                ctx.root, ctx.application, site,
                                "CommonJS exports prevent path analysis (move the scan into a module with named ES exports)",
                                ts,
                            ),
                        _ => findings::unresolved(ctx.root, ctx.application, site, why, ts),
                    };
                    findings::unresolved_findings(diagnostics, ctx.options.unresolved_root)
                        .push(finding);
                }
            }
        }
    });
}
