use crate::common::{
    load_rule_config, rel_slash, rule_dir, rule_fixture_root, sort_findings, suppress_findings,
    walk_files,
};
use crate::gha_kind;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::cache_key_policy::{
    evaluate, local_action_dir, options::Options, RULE_ID,
};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    rule_fixture_root(RULE_ID).join(name)
}

fn source(root: &str, relative: &str) -> String {
    std::fs::read_to_string(fixture(root).join(relative)).unwrap()
}

fn read_local_action(root: &Path, uses: &str) -> Option<String> {
    let rel = local_action_dir(uses)?;
    let action_dir = root.join(rel);
    for name in ["action.yml", "action.yaml"] {
        if let Ok(text) = std::fs::read_to_string(action_dir.join(name)) {
            return Some(text);
        }
    }
    None
}

fn rows(root_name: &str, config_name: &str) -> Vec<RuleFinding> {
    let root = fixture(root_name);
    let config_path = rule_dir(RULE_ID).join(format!("configs/{config_name}.yml"));
    let (opts, message, policy): (Options, _, _) = load_rule_config(&config_path, RULE_ID);
    let message = message
        .as_deref()
        .map(str::trim)
        .filter(|msg| !msg.is_empty());
    let mut findings = Vec::new();
    for path in walk_files(&root) {
        let rel = rel_slash(&root, &path);
        let Some(action) = gha_kind(&rel) else {
            continue;
        };
        let text = std::fs::read_to_string(&path).unwrap();
        let audit = no_mistakes_rule_kernel::allow_usage::AuditContext::new(policy, message, None);
        let batch = evaluate(
            &rel,
            &text,
            action,
            &opts,
            &|uses| read_local_action(&root, uses),
            audit,
        );
        findings.extend(batch.diagnostics.findings);
    }
    suppress_findings(&root, &mut findings);
    sort_findings(&mut findings);
    findings
}

fn match_file(file: &str, suffix: &str) -> bool {
    if suffix.contains('/') {
        file.ends_with(suffix)
    } else {
        file.rsplit('/').next() == Some(suffix)
    }
}

fn file_rows<'a>(findings: &'a [RuleFinding], suffix: &str) -> Vec<&'a RuleFinding> {
    findings
        .iter()
        .filter(|finding| match_file(&finding.file, suffix))
        .collect()
}

fn assert_needles(findings: &[RuleFinding], suffix: &str, needles: &[&str]) {
    let matched = file_rows(findings, suffix);
    assert_eq!(matched.len(), needles.len(), "{suffix}: {matched:?}");
    for needle in needles {
        assert!(
            matched
                .iter()
                .any(|finding| finding.message.contains(needle)),
            "{suffix} missing {needle}: {matched:?}"
        );
    }
}

fn assert_silent(findings: &[RuleFinding], suffix: &str) {
    let matched = file_rows(findings, suffix);
    assert!(matched.is_empty(), "{suffix}: {matched:?}");
}

#[test]
fn policy_fixture_reports_only_the_configured_cache_gaps() {
    let findings = rows("policy", "policy");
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

fn assert_scanned_fixtures(findings: &[RuleFinding]) {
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
        assert!(gha_kind(relative).is_some(), "{relative}");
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

#[test]
fn hash_files_is_opt_in_and_restore_keys_can_be_allowed() {
    let denied = rows("hash-off", "hash-off");
    assert_needles(&denied, "hash-files.yml", &["allowHashFiles is false"]);
    assert_silent(&denied, "output.yml");
    assert!(rows("restore-ok", "restore-ok").is_empty());
}

#[test]
fn forbidden_paths_reports_workflows_and_composite_actions_and_respects_messages() {
    let default_findings = rows("forbidden-paths", "forbidden-paths");
    assert_eq!(default_findings.len(), 8, "{default_findings:?}");
    assert_needles(
        &default_findings,
        "cache.yml",
        &[
            "Caching `~/.local/share/example-store` is forbidden",
            "Caching `~/.local/share/example-store` is forbidden",
            "Caching `.cache/example-store` is forbidden",
            "Caching `~/.local/share/example-store` is forbidden",
        ],
    );
    assert_needles(
        &default_findings,
        "/store-cache/action.yml",
        &["Caching `~/.local/share/example-store` is forbidden"],
    );
    for file in [
        "unaligned-forbidden.yml",
        "aliased-path.yml",
        "aliased-store-cache/action.yml",
    ] {
        assert_needles(&default_findings, file, &["could not be aligned"]);
    }
    assert_silent(&default_findings, "aliased-other-path.yml");
    assert_silent(&default_findings, "node-store/action.yml");

    let custom_findings = rows("forbidden-paths", "forbidden-paths-custom-message");
    assert_eq!(custom_findings.len(), 8, "{custom_findings:?}");
    assert_eq!(
        custom_findings
            .iter()
            .filter(|finding| {
                finding.message == "Do not cache the example store; delete this cache step."
            })
            .count(),
        5,
        "{custom_findings:?}"
    );

    let rule_msg_findings = rows("forbidden-paths", "forbidden-paths-rule-message");
    assert_eq!(rule_msg_findings.len(), 8, "{rule_msg_findings:?}");
    assert_eq!(
        rule_msg_findings
            .iter()
            .filter(|finding| {
                finding.message.starts_with(
                    "Store caching is disabled in this repository; delete this step. Caching `",
                )
            })
            .count(),
        5,
        "{rule_msg_findings:?}"
    );

    let unset_findings = rows("forbidden-paths", "policy");
    assert!(unset_findings.is_empty(), "{unset_findings:?}");
}
