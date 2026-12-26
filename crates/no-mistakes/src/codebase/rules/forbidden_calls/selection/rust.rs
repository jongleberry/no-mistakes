//! Rust shares canonical root expansion and reporting with TS. Only a proven
//! repository identity can select a forbidden function, even on a mixed graph.
use super::super::super::path_filter::RulePathFilter;
use super::super::config::UnknownCalls;
use super::super::findings::{application_label, finish, render, target_matches};
use super::super::text::describe_target;
use super::{
    roots, ApplicationCheck, CallerSources, NodeId, Path, PathBuf, ResolvedCallSite, Result,
    RuleFinding, Traversal, RULE_ID,
};
use crate::codebase::dependencies::graph::CallTraversal;
use crate::codebase::ts_source::relative_slash_path;

pub(super) fn check(
    input: &ApplicationCheck<'_>,
    target_roots: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let graph = input.graph;
    let options = input.options;
    if input.config.tests.rust.packages.is_empty() {
        anyhow::bail!("{RULE_ID}: configure tests.rust.packages to resolve Rust calls");
    }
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
    nodes.retain(|node| node.as_file().is_some_and(is_rust));
    validate_roots(input, &files, &nodes)?;
    validate_targets(input)?;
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
    for file in files.iter().filter(|file| is_rust(file)) {
        scopes.entry(file).or_default();
    }
    for source in &sources {
        if let Some(file) = source.as_file().filter(|file| is_rust(file)) {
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
                let target = format!("unknown Rust syntax: {}", gap.message);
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
            if callers.source(site, |_| true).is_none()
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

fn is_rust(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext == "rs")
}

fn validate_roots(input: &ApplicationCheck<'_>, files: &[PathBuf], nodes: &[NodeId]) -> Result<()> {
    use super::super::config::Root;
    use crate::codebase::ts_resolver::normalize_path;
    let packages = input
        .config
        .tests
        .rust
        .packages
        .iter()
        .map(|package| normalize_path(&crate::config::resolve(input.root, Path::new(package))))
        .collect::<Vec<_>>();
    for file in files.iter().filter(|path| is_rust(path)) {
        if !packages.iter().any(|package| file.starts_with(package)) {
            anyhow::bail!(
                "{RULE_ID}: Rust root `{}` is outside tests.rust.packages",
                relative_slash_path(input.root, file)
            );
        }
    }
    for root in &input.options.roots {
        let Root::Function(selector) = root else {
            continue;
        };
        let function = &selector.function;
        let file = normalize_path(&crate::config::resolve(
            input.root,
            Path::new(&function.file),
        ));
        // Shared expansion omits excluded roots and returns both lists sorted.
        if files.binary_search(&file).is_ok()
            && nodes
                .binary_search(&NodeId::symbol(&file, function.symbol.as_str()))
                .is_err()
        {
            anyhow::bail!("{RULE_ID}: cannot resolve Rust function root `{}#{}`; check its declaration and tests.rust.packages",
                function.file, function.symbol);
        }
    }
    Ok(())
}

fn validate_targets(input: &ApplicationCheck<'_>) -> Result<()> {
    use super::super::config::Target;
    use crate::codebase::dependencies::graph::CallRoot;
    for target in &input.options.targets {
        let Target::Function(selector) = target else {
            continue;
        };
        let function = &selector.function;
        let file = crate::config::resolve(input.root, Path::new(&function.file));
        if !is_rust(&file)
            || input
                .graph
                .expand_call_roots(&[CallRoot::Function {
                    file,
                    symbol: function.symbol.clone(),
                }])
                .is_empty()
        {
            anyhow::bail!("{RULE_ID}: cannot resolve Rust function target `{}#{}`; check its declaration and tests.rust.packages",
                function.file, function.symbol);
        }
    }
    Ok(())
}

fn target_label(input: &ApplicationCheck<'_>, site: &ResolvedCallSite) -> Option<String> {
    if let Some(reason) = site.rust_unresolved_reason() {
        return (input.options.unknown_calls == UnknownCalls::Finding)
            .then(|| format!("unknown call ({reason})"));
    }
    input
        .options
        .targets
        .iter()
        .find(|target| target_matches(input.root, target, site, None))
        .map(describe_target)
}
