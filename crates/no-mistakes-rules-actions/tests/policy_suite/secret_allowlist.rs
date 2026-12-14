use crate::common::{
    load_rule_config, rel_slash, rule_fixture_root, sort_findings, suppress_findings, walk_files,
};
use crate::gha_kind;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::secret_allowlist::{
    check_source, compile_options, LocalAction, Options, RULE_ID,
};
use std::path::Path;

fn load_local_action(root: &Path, uses: &str) -> LocalAction {
    let trimmed = uses.trim().trim_matches(['"', '\'']);
    let Some(stripped) = trimmed.strip_prefix("./") else {
        return LocalAction::Missing;
    };
    let dir = stripped.trim_matches('/');
    let dir_repo = if dir.is_empty() {
        None
    } else if let Ok(repo) = RepoPath::parse(dir) {
        Some(repo)
    } else {
        return LocalAction::Unresolved {
            error: format!("invalid local action path `{trimmed}`"),
        };
    };
    for name in ["action.yml", "action.yaml", "Dockerfile"] {
        if let Ok(action_repo) = dir_repo
            .as_ref()
            .map_or_else(|| RepoPath::parse(name), |repo| repo.join(name))
        {
            let candidate = action_repo.to_os_path(root);
            let rel = action_repo.into_string();
            if !candidate.is_file() {
                continue;
            }
            if name == "Dockerfile" {
                return LocalAction::Missing;
            }
            match std::fs::read_to_string(&candidate) {
                Ok(source) => return LocalAction::Found { rel, source },
                Err(error) => {
                    return LocalAction::Unreadable {
                        rel,
                        error: error.to_string(),
                    };
                }
            }
        }
    }
    LocalAction::Unresolved {
        error: format!("missing local action manifest for `{trimmed}`"),
    }
}

fn run_fixture(scenario: &str, suppress: bool) -> AnalysisDiagnostics {
    let root = rule_fixture_root(RULE_ID).join(scenario);
    let (opts, _, policy): (Options, _, _) =
        load_rule_config(&root.join(".no-mistakes.yml"), RULE_ID);
    let compiled = compile_options(&opts).unwrap();
    let mut out = AnalysisDiagnostics::default();
    if compiled.is_empty() {
        return out;
    }
    for path in walk_files(&root) {
        let rel = rel_slash(&root, &path);
        if gha_kind(&rel) != Some(false) || !compiled.governs_workflow(&rel) {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        out.append(check_source(&rel, &source, policy, &compiled, &|uses| {
            load_local_action(&root, uses)
        }));
    }
    if suppress {
        suppress_findings(&root, &mut out.findings);
        suppress_findings(&root, &mut out.advisories);
    }
    sort_findings(&mut out.findings);
    sort_findings(&mut out.advisories);
    out
}

#[test]
fn enforces_workflow_and_job_allowlists_and_composite_actions() {
    let findings = run_fixture("fail", false).findings;
    assert_eq!(findings.len(), 8, "{findings:?}");
    assert!(findings.iter().all(|f| f.rule == RULE_ID));
    assert!(!findings.iter().any(|f| f.file.ends_with("unlisted.yml")));
    assert!(!findings.iter().any(|f| f.message.contains("GITHUB_TOKEN")));
}

#[test]
fn clean_workflows_report_nothing() {
    assert!(run_fixture("pass", true).findings.is_empty());
}

#[test]
fn root_trailing_slash_missing_actions_and_folded_suppression() {
    let out = run_fixture("edges", true);
    assert!(
        out.findings
            .iter()
            .any(|f| f.file == "action.yml" && f.message.contains("ROOT_ACTION_SECRET")),
        "findings: {:?}, advisories: {:?}",
        out.findings,
        out.advisories
    );
    assert!(out.findings.iter().any(|f| {
        f.file == ".github/actions/helper/action.yml" && f.message.contains("TRAILING_SLASH_SECRET")
    }));
    assert!(!out
        .findings
        .iter()
        .any(|f| f.message.contains("FOLDED_SUPPRESSED")));
    let folded = out
        .findings
        .iter()
        .find(|f| f.message.contains("FOLDED_REPORTED"))
        .expect("second folded reference should remain reported");
    assert_eq!(folded.line, 16);
    assert_eq!(out.advisories.len(), 2, "{:?}", out.advisories);
    assert!(out
        .advisories
        .iter()
        .all(|a| a.file == ".github/workflows/local-actions.yml"));
}
