//! Native analysis shares canonical root expansion and reporting with TS. Only a proven
//! repository identity can select a forbidden function, even on a mixed graph.
use super::super::config::UnknownCalls;
use super::super::findings::{application_label, finish, render, target_matches};
use super::super::text::describe_target;
use super::{
    roots, ApplicationCheck, CallerSources, Path, PathBuf, ResolvedCallSite, Result, RuleFinding,
    Traversal, RULE_ID,
};
use no_mistakes_core::codebase::dependencies::graph::CallTraversal;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::ts_source::relative_slash_path;

pub(super) fn check(
    input: &ApplicationCheck<'_>,
    target_roots: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let graph = input.graph;
    let options = input.options;
    let language = super::native_validation::Language::configured(input)?;
    let invocations = super::allowed_invocations(&options.invocations);
    let (mut nodes, files) = roots::expand_with_files(roots::ExpandRequest {
        rule: RULE_ID,
        allow_sourceless: true,
        root: input.root,
        roots: &options.roots,
        exclude_roots: options.exclude_roots.as_ref(),
        graph,
        vitest: None,
        playwright: None,
        graph_files: input.graph_files,
        target_roots,
    })?;
    nodes.retain(|node| node.as_file().is_some_and(|file| language.matches(file)));
    language.validate_roots(input, &files, &nodes)?;
    language.validate_targets(input)?;
    let traversal = match options.traversal {
        Traversal::Direct => CallTraversal::Direct,
        Traversal::Transitive => CallTraversal::Transitive,
        Traversal::File => CallTraversal::File,
    };
    let sources = if traversal == CallTraversal::Transitive {
        graph.call_source_nodes_with_root_mocks(&nodes, options.max_depth)
    } else {
        graph.call_source_nodes(&nodes, traversal, options.max_depth)
    };
    let mut callers = CallerSources::new(&sources);
    let filter = RulePathFilter::new(input.root, input.config, input.application)?;
    let label = application_label(input.config, input.application, input.index);
    let mut findings = Vec::new();
    // Recovery can leave a selected file without a callable node.
    let mut scopes = std::collections::BTreeMap::<&Path, Vec<&str>>::new();
    for file in files.iter().filter(|file| language.matches(file)) {
        scopes.entry(file).or_default();
    }
    for source in &sources {
        if let Some(file) = source.as_file().filter(|file| language.matches(file)) {
            let local = scopes.entry(file).or_default();
            if let Some((_, scope)) = source.as_symbol() {
                local.push(scope);
            }
        }
    }
    for (file, local) in scopes {
        if !filter.is_match(file) {
            continue;
        }
        let gaps = graph.native_syntax_gaps(file);
        for gap in gaps {
            if gap.affects_file_scope
                || gap.enclosing_scope.is_none()
                || local.iter().any(|scope| gap.affects_scope(Some(scope)))
            {
                let target = format!("unknown {} syntax: {}", language.name, gap.message);
                let message = if label.is_empty() {
                    target.clone()
                } else {
                    format!("{target} ({label})")
                };
                findings.push((
                    gap.start_byte as u32,
                    RuleFinding {
                        rule: RULE_ID.to_owned(),
                        file: relative_slash_path(input.root, file),
                        line: gap.start_line as usize,
                        message: input.application.with_message(message),
                        target: Some(target),
                        import: None,
                        causes: Vec::new(),
                        uncovered_lines: Vec::new(),
                    },
                ));
            }
        }
        for site in graph.call_sites_in_file(file) {
            if !invocations.contains(&site.invocation)
                || callers.source(site, |_| true).is_none()
                || gaps
                    .iter()
                    .any(|gap| gap.is_relevant_to(site.caller.as_deref(), site.offset as usize))
            {
                continue;
            }
            if let Some(target) = target_label(input, site) {
                let finding = render(input.root, input.application, &label, site, target);
                findings.push((site.offset, finding));
            }
        }
    }
    Ok(finish(findings))
}

fn target_label(input: &ApplicationCheck<'_>, site: &ResolvedCallSite) -> Option<String> {
    if input.options.csharp {
        if let Some(reason) = input.graph.native_unknown_reason(site) {
            return (input.options.unknown_calls == UnknownCalls::Finding)
                .then(|| format!("unknown call (C# {reason})"));
        }
    } else {
        let reason = if input.options.swift {
            site.swift_unknown_reason()
        } else {
            site.rust_unresolved_reason()
        };
        if let Some(reason) = reason {
            return (input.options.unknown_calls == UnknownCalls::Finding)
                .then(|| format!("unknown call ({reason})"));
        }
    }
    input
        .options
        .targets
        .iter()
        .find(|target| target_matches(input.root, target, site, None))
        .map(describe_target)
}
