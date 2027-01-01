use super::config::{Options, Target, UnknownArguments, UnknownCalls};
use super::text::{describe_target, next_step};
use super::RULE_ID;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ResolvedCallSite};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

mod matching;
mod occurrences;
pub(in crate::forbidden_calls) use matching::target_matches;
pub(in crate::forbidden_calls) use occurrences::finish;

pub(super) fn application_label(
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    application: &RuleDef,
    index: usize,
) -> String {
    let numbered = config
        .rules
        .iter()
        .filter(|r| r.enabled && r.rule == RULE_ID && config.rule_has_effective_target(r))
        .count()
        > 1;
    let index = numbered.then(|| application.resolved_application_index.unwrap_or(index + 1));
    match (index, application.name.as_deref()) {
        (Some(index), Some(name)) => format!("{name}, application #{index}"),
        (Some(index), None) => format!("application #{index}"),
        (None, Some(name)) => name.to_string(),
        (None, None) => String::new(),
    }
}

pub(super) fn finding_for_site_with_arguments(
    root: &Path,
    application: &RuleDef,
    application_label: &str,
    options: &Options,
    site: &ResolvedCallSite,
    arguments: Option<
        &no_mistakes_core::codebase::ts_source::module_facts::arguments::ArgumentValues,
    >,
    graph: Option<&DepGraph>,
) -> Option<RuleFinding> {
    let target = target_label(
        root,
        site,
        &options.targets,
        &options.unknown_calls,
        &options.unknown_arguments,
        arguments,
        graph,
    )?;
    Some(render(root, application, application_label, site, target))
}

pub(super) fn render(
    root: &Path,
    application: &RuleDef,
    application_label: &str,
    site: &ResolvedCallSite,
    target: String,
) -> RuleFinding {
    let fix = next_step(&target);
    let qualifier = if application_label.is_empty() {
        String::new()
    } else {
        format!(" ({application_label})")
    };
    let detail = format!("forbidden call{qualifier}: {target}{fix}");
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, &site.file),
        line: site.line as usize,
        message: application.with_message(detail),
        import: Some(site.source_callee.to_string()),
        target: Some(target),
    }
}
fn target_label(
    root: &Path,
    site: &ResolvedCallSite,
    targets: &[Target],
    unknown_calls: &UnknownCalls,
    unknown_arguments: &UnknownArguments,
    arguments: Option<
        &no_mistakes_core::codebase::ts_source::module_facts::arguments::ArgumentValues,
    >,
    graph: Option<&DepGraph>,
) -> Option<String> {
    // A later certain match beats an unknown one, which `unanalyzable` may drop.
    let mut unknown = None;
    for target in targets {
        if !target_matches(root, target, site, graph) {
            continue;
        }
        let Some(conditions) = target.arguments() else {
            return Some(describe_target(target));
        };
        match super::arguments::matches(conditions, arguments) {
            super::arguments::Match::Yes => return Some(describe_target(target)),
            super::arguments::Match::Unknown if unknown_arguments == &UnknownArguments::Finding => {
                unknown.get_or_insert(target);
            }
            _ => {}
        }
    }
    if let Some(target) = unknown {
        return Some(format!("unknown arguments for {}", describe_target(target)));
    }
    ((site.has_unknown_target()
        || graph.is_some_and(|g| {
            g.opaque_external_member_call(site) || matching::unresolved_import(g, site, targets)
        }))
        && unknown_calls == &UnknownCalls::Finding)
        .then(|| "unknown call".to_string())
}
