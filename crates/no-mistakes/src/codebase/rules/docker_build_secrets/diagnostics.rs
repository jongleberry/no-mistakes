use super::{Options, RULE_ID};
use crate::codebase::rules::{self, source_access};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::docker_build_secrets::{
    check_dockerfile_tree, check_workflow_yaml, compile_options, ActionScriptRef, CompiledOptions,
};
use no_mistakes_rules_actions::download_integrity::gha_kind;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let compiled = compile_options(&options)?;
        if compiled.is_inactive() {
            continue;
        }
        let explicit_df_globs = rule.options.get("dockerfileGlobs").is_some();
        let app_exclude =
            rules::path_filter::GlobMatcher::new(&rule.exclude, "docker-build-secrets exclude")?;
        let selected = rules::selected_rule_files(root, config, rule, files)?;
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let per_file: Vec<_> = selected
            .par_iter()
            .filter_map(|path| {
                check_path(
                    root,
                    path,
                    sources,
                    policy,
                    explicit_df_globs,
                    &app_exclude,
                    &compiled,
                )
            })
            .collect();
        for mut result in per_file {
            if let Some(message) = &rule.message {
                for item in result.findings.iter_mut().chain(result.advisories.iter_mut()) {
                    item.message.clone_from(message);
                }
            }
            diagnostics.append(result);
        }
    }
    if !defer_suppression {
        rules::suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        rules::suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    rules::sort_findings(&mut diagnostics.findings);
    rules::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

fn check_path(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    policy: Unanalyzable,
    explicit_df_globs: bool,
    app_exclude: &rules::path_filter::GlobMatcher,
    options: &CompiledOptions,
) -> Option<AnalysisDiagnostics> {
    let rel = relative_slash_path(root, path);
    if options.exclude_paths.is_match(rel.as_str()) {
        return None;
    }
    if let Some(action) = action_or_workflow_kind(&rel) {
        let source = match source_access::checked_source(sources, path, root, RULE_ID) {
            Ok(source) => source,
            Err(err) => {
                let mut d = AnalysisDiagnostics::default();
                d.unanalyzable(policy, *err);
                return Some(d);
            }
        };
        return Some(check_workflow_yaml(
            &rel,
            &source,
            action,
            policy,
            options,
            &|script_rel| {
                if options.exclude_paths.is_match(script_rel)
                    || (!app_exclude.is_empty() && app_exclude.is_match(script_rel))
                {
                    ActionScriptRef::Missing
                } else {
                    load_repo_script(root, sources, script_rel)
                }
            },
        ));
    }
    if !options.secret_names.is_empty()
        && (explicit_df_globs || !rel.ends_with(".dockerignore"))
        && options.dockerfile_globs.is_match(rel.as_str())
    {
        let content = match source_access::checked_source(sources, path, root, RULE_ID) {
            Ok(source) => source,
            Err(err) => {
                let mut d = AnalysisDiagnostics::default();
                d.unanalyzable(policy, *err);
                return Some(d);
            }
        };
        let doc = sources.dockerfile_document(path, content);
        return Some(check_dockerfile_tree(
            &rel,
            &doc.source,
            doc.tree.as_ref(),
            doc.unsupported_escape_line,
            policy,
            options,
        ));
    }
    None
}

fn action_or_workflow_kind(rel: &str) -> Option<bool> {
    if let Some(kind) = gha_kind(rel) {
        return Some(kind);
    }
    let is_action_manifest = rel == "action.yml"
        || rel == "action.yaml"
        || rel.ends_with("/action.yml")
        || rel.ends_with("/action.yaml");
    is_action_manifest.then_some(true)
}

fn load_repo_script(root: &Path, sources: &SourceStore, script_rel: &str) -> ActionScriptRef {
    let Ok(repo_path) = RepoPath::parse(script_rel) else {
        return ActionScriptRef::Missing;
    };
    if repo_path.is_root() {
        return ActionScriptRef::Missing;
    }
    let candidate = repo_path.to_os_path(root);
    let Some(validated) = sources
        .validated_regular_path(root, &candidate)
        .filter(|path| sources.workflow_in_root(root, path).unwrap_or(false))
    else {
        return ActionScriptRef::Missing;
    };
    match sources.read_path(&validated) {
        Ok(source) => ActionScriptRef::Found(source.to_string()),
        Err(error) => ActionScriptRef::Unreadable(error.to_string()),
    }
}
