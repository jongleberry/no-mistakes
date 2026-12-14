//! An owned working directory bounds a glob only when the pattern stays relative.
use super::super::super::parameters::{argument_path, plain_parameter};
use super::super::super::{path_provenance, Owners};
use crate::codebase::dependencies::graph::{ResolvedCallSite, TsFactLookup};
use crate::codebase::rules::call_policy::call_argument_values;
use crate::codebase::rules::test_no_live_repository_scan::enumerators::{
    uses_glob_cwd, uses_node_glob_syntax,
};
use crate::codebase::ts_source::module_facts::arguments::{ArgumentValue, PathAnchor, PathOrigin};

pub(in super::super) struct ForwardedGlob<'a> {
    pub(in super::super) pattern: PathOrigin,
    pub(in super::super) value: &'a ArgumentValue,
    pub(in super::super) paired: Option<&'a ResolvedCallSite>,
}

impl Owners<'_> {
    pub(in super::super) fn linked_argument(
        &self,
        caller: &ResolvedCallSite,
        index: usize,
        member: Option<&str>,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        glob: Option<&ForwardedGlob<'_>>,
    ) -> bool {
        facts
            .get_ts_facts(&caller.file)
            .and_then(path_provenance)
            .and_then(|paths| argument_path(paths, caller.offset, index, member))
            .is_some_and(|path| {
                self.links.escapes_pattern(
                    &caller.file,
                    path,
                    site,
                    facts,
                    glob.map(|g| (&g.pattern, g.value)),
                )
            })
    }

    pub(super) fn glob_owned(
        &self,
        index: usize,
        pattern: &PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
        fixture_dirs: &[&str],
    ) -> bool {
        if !uses_glob_cwd(site)
            || !plain_parameter(pattern)
            || pattern.param_member.is_some()
            || self.closure_unknown(&site.file)
        {
            return false;
        }
        let Some(source) = self.parameter_source(pattern, site) else {
            return false;
        };
        let Some(callers) = self.callers.get(&source).filter(|calls| !calls.is_empty()) else {
            return false;
        };
        if !self.parameter_proven(&source) || self.caller_blocked(&source, facts).is_some() {
            return false;
        }
        let cwd = facts
            .get_ts_facts(&site.file)
            .and_then(path_provenance)
            .and_then(|paths| argument_path(paths, site.offset, 1, Some("cwd")));
        let Some(cwd) = cwd.filter(|cwd| !cwd.inexact_components) else {
            return false;
        };
        let owned_cwd = if cwd.param.is_none() {
            cwd.atoms().iter().all(|root| {
                root.anchor == PathAnchor::Temp
                    && !root.dynamic
                    && !root.inexact_components
                    && root.root_tails.is_empty()
                    && !root.segments.iter().any(|part| part == "..")
            })
        } else {
            plain_parameter(cwd)
                || (!cwd.segments.is_empty()
                    && cwd.known_join_suffix == cwd.segments.len()
                    && cwd.root_tails.is_empty()
                    && facts
                        .get_ts_facts(&site.file)
                        .and_then(path_provenance)
                        .is_some_and(|paths| paths.literal_child_cwds.contains(&site.offset)))
        };
        let same_owner = cwd.param_owner == pattern.param_owner;
        let node_glob = uses_node_glob_syntax(site);
        owned_cwd
            && callers.iter().all(|caller| {
                let value = facts
                    .get_ts_facts(&caller.file)
                    .and_then(|ts| call_argument_values(ts, caller.offset))
                    .and_then(|args| args.values.get(index));
                let Some(value @ ArgumentValue::Scalar(serde_json::Value::String(text))) = value
                else {
                    return false;
                };
                if !bounded_glob_pattern(text, node_glob) {
                    return false;
                }
                let mut pattern = PathOrigin::literal(text);
                if pattern.inexact_components {
                    return false;
                }
                pattern.glob_cwd_len = Some(0);
                let Some(cwd_index) = cwd.param else {
                    return !self.links.escapes_pattern(
                        &site.file,
                        cwd,
                        site,
                        facts,
                        Some((&pattern, value)),
                    );
                };
                pattern.glob_cwd_len = Some(cwd.segments.len());
                pattern.segments.splice(..0, cwd.segments.iter().cloned());
                // A captured cwd is supplied by the outer callable. Only
                // parameters of the same callable share an argument list.
                let glob = ForwardedGlob {
                    pattern,
                    value,
                    paired: same_owner.then_some(*caller),
                };
                self.param_cause(cwd_index, cwd, site, facts, fixture_dirs, Some(&glob))
                    .is_ok()
            })
    }
}

// Glob syntax can turn an apparently relative path into an absolute or climbing path.
fn bounded_glob_pattern(pattern: &str, node_glob: bool) -> bool {
    !pattern.starts_with('/')
        && !pattern.contains(':')
        && if node_glob {
            PathOrigin::is_simple_node_glob(pattern)
        } else {
            PathOrigin::is_simple_glob(pattern)
        }
}
