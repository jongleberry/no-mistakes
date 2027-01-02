use super::urls;
use crate::codebase::dependencies::graph::{ImportResolution, TsFactLookup};
use crate::codebase::ts_routes::refs::{PlaywrightFixtureKind, PlaywrightTestOrigin};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::{FxHashMap, FxHashSet};
use dashmap::DashMap;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(super) enum Fixture {
    Verified,
    Unresolved,
    Other,
}

impl Fixture {
    pub(super) fn resolve(self, target: &super::PlaywrightRequestTarget, base: &urls::BaseUrlInfo<'_>, is_custom: bool) -> urls::TargetResolution {
        match self {
            Self::Verified => urls::resolve_target(target, base),
            Self::Unresolved if is_custom => urls::TargetResolution::Silent,
            Self::Unresolved => urls::TargetResolution::Warn,
            Self::Other => urls::TargetResolution::Silent,
        }
    }
}

fn verify_fixture(
    importer: &Path,
    source: &str,
    export_name: &str,
    custom_fixture: Option<&(String, PlaywrightFixtureKind)>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
) -> Fixture {
    let mut visited: FxHashSet<(PathBuf, String)> = FxHashSet::default();
    let mut queue = VecDeque::from([(
        importer.to_path_buf(),
        source.to_string(),
        export_name.to_string(),
    )]);
    let mut result = Fixture::Other;
    while let Some((from, spec, name)) = queue.pop_front() {
        if matches!(spec.as_str(), "@playwright/test" | "playwright/test") {
            if custom_fixture.is_none() && matches!(name.as_str(), "test" | "default") {
                return Fixture::Verified;
            }
            continue;
        }
        let Some(target) = resolver.resolve(&spec, &from) else {
            result = Fixture::Unresolved;
            continue;
        };
        if !visited.insert((target.clone(), name.clone())) {
            continue;
        }
        let Some(module) = facts
            .get_ts_facts(&target)
            .filter(|f| f.parse_error.is_none())
        else {
            result = Fixture::Unresolved;
            continue;
        };
        let mut matched = false;
        for export in module
            .playwright_routes
            .test_exports
            .iter()
            .filter(|e| e.exported == name)
        {
            matched = true;
            if let Some((fixture_name, expected_kind)) = custom_fixture {
                if let Some((_, actual_kind)) = export
                    .fixtures
                    .iter()
                    .find(|(fname, _)| fname == fixture_name)
                {
                    if actual_kind == expected_kind {
                        return Fixture::Verified;
                    }
                    continue;
                }
            }
            match &export.origin {
                PlaywrightTestOrigin::Playwright if custom_fixture.is_none() => {
                    return Fixture::Verified
                }
                PlaywrightTestOrigin::Playwright => {}
                PlaywrightTestOrigin::Imported { source, imported } => {
                    queue.push_back((target.clone(), source.clone(), imported.clone()));
                }
            }
        }
        if !matched {
            if let Some((source, imported)) = module.runtime_reexport(&name) {
                queue.push_back((target.clone(), source.to_string(), imported.to_string()));
                continue;
            }
            for star in &module.playwright_routes.star_reexports {
                queue.push_back((target.clone(), star.clone(), name.clone()));
            }
        }
    }
    result
}

pub(super) type FixtureCacheKey = (
    PathBuf,
    String,
    String,
    Option<(String, PlaywrightFixtureKind)>,
);

pub(super) fn verify_fixture_cached(
    importer: &Path,
    source: &str,
    export_name: &str,
    custom_fixture: Option<&(String, PlaywrightFixtureKind)>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    cache: &DashMap<FixtureCacheKey, Fixture>,
) -> Fixture {
    let key = (
        importer.to_path_buf(),
        source.to_string(),
        export_name.to_string(),
        custom_fixture.cloned(),
    );
    if let Some(hit) = cache.get(&key) {
        return *hit;
    }
    let result = verify_fixture(importer, source, export_name, custom_fixture, facts, resolver);
    cache.insert(key, result);
    result
}

pub(crate) fn load_playwright_projects_for_server(
    root: &Path,
    config: Option<&crate::config::v2::NoMistakesConfig>,
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> super::projects::RequestProjects {
    let snapshot = session.visible_paths(root);
    let visible_paths = snapshot.paths_for(root);
    let sources = snapshot.source_store_for(root);
    let configs = crate::codebase::dependencies::graph::resolve_graph_playwright_configs(
        root,
        config,
        &visible_paths,
    );
    if configs.is_empty() {
        return Default::default();
    }
    super::projects::load_playwright_projects_from_specs(
        root,
        &[(configs.as_slice(), None)],
        tsconfig,
        None,
        &sources,
    )
}

type RequestWarning = (u32, Option<std::sync::Arc<str>>);

pub(crate) fn resolved_playwright_route_refs(
    root: &Path,
    path: &Path,
    file_facts: &TsFileFacts,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    projects: &super::projects::RequestProjects,
) -> (Vec<(String, Option<String>)>, Vec<RequestWarning>) {
    let mut warnings = Vec::new();
    let base = projects.base_urls(root, path);
    let mut cache = FxHashMap::default();
    let mut out = Vec::new();
    for call in &file_facts.playwright_routes.requests {
        let fixture = match &call.origin {
            PlaywrightTestOrigin::Playwright => Fixture::Verified,
            PlaywrightTestOrigin::Imported { source, imported } => *cache
                .entry((source.clone(), imported.clone(), call.custom_fixture.clone()))
                .or_insert_with(|| verify_fixture(path, source, imported, call.custom_fixture.as_ref(), facts, resolver)),
        };
        match fixture.resolve(&call.target, &base, call.custom_fixture.is_some()) {
            urls::TargetResolution::Refs { patterns, warn } => {
                if warn {
                    warnings.push((call.line, base.failure.clone()));
                }
                out.extend(patterns.into_iter().map(|pattern| (pattern, call.method.clone())));
            }
            urls::TargetResolution::Warn => warnings.push((call.line, None)),
            urls::TargetResolution::Silent => {}
        }
    }
    (out, warnings)
}
