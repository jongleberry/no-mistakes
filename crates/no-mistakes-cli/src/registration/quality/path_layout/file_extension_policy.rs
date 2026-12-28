use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    allow_audit::AllowAudit, configured_root, selected_files, sort_by_file, source_store_for_files,
};
use no_mistakes_core::codebase::ts_source::{discover_files, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::file_extension_policy::{
    audited, check_file, escaping_scope_findings, Options, RULE_ID,
};
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    let sources = source_store_for_files(&files);
    check_with_files_and_sources(root, config, &files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    selected_files::run_audited_rule_applications(
        root,
        config,
        all_files,
        sources,
        (RULE_ID, "allowlist"),
        |opts: &Options| opts.allowlist.len(),
        |opts, ctx| {
            let config_file = configured_root::config_file_for_rule(root, config, ctx.rule);
            let mut findings = scan(root, opts, &ctx.files, &config_file, &ctx.audit);
            findings.extend(ctx.audit.finish_files(
                |index| {
                    ctx.scope.exact(&opts.allowlist[index])
                        && RepoPath::parse(&opts.allowlist[index])
                            .is_ok_and(|entry| audited(&entry, &opts.scopes))
                },
                |index| {
                    let file = &opts.allowlist[index];
                    if RepoPath::from_root_or_relative(root, file)
                        .is_ok_and(|path| audited(&path, &opts.scopes))
                    {
                        file.clone()
                    } else {
                        String::new()
                    }
                },
                |index| opts.allowlist[index].clone(),
            ));
            Ok(findings)
        },
    )
}

fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    config_file: &str,
    audit: &AllowAudit,
) -> Vec<RuleFinding> {
    let allowlist = HashSet::new();
    let mut findings = escaping_scope_findings(opts, config_file);
    let file_findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| check_file(path, root, &allowlist, &opts.scopes))
        .filter(|finding| {
            !audit
                .usage
                .suppress(opts.allowlist.iter().map(|entry| entry == &finding.file))
        })
        .collect();
    findings.extend(file_findings);
    sort_by_file(&mut findings);
    findings
}
