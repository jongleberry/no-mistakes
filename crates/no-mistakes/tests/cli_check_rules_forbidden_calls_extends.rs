use crate::git_tracked_rule;

use std::process::Command;

/// A class base is not a call. With `unconstructed-error-class` configured the
/// shared graph carries `extends` edges, and `forbidden-calls` must still read
/// only calls: `Child extends Base` never matches a target naming `Base`, while
/// `new Base()` does.
#[test]
fn an_extends_clause_never_matches_a_forbidden_call_target() {
    let root = git_tracked_rule::materialize_rule("forbidden-calls", "extends-is-not-a-call");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "human", "--root"])
        .arg(root.path())
        .arg("--config")
        .arg(root.path().join(".no-mistakes.yml"))
        .output()
        .unwrap();
    let body = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut lines: Vec<_> = body.lines().collect();
    lines.sort_unstable();

    assert_eq!(output.status.code(), Some(1), "{body}");
    // Only the `new Base()` in `src/direct.ts` is reported by each application:
    // nothing points at `src/child.ts`, whose two classes extend `Base`.
    assert_eq!(
        lines,
        [
            "blocking findings (3):",
            "check failed: 3 blocking findings, 0 advisories",
            "forbidden-calls src/direct.ts:4 forbidden call (construct-target, application #2): \
             exact `Base`; use its replacement, or exclude \
             this file in the rule",
            "forbidden-calls src/direct.ts:4 forbidden call (function-target, application #1): \
             repository function `src/base.ts#Base`; use its replacement, or exclude \
             this file in the rule",
            // The same run resolved the hierarchy: `Orphan` reaches `Error`
            // through `Base` in another file.
            "unconstructed-error-class src/child.ts:6 exported error class `Orphan` is never \
             constructed or subclassed in non-test source",
        ],
        "{body}"
    );
}

#[test]
fn forbidden_calls_instance_getters_check_json_snapshot() {
    use super::check_json_snapshot::assert_saved_fixture_report;
    let fixture = git_tracked_rule::materialize_rule("forbidden-calls", "instance-getters");
    let root = fixture.path().to_path_buf();
    assert_saved_fixture_report(
        "forbidden_calls_instance_getters",
        &[("transitive", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn mixed_language_receivers_check_json_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
    let root = rules_path(
        "queue-no-enqueue-in-transaction",
        "fixture",
        "mixed-language-receivers",
    );
    let reports = assert_saved_fixture_report(
        "mixed_language_receivers",
        &[
            ("queue", root.clone(), root.join(".no-mistakes.yml")),
            (
                "forbidden_finding",
                root.clone(),
                root.join("forbidden-finding.yml"),
            ),
            (
                "forbidden_transitive",
                root.clone(),
                root.join("forbidden-transitive.yml"),
            ),
        ],
        &[],
        &[],
    );
    let queue_lines: Vec<_> = reports["queue"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["import"] == "this.items")
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    let mut queue_lines = queue_lines;
    queue_lines.sort_unstable();
    assert_eq!(
        queue_lines,
        vec![6, 20, 28, 42, 49, 56, 77, 84, 91, 98, 105, 112, 126, 164],
        "expected JS-overridden, exported-JS, delegated-accessor, and protected receivers only"
    );
    let mut finding_lines: Vec<_> = reports["forbidden_finding"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["import"] == "this.items")
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    finding_lines.sort_unstable();
    assert_eq!(
        finding_lines,
        vec![6, 20, 28, 42, 49, 56, 77, 84, 91, 98, 105, 112, 126, 140, 164]
    );
    let mut transitive: Vec<_> = reports["forbidden_transitive"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap().to_owned(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    transitive.sort();
    assert_eq!(
        transitive,
        vec![
            ("src/js-cjs.cjs".to_owned(), 7),
            ("src/js-sub.mjs".to_owned(), 28),
            ("src/js-sub.mjs".to_owned(), 36),
            ("src/js-sub.mjs".to_owned(), 55),
            ("src/js-sub.mjs".to_owned(), 63),
            ("src/js-sub.mjs".to_owned(), 90),
            ("src/js-sub.mjs".to_owned(), 102),
            ("src/js-sub.mjs".to_owned(), 110),
            ("src/js-sub.mjs".to_owned(), 130),
            ("src/js-sub.mjs".to_owned(), 147),
            ("src/js-sub.mjs".to_owned(), 161),
            ("src/js-sub.mjs".to_owned(), 194),
            ("src/ts-sub.ts".to_owned(), 9),
        ]
    );
}

#[test]
fn forbidden_calls_super_class_aliases_check_json_snapshot() {
    use super::check_json_snapshot::assert_saved_fixture_report;
    let fixture = git_tracked_rule::materialize_rule("forbidden-calls", "super-class-aliases");
    let root = fixture.path().to_path_buf();
    let reports = assert_saved_fixture_report(
        "forbidden_calls_super_class_aliases",
        &[("transitive", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let mut hits: Vec<_> = reports["transitive"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap().to_owned(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    hits.sort();
    assert_eq!(
        hits,
        vec![
            ("src/inline-subclass.mjs".to_owned(), 5),
            ("src/inline-subclass.mjs".to_owned(), 19),
            ("src/same-name.ts".to_owned(), 1),
            ("src/single-hop.ts".to_owned(), 1),
            ("src/static-alias.ts".to_owned(), 1),
            ("src/two-hop.ts".to_owned(), 1),
        ]
    );
}

#[test]
fn forbidden_calls_call_built_js_bases_check_json_snapshot() {
    use super::check_json_snapshot::assert_saved_fixture_report;
    let fixture = git_tracked_rule::materialize_rule("forbidden-calls", "call-built-js-bases");
    let root = fixture.path().to_path_buf();
    let reports = assert_saved_fixture_report(
        "forbidden_calls_call_built_js_bases",
        &[
            ("transitive", root.clone(), root.join(".no-mistakes.yml")),
            (
                "open_receivers",
                root.clone(),
                root.join("open-receivers.yml"),
            ),
        ],
        &[],
        &[],
    );
    let mut open_lines: Vec<_> = reports["open_receivers"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["import"] == "this.items")
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    open_lines.sort_unstable();
    // All 25 positive call-built JS subclass/open cases (including mixin-owned
    // run() at line 148, omitted/undefined coalesce, bare return, and nested
    // named local mixin classes at 154..169) are reported; SharedBOutbox (98),
    // BlockedMixinOutbox (103), IgnoredArgOutbox (108), OpaqueMixinOutbox (113),
    // RecursiveMixinOutbox (118), CoalesceSuppliedOutbox (133),
    // DefaultSuppliedOutbox (138), and ReassignedOutbox (143) stay closed.
    assert_eq!(
        open_lines,
        vec![
            3, 8, 13, 18, 23, 28, 33, 38, 43, 48, 53, 58, 63, 68, 73, 78, 83, 88, 93, 123, 148,
            154, 159, 164, 169
        ]
    );
    let mut transitive_lines: Vec<_> = reports["transitive"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap().to_owned(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    transitive_lines.sort();
    // 23 JS override bodies in src/js-sub.mjs (BranchA/BranchB share JsBranchSub;
    // OpenFactoryOutbox has no override; negative controls stay excluded).
    assert_eq!(transitive_lines.len(), 23, "{transitive_lines:#?}");
    assert!(transitive_lines
        .iter()
        .all(|(file, _)| file == "src/js-sub.mjs"));
}

#[test]
fn playwright_review_precision_check_json_snapshot() {
    let fixture = no_mistakes::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-review-precision"),
    );
    let cases = ["strict", "strict-override"].map(|name| {
        let root = fixture.join(name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    });
    super::check_json_snapshot::assert_saved_fixture("playwright_review_precision", &cases);
}
