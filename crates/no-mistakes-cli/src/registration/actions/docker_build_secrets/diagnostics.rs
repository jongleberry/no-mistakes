use super::{Options, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::rules::host as rules;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rules_actions::docker_build_secrets::{
    check_dockerfile_document, check_workflow_yaml, compile_options, ActionScriptRef,
    CompiledOptions,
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
        let app_exclude = rules::GlobMatcher::new(&rule.exclude, "docker-build-secrets exclude")?;
        let selected = rules::selected_rule_files(root, config, rule, files)?;
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let ctx = YamlCtx {
            root,
            sources,
            policy,
            explicit_df_globs,
            app_exclude: &app_exclude,
            options: &compiled,
        };
        let per_file: Vec<_> = selected
            .par_iter()
            .filter_map(|path| check_path(&ctx, path))
            .collect();
        for mut result in per_file {
            if let Some(message) = &rule.message {
                for item in result
                    .findings
                    .iter_mut()
                    .chain(result.advisories.iter_mut())
                {
                    item.message = with_message(Some(message), std::mem::take(&mut item.message));
                }
            }
            diagnostics.append(result);
        }
    }
    if !defer_suppression {
        rules::suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        rules::suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    sort_findings(&mut diagnostics.findings);
    sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

fn check_path(ctx: &YamlCtx<'_>, path: &Path) -> Option<AnalysisDiagnostics> {
    let rel = relative_slash_path(ctx.root, path);
    if ctx.options.exclude_paths.is_match(rel.as_str()) {
        return None;
    }
    if let Some(action) = gha_kind(&rel) {
        return Some(match read_checked(ctx, path) {
            Ok(source) => check_yaml_file(ctx, &rel, &source, action),
            Err(diag) => diag,
        });
    }
    if is_custom_action_manifest(&rel) {
        let source = rules::checked_source(ctx.sources, path, ctx.root, RULE_ID).ok()?;
        return has_action_runs_using(&source).then(|| check_yaml_file(ctx, &rel, &source, true));
    }
    if !ctx.options.secret_names.is_empty()
        && (ctx.explicit_df_globs || !rel.ends_with(".dockerignore"))
        && ctx.options.dockerfile_globs.is_match(rel.as_str())
    {
        return Some(match read_checked(ctx, path) {
            Ok(content) => {
                let doc = ctx.sources.dockerfile_document(path, content);
                check_dockerfile_document(&rel, &doc, ctx.policy, ctx.options)
            }
            Err(diag) => diag,
        });
    }
    None
}

fn read_checked(
    ctx: &YamlCtx<'_>,
    path: &Path,
) -> Result<std::sync::Arc<str>, AnalysisDiagnostics> {
    rules::checked_source(ctx.sources, path, ctx.root, RULE_ID).map_err(|err| {
        let mut d = AnalysisDiagnostics::default();
        d.unanalyzable(ctx.policy, *err);
        d
    })
}

struct YamlCtx<'a> {
    root: &'a Path,
    sources: &'a SourceStore,
    policy: Unanalyzable,
    explicit_df_globs: bool,
    app_exclude: &'a rules::GlobMatcher,
    options: &'a CompiledOptions,
}

fn check_yaml_file(
    ctx: &YamlCtx<'_>,
    rel: &str,
    source: &str,
    action: bool,
) -> AnalysisDiagnostics {
    check_workflow_yaml(
        rel,
        source,
        action,
        ctx.policy,
        ctx.options,
        &|script_rel| {
            if ctx.options.exclude_paths.is_match(script_rel)
                || (!ctx.app_exclude.is_empty() && ctx.app_exclude.is_match(script_rel))
            {
                ActionScriptRef::Missing
            } else {
                load_repo_script(ctx.root, ctx.sources, script_rel)
            }
        },
    )
}

fn is_custom_action_manifest(rel: &str) -> bool {
    rel == "action.yml"
        || rel == "action.yaml"
        || rel.ends_with("/action.yml")
        || rel.ends_with("/action.yaml")
}

fn has_action_runs_using(source: &str) -> bool {
    serde_yaml::from_str::<serde_yaml::Value>(source)
        .ok()
        .and_then(|val| {
            val.as_mapping()?
                .get("runs")?
                .as_mapping()?
                .get("using")?
                .as_str()
                .map(|_| true)
        })
        .is_some()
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
