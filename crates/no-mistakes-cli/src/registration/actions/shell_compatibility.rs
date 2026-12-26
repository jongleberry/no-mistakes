use anyhow::Result;
use no_mistakes_core::codebase::rules::host as rules;
use no_mistakes_core::codebase::rules::rule_set::ActionsRule;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rules_actions::shell_compatibility::{bash, format_finding, format_message, zsh};
use rayon::prelude::*;
use rules::GlobMatcher;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_actions::shell_compatibility::{
    BASH_EMPTY_ARRAY_NOUNSET, ZSH_READONLY_PARAMETER,
};

fn validate_options(id: &str, options: &Options) -> Result<()> {
    GlobMatcher::new(&options.files, &format!("{id} options.files"))?;
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Options {
    files: Vec<String>,
}

pub(super) const BASH: ActionsRule = ActionsRule {
    validate: |rule, _| validate_options(&rule.rule, &rule.strict_rule_options()?),
    diagnostics: |host, files, defer| {
        diagnostics_for_rule(
            BASH_EMPTY_ARRAY_NOUNSET,
            host.root,
            host.config,
            files,
            host.sources,
            defer,
        )
    },
};

pub(super) const ZSH: ActionsRule = ActionsRule {
    validate: |rule, _| validate_options(&rule.rule, &rule.strict_rule_options()?),
    diagnostics: |host, files, defer| {
        diagnostics_for_rule(
            ZSH_READONLY_PARAMETER,
            host.root,
            host.config,
            files,
            host.sources,
            defer,
        )
    },
};

fn diagnostics_for_rule(
    id: &str,
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let bash = id == BASH_EMPTY_ARRAY_NOUNSET;
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(id) {
        let options: Options = rule.try_rule_options()?;
        let matcher = GlobMatcher::new(&options.files, &format!("{id} options.files"))?;
        if bash && matcher.is_empty() {
            continue;
        }
        let unanalyzable = if bash {
            resolve_unanalyzable(config, rule)?
        } else {
            Unanalyzable::Advise
        };
        let files = rules::selected_rule_files_matching_with_sources(
            root,
            config,
            rule,
            all_files,
            sources,
            |path| {
                matcher.is_match(&relative_slash_path(root, path))
                    || (!bash && likely_shell_file(path))
            },
        )?;
        let ctx = ScanCtx {
            id,
            bash,
            root,
            matcher: &matcher,
            sources,
            rule,
            unanalyzable,
        };
        let chunks: Vec<_> = files.par_iter().map(|path| scan_file(&ctx, path)).collect();
        for chunk in chunks {
            output.append(chunk);
        }
    }
    if !defer_suppression {
        rules::suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        rules::suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    output.findings.dedup();
    sort_findings(&mut output.advisories);
    output.advisories.dedup();
    Ok(output)
}

struct ScanCtx<'a> {
    id: &'a str,
    bash: bool,
    root: &'a Path,
    matcher: &'a GlobMatcher,
    sources: &'a SourceStore,
    rule: &'a no_mistakes_core::config::v2::schema::RuleDef,
    unanalyzable: Unanalyzable,
}

fn scan_file(ctx: &ScanCtx<'_>, path: &Path) -> AnalysisDiagnostics {
    let mut diag = AnalysisDiagnostics::default();
    let file = relative_slash_path(ctx.root, path);
    let selected =
        ctx.bash || ctx.matcher.is_match(&file) || path.extension().is_some_and(|ext| ext == "zsh");
    let src = match ctx.sources.read_source_path(path) {
        Ok(src) => src,
        Err(error) if selected => {
            let mut finding = rules::read_failure(ctx.root, path, ctx.id, &error);
            finding.message = ctx.rule.with_message(finding.message);
            diag.findings.push(finding);
            return diag;
        }
        Err(_) => return diag,
    };
    if !selected && !zsh::has_shebang(&src) {
        return diag;
    }
    if ctx.bash {
        let result = bash::analyze(&src);
        for (target, line) in result.findings {
            let msg = ctx
                .rule
                .with_message(format_message(true, target).to_string());
            diag.findings
                .push(format_finding(ctx.id, &file, line, target, msg));
        }
        for (line, detail) in result.unanalyzable {
            let msg = ctx
                .rule
                .with_message(format!("Cannot prove bash array safety: {detail}"));
            diag.unanalyzable(
                ctx.unanalyzable,
                format_finding(ctx.id, &file, line, "unanalyzable", msg),
            );
        }
    } else {
        for (target, line) in zsh::scan(&src) {
            let msg = ctx
                .rule
                .with_message(format_message(false, target).to_string());
            diag.findings
                .push(format_finding(ctx.id, &file, line, target, msg));
        }
    }
    diag
}

fn likely_shell_file(path: &Path) -> bool {
    path.extension()
        .is_none_or(|ext| matches!(ext.to_str(), Some("sh" | "zsh")))
        || no_mistakes_invocation::platform::fs::is_executable(path)
}

fn resolve_unanalyzable(
    config: &NoMistakesConfig,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
) -> Result<Unanalyzable> {
    let explicit = rule.options.get("unanalyzable").is_some() || config.unanalyzable.is_some();
    if explicit {
        Ok(config.effective_rule_analysis(rule)?.unanalyzable)
    } else {
        Ok(Unanalyzable::Advise)
    }
}
