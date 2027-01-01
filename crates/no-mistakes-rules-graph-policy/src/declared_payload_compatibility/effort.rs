use super::{
    check_contract, document, low, references, relative_slash_path, BTreeSet,
    DeclaredPayloadCompatibilityOptions, DeclaredPayloadContract, IntoParallelIterator,
    IntoParallelRefIterator, NoMistakesConfig, ParallelIterator, Path, PathBuf, Result,
    RuleFinding, SourceStore, RULE_ID,
};
use no_mistakes_core::config::v2::{schema::RuleDef, Effort};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

/// Evaluate each contract once with its application's independent effort policy.
#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let documents = document::Documents::default();
    let chunks: Result<Vec<_>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let options: DeclaredPayloadCompatibilityOptions = rule.try_rule_options()?;
            let allowed = no_mistakes_core::codebase::rules::path_filter::filter_rule_files(
                root, config, rule, files,
            )?;
            let allowed: BTreeSet<_> = allowed
                .iter()
                .map(|path| relative_slash_path(root, path))
                .collect();
            let policy = config.effective_rule_analysis(rule)?;
            let output = options
                .contracts
                .par_iter()
                .map(|contract| {
                    let mut output = AnalysisDiagnostics::default();
                    let check = if policy.effort == Effort::Low {
                        low::check
                    } else {
                        check_contract
                    };
                    match check(root, contract, &allowed, sources, &documents) {
                        Ok(low::Outcome::Proven) => {}
                        Ok(low::Outcome::Unanalyzable { file, reason }) => {
                            output.unanalyzable(
                                policy.unanalyzable,
                                finding(root, rule, contract, &file, reason, &allowed, sources),
                            );
                        }
                        Err((file, reason)) => output.findings.push(finding(
                            root, rule, contract, &file, reason, &allowed, sources,
                        )),
                    }
                    output
                })
                .reduce(AnalysisDiagnostics::default, |mut output, chunk| {
                    output.append(chunk);
                    output
                });
            Ok(output)
        })
        .collect();
    let mut output = AnalysisDiagnostics::default();
    for chunk in chunks? {
        output.append(chunk);
    }
    if !defer_suppression {
        no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
            root,
            &mut output.findings,
            sources,
        );
        no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
            root,
            &mut output.advisories,
            sources,
        );
    }
    no_mistakes_core::codebase::rules::sort_findings(&mut output.findings);
    no_mistakes_core::codebase::rules::sort_findings(&mut output.advisories);
    Ok(output)
}

fn finding(
    root: &Path,
    rule: &RuleDef,
    contract: &DeclaredPayloadContract,
    file: &str,
    reason: String,
    allowed: &BTreeSet<String>,
    sources: &SourceStore,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        line: references::finding_line(root, file, allowed, sources),
        file: file.to_owned(),
        message: rule.with_message(format!("contract `{}`: {reason}", contract.name)),
        import: None,
        target: Some(contract.name.clone()),
    }
}
