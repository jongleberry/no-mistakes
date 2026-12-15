use super::*;

#[test]
fn baseline_ratchet_allow_growth_rewrites_and_summarizes_increases() {
    let current = super::super::saved_fixture::materialize_path(&fixture("current"));
    let baseline_path = current.path().join(".no-mistakes/.baseline.json");
    let before_bytes = fs::read(&baseline_path).unwrap();

    // Without --allow-growth, new debt still fails and no growth summary is emitted.
    let (status, refused) = check(current.path(), &["--write-baseline"]);
    assert_eq!(status, 1, "{refused}");
    assert!(refreshed_has_no_growth(&refused));
    assert!(!refused["baselineRatchet"]["new"]
        .as_array()
        .unwrap()
        .is_empty());

    // Restore original tracked baseline to compare one-command --allow-growth against it.
    let fresh = super::super::saved_fixture::materialize_path(&fixture("current"));
    assert_eq!(
        fs::read(fresh.path().join(".no-mistakes/.baseline.json")).unwrap(),
        before_bytes
    );

    let (status, grown) = check(fresh.path(), &["--write-baseline", "--allow-growth"]);
    assert_eq!(status, 0, "{grown}");
    assert_eq!(grown["baselineRatchet"]["baselineUpdated"], true);
    assert_eq!(grown["baselineRatchet"]["new"], json!([]));
    assert_eq!(grown["baselineRatchet"]["stale"], json!([]));
    assert_eq!(
        grown["baselineRatchet"]["growth"],
        json!([
            {
                "kind": "advisory:no-empty-or-comments-only-files",
                "previous": 2,
                "current": 3,
                "added": 2,
                "files": {
                    "src/new-advisory.ts": 1,
                    "src/reasonless-advisory.ts": 1
                }
            },
            {
                "kind": "unanalyzable",
                "previous": 15,
                "current": 14,
                "added": 9,
                "files": {
                    "db/action-list.sql": 1,
                    "db/escaped-unicode.sql": 1,
                    "db/lexical-edit.sql": 1,
                    "db/quoted-unicode.sql": 1,
                    "db/row-lock.sql": 1,
                    "src/orders.ts": 2,
                    "src/raw-template.ts": 2
                }
            },
            {
                "kind": "unproven-query",
                "previous": 14,
                "current": 22,
                "added": 10,
                "files": {
                    "src/member-constant.ts": 2,
                    "src/orders.ts": 2,
                    "src/query-options.ts": 5,
                    "src/suppressed-member.ts": 1
                }
            }
        ]),
        "{grown}"
    );

    // Subsequent normal check passes with zero new/stale debt and no growth field.
    let (status, verified) = check(fresh.path(), &[]);
    assert_eq!(status, 0, "{verified}");
    assert_eq!(verified["baselineRatchet"]["new"], json!([]));
    assert_eq!(verified["baselineRatchet"]["stale"], json!([]));
    assert!(refreshed_has_no_growth(&verified));

    // Re-running --write-baseline --allow-growth with no growth omits growth in JSON and human output.
    let (status, noop) = check(fresh.path(), &["--write-baseline", "--allow-growth"]);
    assert_eq!(status, 0, "{noop}");
    assert!(refreshed_has_no_growth(&noop));
    let human_noop = invoke(
        fresh.path(),
        "human",
        &["--write-baseline", "--allow-growth"],
    );
    assert!(human_noop.status.success());
    let human_noop_out = String::from_utf8_lossy(&human_noop.stdout);
    assert!(
        !human_noop_out.contains("Accepted baseline growth:"),
        "{human_noop_out}"
    );
}

#[test]
fn baseline_ratchet_allow_growth_prints_human_and_markdown_summaries() {
    for (format, expected_prefix) in [
        (
            "human",
            "Accepted baseline growth: unanalyzable +9 (15 -> 14:",
        ),
        (
            "md",
            "- Accepted baseline growth: `unanalyzable` +9 (15 -> 14:",
        ),
    ] {
        let copy = super::super::saved_fixture::materialize_path(&fixture("current"));
        let output = invoke(copy.path(), format, &["--write-baseline", "--allow-growth"]);
        assert!(
            output.status.success(),
            "{format}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("Updated check baseline .no-mistakes/.baseline.json"),
            "{format}: {stdout}"
        );
        assert!(stdout.contains(expected_prefix), "{format}: {stdout}");
        assert!(stdout.contains("unproven-query"), "{format}: {stdout}");
    }

    let paths_copy = super::super::saved_fixture::materialize_path(&fixture("current"));
    let paths_out = invoke(
        paths_copy.path(),
        "paths",
        &["--write-baseline", "--allow-growth"],
    );
    assert!(paths_out.status.success());
    assert!(
        String::from_utf8_lossy(&paths_out.stdout).trim().is_empty(),
        "{}",
        String::from_utf8_lossy(&paths_out.stdout)
    );
}

#[test]
fn baseline_ratchet_allow_growth_handles_sibling_modes_and_guards() {
    // 1. --allow-growth without --write-baseline fails argument parsing (exit 2).
    let copy = super::super::saved_fixture::materialize_path(&fixture("current"));
    let missing_write = invoke(copy.path(), "json", &["--allow-growth"]);
    assert_eq!(missing_write.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_write.stderr).contains("--write-baseline"));

    // 2. Untracked initial creation with --allow-growth initializes cleanly with no growth summary.
    let initial = super::super::saved_fixture::materialize_path(&fixture("initial"));
    let (status, created) = check(initial.path(), &["--write-baseline", "--allow-growth"]);
    assert_eq!(status, 0, "{created}");
    assert_eq!(created["baselineRatchet"]["baselineUpdated"], true);
    assert!(refreshed_has_no_growth(&created));

    // 3. Legacy advisory upgrade + new debt migrates and accepts growth in one command.
    let legacy = super::super::saved_fixture::materialize_path(&fixture(
        "legacy-advisory-fingerprint-upgrade",
    ));
    let (status, upgraded) = check(
        legacy.path(),
        &[
            "--config",
            "with-new-debt.yml",
            "--write-baseline",
            "--allow-growth",
        ],
    );
    assert_eq!(status, 0, "{upgraded}");
    assert_eq!(upgraded["baselineRatchet"]["new"], json!([]));
    assert_eq!(upgraded["baselineRatchet"]["stale"], json!([]));
    assert_eq!(
        upgraded["baselineRatchet"]["growth"],
        json!([
            {
                "kind": "advisory:no-empty-or-comments-only-files",
                "previous": 1,
                "current": 2,
                "added": 1,
                "files": {
                    "extra/added.ts": 1
                }
            }
        ]),
        "{upgraded}"
    );
    let (status, verified) = check(legacy.path(), &["--config", "with-new-debt.yml"]);
    assert_eq!(status, 0, "{verified}");

    // 4. Uncommitted deletion of a tracked baseline is still refused even with --allow-growth.
    use super::super::git_tracked_rule::{git, materialize_tracked};
    let tracked = materialize_tracked(&fixture("current"));
    git(
        tracked.path(),
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "track baseline",
        ],
    );
    fs::remove_file(tracked.path().join(".no-mistakes/.baseline.json")).unwrap();
    let deleted = invoke(
        tracked.path(),
        "json",
        &["--write-baseline", "--allow-growth"],
    );
    assert!(!deleted.status.success());
    assert!(String::from_utf8_lossy(&deleted.stderr)
        .contains("restore the tracked check baseline before rewriting it"));
}

fn refreshed_has_no_growth(report: &Value) -> bool {
    report["baselineRatchet"].get("growth").is_none()
}
