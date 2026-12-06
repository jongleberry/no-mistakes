use super::super::tests::{assert_needles, assert_silent, config, fixture, rows, source};
use super::{diagnostics_with_files_and_sources, rules};
use crate::codebase::ts_source::discover_files;

fn discovered_rows(root: &str, name: &str) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture(root));
    let cfg = config(name);
    let files = discover_files(&root, &cfg.filesystem.skip_directories);
    let sources = rules::source_store_for_files(&files);
    diagnostics_with_files_and_sources(&root, &cfg, &files, &sources, false)
        .unwrap()
        .findings
}

#[test]
fn policy_fixture_reports_only_the_configured_cache_gaps() {
    let findings = discovered_rows("policy", "policy");
    let platform = "missing platform fragments";
    let digest = "does not prove a digest of `widgets.lock`";
    let restore = "sets restore-keys";
    assert_needles(&findings, "shared.yml", &[platform, digest, restore]);
    assert_needles(
        &findings,
        "matrix.yml",
        &["missing platform fragments `runner.os`, `runner.arch`"],
    );
    assert_needles(
        &findings,
        "os-name.yml",
        &["missing platform fragments `runner.os`."],
    );
    for file in [
        "later-output.yml",
        "wrong-output.yml",
        "no-mention.yml",
        "cross-job.yml",
    ] {
        assert_needles(&findings, file, &[digest]);
    }
    assert_needles(
        &findings,
        "restore-action.yml",
        &[platform, digest, restore],
    );
    assert_needles(&findings, "save-action.yml", &[platform, digest]);
    assert_needles(&findings, "flow.yml", &[platform, digest, restore]);
    assert_needles(&findings, "missing-key.yml", &["has no key", restore]);
    assert_needles(&findings, "sequence-restore.yml", &[restore]);
    assert_needles(&findings, "multiline-path.yml", &[platform, digest]);
    assert_needles(&findings, "alias.yml", &["could not be aligned"]);
    assert_needles(&findings, "aliased-path.yml", &["could not be aligned"]);
    assert_needles(
        &findings,
        "literal-fragment.yml",
        &["missing platform fragments `runner.os`"],
    );
    assert_needles(&findings, "unrelated-output.yml", &[digest]);
    for file in [
        "stale-assign.yml",
        "loose-hash.yml",
        "expand-mixed.yml",
        "mention-output.yml",
        "ampersand-hash.yml",
        "literal-output.yml",
        "split-ampersand.yml",
        "numeric-redirect.yml",
        "suffix-output.yml",
        "glued-suffix.yml",
        "escaped-output.yml",
        "empty-literal.yml",
        "joined-output.yml",
        "quoted-name.yml",
        "composite-plain.yml",
        "composite-missing.yml",
        "composite-unlisted.yml",
    ] {
        assert_needles(&findings, file, &[digest]);
    }
    assert_needles(&findings, "workflows/invalid.yml", &["Invalid YAML"]);
    assert_needles(
        &findings,
        "cache-widgets/action.yml",
        &[platform, digest, restore],
    );
    for file in [
        "hash-files.yml",
        "quoted-hash.yml",
        "spaced-hash.yml",
        "multi-hash.yml",
        "output.yml",
        "other-path.yml",
        "prefix.yml",
        "dot-slash.yml",
        "checkout.yml",
        "suppressed.yml",
        "file-disabled.yml",
        "nested/skip.yml",
        "notes/cache.yml",
        "node-action/action.yml",
        "printf-output.yml",
        "heredoc-output.yml",
        "brace-output.yml",
        "multiline-key.yml",
        "quoted-key.yml",
        "alias-other.yml",
        "aliased-other-path.yml",
        "hash-widgets/action.yml",
        "here-string.yml",
        "shift-output.yml",
        "indirect-output.yml",
        "quoted-output.yml",
        "stderr-merge.yml",
        "both-redirect.yml",
        "tight-redirect.yml",
        "adjacent-redirect.yml",
        "wide-redirect.yml",
        "named-alias.yml",
        "bare-output.yml",
        "empty-expand.yml",
        "quoted-arg.yml",
        "composite-digest.yml",
        "composite-yaml.yml",
        "lock-digest/action.yml",
        "yaml-digest/action.yaml",
        "trim-suffix.yml",
        "expand-quoted.yml",
        "expand-braced.yml",
        "trim-space-class.yml",
        "expand-slice.yml",
        "trim-prefix.yml",
    ] {
        assert_silent(&findings, file);
    }
    assert_scanned_fixtures(&findings);
    assert_eq!(findings.len(), 60, "{findings:?}");
}

fn assert_scanned_fixtures(findings: &[no_mistakes_rule_kernel::finding::RuleFinding]) {
    for (suffix, relative) in [
        ("printf-output.yml", ".github/workflows/printf-output.yml"),
        ("heredoc-output.yml", ".github/workflows/heredoc-output.yml"),
        ("brace-output.yml", ".github/workflows/brace-output.yml"),
        ("multiline-key.yml", ".github/workflows/multiline-key.yml"),
        ("quoted-key.yml", ".github/workflows/quoted-key.yml"),
        ("alias-other.yml", ".github/workflows/alias-other.yml"),
        (
            "hash-widgets/action.yml",
            ".github/actions/hash-widgets/action.yml",
        ),
        ("here-string.yml", ".github/workflows/here-string.yml"),
        ("shift-output.yml", ".github/workflows/shift-output.yml"),
        (
            "indirect-output.yml",
            ".github/workflows/indirect-output.yml",
        ),
        (
            "composite-digest.yml",
            ".github/workflows/composite-digest.yml",
        ),
        ("composite-yaml.yml", ".github/workflows/composite-yaml.yml"),
        (
            "lock-digest/action.yml",
            ".github/actions/lock-digest/action.yml",
        ),
        (
            "yaml-digest/action.yaml",
            ".github/actions/yaml-digest/action.yaml",
        ),
    ] {
        assert_silent(findings, suffix);
        assert!(
            rules::github_actions_workflow_files::gha_kind(relative).is_some(),
            "{relative}"
        );
    }
}

#[test]
fn incomplete_redirect_fixtures_still_prove_the_lockfile() {
    let findings = rows("policy", "policy");
    for (file, needle) in [
        ("trailing-amp.yml", "widgets.lock &"),
        ("trailing-fd.yml", "widgets.lock >&"),
        ("end-amp-redirect.yml", "widgets.lock &>"),
        ("end-fd-dup.yml", "widgets.lock 2>&"),
        ("lone-redirect.yml", "widgets.lock >"),
    ] {
        let relative = format!(".github/workflows/{file}");
        let text = source("policy", &relative);
        assert!(text.contains(needle), "{file}");
        assert_silent(&findings, file);
    }
    let text = source("policy", ".github/workflows/digit-suffix.yml");
    assert!(text.contains(">&1\"widgets.lock\""));
    assert_needles(
        &findings,
        "digit-suffix.yml",
        &["does not prove a digest of `widgets.lock`"],
    );
}

#[test]
fn only_stdout_file_descriptors_prove_workflow_outputs() {
    let findings = rows("policy", "policy");
    for file in [
        "stderr-redirect.yml",
        "stderr-append.yml",
        "fd-three-redirect.yml",
        "fd-three-append.yml",
    ] {
        assert_needles(
            &findings,
            file,
            &["does not prove a digest of `widgets.lock`"],
        );
    }
    assert_silent(&findings, "stdout-append.yml");
}

#[test]
fn group_redirect_fixtures_match_the_suffix() {
    let findings = rows("policy", "policy");
    for file in ["group-output.yml", "subshell-output.yml"] {
        let text = source("policy", &format!(".github/workflows/{file}"));
        assert!(text.contains(">> \"$GITHUB_OUTPUT\""), "{file}");
        assert_silent(&findings, file);
    }
    for file in [
        "group-amp-output.yml",
        "paren-amp-output.yml",
        "group-heredoc-amp.yml",
    ] {
        let text = source("policy", &format!(".github/workflows/{file}"));
        assert!(text.contains(">& \"$GITHUB_OUTPUT\""), "{file}");
        assert_silent(&findings, file);
    }
    for file in [
        "group-plain.yml",
        "group-other-file.yml",
        "group-amp-fd.yml",
        "group-amp-spaced-fd.yml",
        "group-stdout-dup.yml",
        "group-amp-quoted.yml",
    ] {
        let text = source("policy", &format!(".github/workflows/{file}"));
        assert!(text.contains("echo \"digest=$digest\""), "{file}");
        assert_needles(
            &findings,
            file,
            &["does not prove a digest of `widgets.lock`"],
        );
    }
    for file in ["group-pipeline.yml", "group-own-stdout.yml"] {
        assert_needles(
            &findings,
            file,
            &["does not prove a digest of `widgets.lock`"],
        );
    }
}
