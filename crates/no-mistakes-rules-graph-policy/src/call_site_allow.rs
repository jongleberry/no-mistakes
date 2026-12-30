use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::rules::{
    allow_audit::{AllowAudit, CheckedScope},
    path_filter::RulePathFilter,
    RuleFinding,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::effect_policy::Allowance;
use std::path::Path;

pub(crate) fn matches(allow: &Allowance, file: &str, site: &ResolvedCallSite, line: u32) -> bool {
    matches_call(
        allow,
        file,
        &site.source_callee,
        site.caller.as_deref(),
        line,
    )
}

/// Same match for a call that no graph site names.
pub(crate) fn matches_call(
    allow: &Allowance,
    file: &str,
    callee: &str,
    function: Option<&str>,
    line: u32,
) -> bool {
    allow.file == file
        && allow
            .callee
            .as_ref()
            .is_none_or(|allowed| allowed == callee)
        && allow.line.is_none_or(|allowed| allowed == line)
        && allow
            .function
            .as_deref()
            .is_none_or(|name| function == Some(name))
}

pub(crate) fn finish(
    root: &Path,
    facts: &CheckFactMap,
    sources: Option<&SourceStore>,
    filter: &RulePathFilter,
    allow: &[Allowance],
    audit: &AllowAudit,
) -> Vec<RuleFinding> {
    let graph_usable = !facts.graph_file_universe().iter().any(|file| {
        no_mistakes_core::codebase::dependencies::extract::is_indexable(file)
            && facts.get_ts_facts(file).is_none_or(|facts| {
                facts.parse_error.is_some() || facts.operational_error.is_some()
            })
    });
    if !graph_usable && !audit.audits_missing_files() {
        return Vec::new();
    }
    let graph_files =
        no_mistakes_core::codebase::check_facts::PathMembership::new(facts.graph_file_universe());
    let checked = facts
        .files()
        .iter()
        .filter(|file| {
            graph_files.contains(file)
                && filter.is_match(file)
                && facts.get_ts_facts(file).is_some_and(|facts| {
                    facts.parse_error.is_none() && facts.operational_error.is_none()
                })
        })
        .cloned()
        .collect::<Vec<_>>();
    let scope = CheckedScope::new(root, sources, &checked);
    let complete = audit.audits_missing_files()
        && sources.is_some_and(|sources| {
            let primary =
                no_mistakes_core::codebase::check_facts::PathMembership::new(facts.files());
            sources
                .inventory()
                .paths()
                .iter()
                .filter(|file| {
                    no_mistakes_core::codebase::dependencies::extract::is_indexable(file)
                        && audit.missing_scope_includes(file)
                })
                .all(|file| primary.contains(file) && graph_files.contains(file))
        });
    audit.finish_files(
        |index| graph_usable && scope.exact(&allow[index].file),
        |index| {
            if complete {
                allow[index].file.clone()
            } else {
                String::new()
            }
        },
        |index| {
            let entry = &allow[index];
            let mut selector = entry.file.clone();
            if let Some(line) = entry.line {
                selector.push_str(&format!(":{line}"));
            }
            if let Some(callee) = &entry.callee {
                selector.push_str(&format!("#{callee}"));
            }
            if let Some(function) = &entry.function {
                selector.push_str(&format!("@{function}"));
            }
            selector
        },
    )
}

pub(crate) fn filter(
    root: &Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
    sources: Option<&SourceStore>,
) -> anyhow::Result<RulePathFilter> {
    let mut inferred = sources
        .filter(|sources| sources.inventory_is_complete())
        .map(|sources| {
            sources.inferred_roots_for_projects(
                root,
                rule.projects
                    .iter()
                    .filter_map(|name| config.projects.get(name)),
            )
        })
        .unwrap_or_default();
    RulePathFilter::new_with_inferred(root, config, rule, &mut inferred)
}
