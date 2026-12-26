use super::{check_shell_source, check_workflow_yaml, has_shebang, ShellMessageConfig};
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
fn flags_unquoted_characters_and_missing_method_and_keeps_clean_twins_quiet() {
    for (script, expected_target, expected_snippet) in [
        ("gh api repos/org/repo/issues?page=2\n", "gh api", "`?`"),
        ("gh api repos/org/repo/issues*\n", "gh api", "`*`"),
        ("gh api repos/org/repo/issues[0]\n", "gh api", "`[`"),
        (
            "gh api repos/org/repo/issues&per_page=100\n",
            "gh api",
            "`&`",
        ),
        ("gh api repos/org/repo/issues\\\\?page=2\n", "gh api", "`?`"),
        ("gh api \"repos/org/\"repo/issues?page=2\n", "gh api", "`?`"),
        ("gh api -- repos/org/repo/issues?page=2\n", "gh api", "`?`"),
        (
            "env -u FOO GH_HOST=example.com /usr/bin/gh api repos/org/repo/issues?page=2\n",
            "gh api",
            "`?`",
        ),
        (
            "env -- gh api repos/org/repo/issues?page=2\n",
            "gh api",
            "`?`",
        ),
        (
            "GH_HOST=example.com gh api repos/org/repo/issues?page=2\n",
            "gh api",
            "`?`",
        ),
        (
            "command gh api repos/org/repo/issues?page=2\n",
            "gh api",
            "`?`",
        ),
        (
            "exec gh api repos/org/repo/issues?page=2\n",
            "gh api",
            "`?`",
        ),
        (
            "time gh api repos/org/repo/issues?page=2\n",
            "gh api",
            "`?`",
        ),
        (
            "echo $(gh api repos/org/repo/issues?page=2)\n",
            "gh api",
            "`?`",
        ),
        (
            "gh api repos/org/repo/issues?page=2 | jq .\n",
            "gh api",
            "`?`",
        ),
        (
            "gh api repos/org/repo/issues -f page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues -F page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues --field page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues --raw-field=page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues -Fpage=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues -F page=2 -X 123\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues -F page=2 --method=\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api \"repos/${OWNER}/issues\" -F page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api \"\"repos/org/repo/issues -F page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api --header=X-Test:1 repos/org/repo/issues -F page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api \"${OWNER}/issues\" -F page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues --field=\"title=$TITLE\"\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues --raw-field=body=\"$B\"\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues -F\"n=$N\"\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api -X= -F page=2 repos/org/repo/issues\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues -F page=2 -X=\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api -f=a=1 repos/org/repo/issues\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api repos/org/repo/issues -F=n=1\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "gh api \"g${PART}/issues\" -F page=2\n",
            "missingMethod",
            "-X/--method",
        ),
        (
            "env --ignore-environment gh api repos/org/repo/issues?page=2\n",
            "gh api",
            "`?`",
        ),
    ] {
        let diag = check_sh(script);
        assert_eq!(
            diag.findings.len(),
            1,
            "expected 1 finding for {script:?}: {:?}",
            diag.findings
        );
        assert_eq!(
            diag.findings[0].target.as_deref(),
            Some(expected_target),
            "{script:?}"
        );
        assert!(
            diag.findings[0].message.contains(expected_snippet),
            "expected {expected_snippet:?} in {:?}",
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
        "gh api \"$ENDPOINT\"\n",
        "gh api \"$ENDPOINT\" --jq .name\n",
        "gh api \"$ENDPOINT\" --jq=\"$FILTER\"\n",
        "gh api --paginate \"$ENDPOINT\"\n",
        "gh api -X GET \"$ENDPOINT\" -F page=2\n",
        "gh api repos/org/repo/issues --jq=\"$FILTER\"\n",
        "gh api repos/org/repo/issues \"${#args[@]}\"\n",
        "gh api repos/org/repo/issues \"${args[*]}\"\n",
        "gh api -X GET repos/org/repo/issues \"$@\"\n",
        "gh api -X GET repos/org/repo/issues \"${args[@]}\"\n",
        "gh api -X GET repos/org/repo/issues -iF page=2\n",
        "gh api -X GET repos/org/repo/issues -é\n",
        "gh api -X GET repos/org/repo/issues -–paginate\n",
        "gh api \"repos/${OWNER}/issues\"\n",
        "gh api \"$(echo repos/org/repo/issues)\"\n",
        "gh api repos/org/repo/issues &\n",
        "gh api repos/org/repo/issues && echo done\n",
        "gh api -X GET repos/org/repo/issues -F page=2\n",
        "gh api --method=GET repos/org/repo/issues --raw-field=page=2\n",
        "gh api -XGET repos/org/repo/issues -Fpage=2\n",
        "gh api -X=GET -F page=2 repos/org/repo/issues\n",
        "gh api repos/org/repo/issues -X=GET -F page=2\n",
        "gh api -q=.name -t='{{.}}' -H='X-Test: 1' repos/org/repo/issues\n",
        "gh api -H 'Accept: application/json' -H'X-Test: 1' --paginate repos/org/repo/issues\n",
        "gh api --input payload.json -X POST repos/org/repo/issues\n",
        "gh api graphql -f query='query { viewer { login } }'\n",
        "gh api --help\n",
        "gh api\n",
        "gh pr list --search 'is:open?'\n",
        "echo repos/org/repo/issues?page=2\n",
        "curl https://api.example.com/issues?page=2\n",
        "cat <<'EOF'\ngh api repos/org/repo/issues?page=2\ngh api repos/org/repo/issues -F page=2\nEOF\n",
        "echo $(gh api \"repos/org/repo/issues?page=2\")\n",
        "gh api \"repos/org/repo/issues?page=2\" | jq .\n",
    ] {
        let diag = check_sh(clean);
        assert!(diag.findings.is_empty(), "unexpected findings for {clean:?}: {:?}", diag.findings);
        assert!(diag.advisories.is_empty(), "unexpected advisories for {clean:?}: {:?}", diag.advisories);
    }
}

#[test]
fn reports_multiline_continuations_and_unquoted_unanalyzable_paths() {
    let script = "#!/usr/bin/env bash\nset -euo pipefail\ngh api \\\n  -X GET \\\n  repos/org/repo/issues?page=2\n";
    let diag = check_sh(script);
    assert_eq!(diag.findings.len(), 1, "{:?}", diag.findings);
    assert_eq!(diag.findings[0].line, 5);

    for unanalyzable in [
        "gh api $ENDPOINT\n",
        "gh api \"repos/org/repo/issues\"$SUFFIX\n",
        "gh api $(echo repos/org/repo/issues)\n",
        "gh api --mystery repos/org/repo/issues\n",
        "gh api $FLAG repos/org/repo/issues\n",
        "gh api -F page=2\n",
        "gh api repos/org/repo/issues -F page=2 -X \"$METHOD\"\n",
        "gh api repos/org/repo/issues -f a=1 --method=\"$METHOD\"\n",
        "gh api repos/org/repo/issues -f a=1 -X\"$METHOD\"\n",
        "gh api repos/org/repo/issues -f a=1 -X=\"$METHOD\"\n",
        "gh api -X=\"$METHOD\" -f a=1 repos/org/repo/issues\n",
        "gh api \"$ENDPOINT\" -F page=2\n",
        "gh api repos/org/repo/issues \"$@\"\n",
        "gh api repos/org/repo/issues \"${args[@]}\"\n",
        "gh api repos/org/repo/issues -iF page=2\n",
        "gh api repos/org/repo/issues -é\n",
        "gh api repos/org/repo/issues -–paginate\n",
        "gh api 'unterminated\n",
        "gh api repos/${{ github.repository\n",
        "#!/usr/bin/env pwsh\ngh api repos/org/repo/issues?page=2\n",
        "#!/bin/python3\ngh api repos/org/repo/issues?page=2\n",
    ] {
        let diag = check_sh(unanalyzable);
        assert_eq!(
            diag.findings.len(),
            1,
            "expected 1 unanalyzable for {unanalyzable:?}: {:?}",
            diag.findings
        );
        assert_eq!(
            diag.findings[0].target.as_deref(),
            Some("unanalyzable"),
            "{unanalyzable:?}"
        );
    }

    assert!(check_sh("#!/usr/bin/env pwsh\nWrite-Host 'hello'\n")
        .findings
        .is_empty());
    assert!(check_sh("echo 'unterminated\n").findings.is_empty());
    assert!(check_sh("curl $URL\n").findings.is_empty());
    assert!(check_sh("echo ${{ unclosed\n").findings.is_empty());
    assert!(has_shebang("#!/usr/bin/env bash\n"));
    assert!(!has_shebang("echo hi\n"));

    let mixed = check_sh("gh api 'repos/org/'$PART -F page=2\n");
    assert_eq!(mixed.findings.len(), 2, "{:?}", mixed.findings);
    assert_eq!(mixed.findings[0].target.as_deref(), Some("unanalyzable"));
    assert_eq!(mixed.findings[1].target.as_deref(), Some("missingMethod"));

    let pwsh = "#!/usr/bin/env pwsh\nWrite-Host hi\ngh api repos/o/r/issues?page=2\n";
    let pwsh_diag = check_sh(pwsh);
    assert_eq!(pwsh_diag.findings.len(), 1, "{:?}", pwsh_diag.findings);
    assert_eq!(pwsh_diag.findings[0].line, 3);
}

#[test]
fn checks_workflow_shells_defaults_containers_and_composite_actions() {
    let yaml = r#"name: Test
on: push
defaults:
  run:
    shell: bash
jobs:
  linux:
    runs-on: ubuntu-latest
    steps:
      - run: |
          gh api \
            repos/org/repo/issues?page=2
      - run: gh api repos/${{ github.repository }}/issues
      - run: gh api "repos/${{ github.repository }}/issues?page=2"
      - run: gh api "repos/${{ github.repository }}/issues" -F page=2
      - run: gh api "${{ inputs.endpoint }}" -F page=2
      - shell: pwsh
        run: gh api repos/org/repo/issues?page=2
      - shell: pwsh
        run: gh pr list
      - shell: custom-shell
        run: gh api repos/org/repo/issues?page=2
      - run: [echo, hi]
  win:
    runs-on: [self-hosted, windows-2025]
    steps:
      - run: gh api repos/org/repo/issues?page=2
      - shell: bash
        run: gh api repos/org/repo/issues?page=2
  containerized:
    runs-on: { labels: [self-hosted] }
    container: ubuntu:24.04
    steps:
      - run: gh api repos/org/repo/issues?page=2
  dynamic:
    runs-on: ${{ matrix.os }}
    steps:
      - run: gh api repos/org/repo/issues?page=2
"#;
    let diag = check_workflow_yaml(
        ".github/workflows/test.yml",
        yaml,
        false,
        Unanalyzable::Report,
        ShellMessageConfig::default(),
    );
    let summary: Vec<(&str, &str)> = diag
        .findings
        .iter()
        .map(|f| (f.target.as_deref().unwrap_or(""), f.file.as_str()))
        .collect();
    assert!(!summary.is_empty(), "{:#?}", diag.findings);
    assert!(summary.iter().any(|(t, _)| *t == "gh api"));
    assert!(summary.iter().any(|(t, _)| *t == "missingMethod"));
    assert!(summary.iter().any(|(t, _)| *t == "unanalyzable"));

    let bad_yaml = check_workflow_yaml(
        ".github/workflows/bad.yml",
        "jobs: [unterminated\n  run: gh api repos/a/b/issues?page=2\n",
        false,
        Unanalyzable::Report,
        ShellMessageConfig::default(),
    );
    assert_eq!(bad_yaml.findings.len(), 1);
    assert_eq!(bad_yaml.findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(check_workflow_yaml(
        ".github/workflows/empty.yml",
        "[]\n",
        false,
        Unanalyzable::Report,
        ShellMessageConfig::default()
    )
    .findings
    .is_empty());

    let composite = "name: Comp\nruns:\n  using: composite\n  steps:\n    - shell: bash\n      run: gh api repos/a/b/issues?page=2\n    - run: gh api repos/a/b/issues?page=2\n";
    let comp_diag = check_workflow_yaml(
        ".github/actions/comp/action.yml",
        composite,
        true,
        Unanalyzable::Report,
        ShellMessageConfig::default(),
    );
    assert_eq!(comp_diag.findings.len(), 2, "{:#?}", comp_diag.findings);
    assert_eq!(comp_diag.findings[0].target.as_deref(), Some("gh api"));
    assert_eq!(
        comp_diag.findings[1].target.as_deref(),
        Some("unanalyzable")
    );

    let non_composite = "name: Node\nruns:\n  using: node20\n  main: dist/index.js\n";
    assert!(check_workflow_yaml(
        ".github/actions/node/action.yml",
        non_composite,
        true,
        Unanalyzable::Report,
        ShellMessageConfig::default()
    )
    .findings
    .is_empty());
}

#[test]
fn exercises_custom_messages_and_runner_defaults() {
    let msgs = ShellMessageConfig {
        method_message: Some("Custom method guidance."),
        shell_quoting_message: Some("Custom quoting guidance."),
        rule_message: None,
    };
    let d1 = check_shell_source(
        "a.sh",
        "gh api repos/a/b/issues?page=2\n",
        Unanalyzable::Report,
        msgs,
    );
    assert!(d1.findings[0].message.contains("Custom quoting guidance."));
    let d2 = check_shell_source(
        "a.sh",
        "gh api repos/a/b/issues -F page=2\n",
        Unanalyzable::Report,
        msgs,
    );
    assert!(d2.findings[0].message.contains("Custom method guidance."));

    let yaml = "jobs:\n  win:\n    runs-on: windows-latest\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n  dyn:\n    runs-on: ${{ matrix.os }}\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n  nolabel:\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n  mac:\n    runs-on: macos-latest\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n  seq:\n    runs-on: [ubuntu-latest]\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n  grp:\n    runs-on:\n      labels: [ubuntu-latest]\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n  123:\n    runs-on: ubuntu-latest\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n  true:\n    runs-on: ubuntu-latest\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n  nosteps:\n    runs-on: ubuntu-latest\n";
    let diag = check_workflow_yaml(
        ".github/workflows/r.yml",
        yaml,
        false,
        Unanalyzable::Report,
        ShellMessageConfig::default(),
    );
    assert_eq!(diag.findings.len(), 8, "{:#?}", diag.findings);
    let custom = "jobs:\n  arm:\n    runs-on: [self-hosted, arm64]\n    steps:\n      - run: gh api repos/a/b/issues?page=2\n";
    let custom_diag = check_workflow_yaml(
        ".github/workflows/arm.yml",
        custom,
        false,
        Unanalyzable::Report,
        ShellMessageConfig::default(),
    );
    assert_eq!(custom_diag.findings.len(), 1, "{:#?}", custom_diag.findings);
    assert!(
        custom_diag.findings[0]
            .message
            .contains("cannot tell the default shell from `runs-on`; set `shell:` on the step or in `defaults.run`"),
        "{}",
        custom_diag.findings[0].message
    );
}

#[test]
fn words_after_a_redirect_are_arguments_and_targets_are_not() {
    for script in [
        "gh api >out.json repos/x/y?a=1\n",
        "gh api 2>&- repos/x/y?a=1\n",
        "true && ! gh api >out.json repos/x/y?a=1\n",
        "gh api <<EOF >out.json repos/x/y?a=1\nbody\nEOF\n",
    ] {
        assert_eq!(check_sh(script).findings.len(), 1, "{script:?}");
    }
    for script in [
        "gh api repos/x/y >out?.json 2>&1\n",
        "gh api <<<\"$body\" repos/x/y\n",
        "gh api repos/x/y >\"$dir\"/out?.json\n",
    ] {
        assert!(check_sh(script).findings.is_empty(), "{script:?}");
    }
}

#[test]
fn env_option_values_in_shebang_are_not_mistaken_for_interpreter() {
    for (script, target, needle) in [
        (
            "bash\ngh api repos/org/repo/issues?page=2\n",
            "gh api",
            "`?`",
        ),
        (
            "python3\ngh api repos/org/repo/issues?page=2\n",
            "unanalyzable",
            "`python3`",
        ),
    ] {
        let diag = check_sh(&format!("#!/usr/bin/env -S -u FOO {script}"));
        assert_eq!(diag.findings.len(), 1, "{:?}", diag.findings);
        assert_eq!(diag.findings[0].target.as_deref(), Some(target));
        assert!(diag.findings[0].message.contains(needle));
    }
    let clean = check_sh("#!/usr/bin/env -S -u FOO bash\ngh api \"repos/o/r/issues?page=2\"\n");
    assert!(clean.findings.is_empty() && clean.advisories.is_empty());
}
