//! Each array pattern keeps its own traversal verdict and asset coverage.
use super::super::config::Options;
use super::super::enumerators::uses_glob_cwd;
use super::super::provenance::{classify_scan, scan_origin, Verdict};
use super::{
    call_argument_values, ArgumentValue, AssetPaths, PathOrigin, ResolvedCallSite, TsFileFacts,
};
use no_mistakes_core::codebase::dependencies::graph::KnownCallTargetRef;
use no_mistakes_core::codebase::ts_source::module_facts::arguments::GlobArrayPattern;
use std::borrow::Cow;
use std::ops::ControlFlow;

impl AssetPaths<'_> {
    pub(in super::super) fn scan_origin<'a>(
        &self,
        facts: Option<&'a TsFileFacts>,
        site: &ResolvedCallSite,
        options: &Options,
        fixture_dirs: &[&str],
    ) -> ControlFlow<(), Option<Cow<'a, PathOrigin>>> {
        let Some(origin) = facts.and_then(|ts| scan_origin(ts, site)) else {
            return ControlFlow::Continue(None);
        };
        let patterns = origin.atoms();
        if !uses_glob_cwd(site)
            || patterns
                .iter()
                .all(|pattern| pattern.glob_array_pattern == GlobArrayPattern::None)
        {
            return ControlFlow::Continue(Some(Cow::Borrowed(origin)));
        }
        let exclusions = site.targets().all(|candidate| {
            matches!(
                candidate.target,
                KnownCallTargetRef::ModuleExport {
                    specifier: "fast-glob",
                    ..
                }
            )
        });
        let basename_exclusions = exclusions
            && patterns
                .iter()
                .any(|pattern| pattern.glob_array_pattern == GlobArrayPattern::BasenameExclusion)
            && keeps_basename_prefix(facts, site);
        let assets = &options.runtime_assets;
        if !exclusions && assets.is_empty() {
            return ControlFlow::Continue(Some(Cow::Borrowed(origin)));
        }
        let remaining: Vec<_> = patterns
            .iter()
            .filter(|pattern| {
                if (exclusions && pattern.glob_array_pattern == GlobArrayPattern::Exclusion)
                    || (basename_exclusions
                        && pattern.glob_array_pattern == GlobArrayPattern::BasenameExclusion)
                {
                    return false;
                }
                !matches!(
                    classify_scan(Some(pattern), site, fixture_dirs, self.root),
                    Verdict::Live(_)
                ) || !self.covers(pattern, site, facts, assets)
            })
            .collect();
        if remaining.is_empty() {
            return ControlFlow::Break(());
        }
        let filtered = if remaining.len() == patterns.len() {
            Cow::Borrowed(origin)
        } else {
            Cow::Owned(PathOrigin::alternatives(
                remaining.into_iter().cloned().collect(),
            ))
        };
        ControlFlow::Continue(Some(filtered))
    }
}

fn keeps_basename_prefix(facts: Option<&TsFileFacts>, site: &ResolvedCallSite) -> bool {
    let Some(arguments) = facts.and_then(|ts| call_argument_values(ts, site.offset)) else {
        return false;
    };
    if arguments.spread_from.is_some_and(|index| index <= 1) {
        return false;
    }
    match arguments.values.get(1) {
        None => true,
        Some(ArgumentValue::Object(options)) => matches!(
            options.get("baseNameMatch"),
            None | Some(ArgumentValue::Scalar(serde_json::Value::Bool(false)))
        ),
        _ => false,
    }
}
