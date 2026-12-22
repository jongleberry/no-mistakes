use super::{check_shell_source, check_workflow_yaml, ActionScriptRef, ShellMessageConfig};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

fn check_sh(script: &str) -> no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics {
    check_shell_source(
        "scripts/call.sh",
        script,
        Unanalyzable::Report,
        ShellMessageConfig::default(),
    )
}

#[test]
fn flags_unquoted_metacharacters_and_stays_quiet_for_quoted_or_escaped() {
    for (script, expected_char) in [
        ("gh api repos/org/repo/issues?page=2\n", '?'),
        ("gh api repos/org/repo/issues*\n", '*'),
        ("gh api repos/org/repo/issues[0]\n", '['),
        ("gh api repos/org/repo/issues&per_page=100\n", '&'),
        ("gh api repos/org/repo/issues\\\\?page=2\n", '?'),
        ("gh api -X GET repos/org/repo/issues?page=2\n", '?'),
        ("gh api -- repos/org/repo/issues?page=2\n", '?'),
        ("gh api \"repos/org/\"repo/issues?page=2\n", '?'),
        (
            "env GH_HOST=example.com /usr/bin/gh api repos/org/repo/issues?page=2\n",
            '?',
        ),
    ] {
        let diag = check_sh(script);
        assert_eq!(
            diag.findings.len(),
            1,
            "expected 1 finding for {script:?}: {:?}",
            diag.findings
        );
        assert!(
            diag.findings[0]
                .message
                .contains(&format!("`{expected_char}`")),
            "expected `{expected_char}` in {:?}",
            diag.findings[0].message
        );
    }

    for clean in [
        "gh api 'repos/org/repo/issues?page=2'\n",
        "gh api \"repos/org/repo/issues?page=2\"\n",
        "gh api $'repos/org/repo/issues?page=2'\n",
        "gh api repos/org/repo/issues\\?page=2\n",
        "gh api repos/org/repo/issues\\*\n",
        "gh api repos/org/repo/issues\\[0\\]\n",
        "gh api repos/org/repo/issues\\&per_page=100\n",
        "gh api repos/org/repo/issues &\n",
        "gh api repos/org/repo/issues && echo done\n",
        "gh api -X GET repos/org/repo/issues -F page=2\n",
        "gh api --input payload.json -X POST repos/org/repo/issues\n",
        "gh api --help\n",
        "gh pr list --search 'is:open?'\n",
        "echo repos/org/repo/issues?page=2\n",
        "curl https://api.example.com/issues?page=2\n",
    ] {
        let diag = check_sh(clean);
        assert!(
            diag.findings.is_empty(),
            "unexpected findings for {clean:?}: {:?}",
            diag.findings
        );
        assert!(
            diag.advisories.is_empty(),
            "unexpected advisories for {clean:?}: {:?}",
            diag.advisories
        );
    }
}

#[test]
fn reports_multiline_backslash_continuation_on_endpoint_line() {
    let script = "#!/usr/bin/env bash\nset -euo pipefail\ngh api \\\n  -X GET \\\n  repos/org/repo/issues?page=2\n";
    let diag = check_sh(script);
    assert_eq!(diag.findings.len(), 1, "{:?}", diag.findings);
    assert_eq!(diag.findings[0].line, 5);
}

#[test]
fn treats_dynamic_or_unknown_gh_api_shapes_and_syntax_errors_as_unanalyzable() {
    for script in [
        "gh api $ENDPOINT\n",
        "gh api \"repos/org/repo/issues\"$SUFFIX\n",
        "gh api --mystery repos/org/repo/issues\n",
        "gh api $FLAG repos/org/repo/issues\n",
        "gh api 'unterminated\n",
        "#!/usr/bin/env pwsh\ngh api repos/org/repo/issues?page=2\n",
    ] {
        let diag = check_sh(script);
        assert!(
            !diag.findings.is_empty(),
            "expected finding for {script:?}: {:?}",
            diag.findings
        );
    }
    let clean_pwsh = check_sh("#!/usr/bin/env pwsh\nWrite-Host 'hello'\n");
    assert!(clean_pwsh.findings.is_empty());
    let clean_quoted_var = check_sh("gh api \"$ENDPOINT\"\n");
    assert!(clean_quoted_var.findings.is_empty());
    assert!(clean_quoted_var.advisories.is_empty());
    let non_gh_syntax = check_sh("curl $URL\n");
    assert!(non_gh_syntax.findings.is_empty());
}

#[test]
fn checks_workflow_shells_invoked_scripts_and_pwsh_steps() {
    let yaml = r#"name: Test
on: push
jobs:
  linux:
    runs-on: ubuntu-latest
    steps:
      - run: |
          gh api \
            repos/org/repo/issues?page=2
      - working-directory: scripts
        run: ./run-api.sh
      - shell: pwsh
        run: gh api repos/org/repo/issues?page=2
      - shell: pwsh
        run: gh pr list
  win:
    runs-on: windows-latest
    steps:
      - run: gh api repos/org/repo/issues?page=2
      - shell: bash
        run: gh api repos/org/repo/issues?page=2
"#;
    let loader = |path: &str| {
        if path == "scripts/run-api.sh" {
            ActionScriptRef::Found("gh api repos/org/repo/issues?per_page=100\n".to_owned())
        } else {
            ActionScriptRef::Missing
        }
    };
    let diag = check_workflow_yaml(
        ".github/workflows/test.yml",
        yaml,
        false,
        Unanalyzable::Report,
        ShellMessageConfig::default(),
        &loader,
    );
    let summary: Vec<(&str, usize, &str)> = diag
        .findings
        .iter()
        .map(|f| (f.file.as_str(), f.line, f.target.as_deref().unwrap_or("")))
        .collect();
    assert_eq!(
        summary,
        vec![
            (".github/workflows/test.yml", 9, "gh api"),
            ("scripts/run-api.sh", 1, "gh api"),
            (".github/workflows/test.yml", 13, "unanalyzable"),
            (".github/workflows/test.yml", 19, "unanalyzable"),
            (".github/workflows/test.yml", 21, "gh api"),
        ],
        "{:#?}",
        diag.findings
    );
}
