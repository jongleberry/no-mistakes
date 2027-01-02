// no-mistakes-disable-file test-correspondence: child module of test_flow/tests.rs
use super::run_flow_fixture;
use std::path::Path;

fn review_fixes_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/review-fixes")
        .canonicalize()
        .unwrap()
}

fn parse_incomplete_lines(incomplete: &[(Option<String>, String)], file_suffix: &str) -> Vec<u32> {
    let mut lines: Vec<u32> = incomplete
        .iter()
        .filter(|(file, _)| file.as_deref().is_some_and(|f| f.ends_with(file_suffix)))
        .map(|(_, msg)| {
            msg.strip_prefix("test on line ")
                .and_then(|rest| rest.split(':').next())
                .and_then(|n| n.parse().ok())
                .unwrap_or_else(|| panic!("expected `test on line N:` prefix, got: {msg}"))
        })
        .collect();
    lines.sort_unstable();
    lines
}

#[test]
fn review_fixes_matrix_matches_under_default_and_nav_configs() {
    let root = review_fixes_root();
    for config_name in [".no-mistakes.yml", ".no-mistakes-nav.yml"] {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(config_name)))
                .unwrap();
        let (findings, incomplete) = run_flow_fixture(&root, &config);
        let for_of = parse_incomplete_lines(&incomplete, "for-of-heads.spec.mts");
        assert!(
            for_of.is_empty(),
            "{config_name}: for-of-heads matrix must stay clean, got: {incomplete:?}"
        );
        let for_of_calls = parse_incomplete_lines(&incomplete, "for-of-calls.spec.mts");
        assert_eq!(
            for_of_calls,
            vec![9, 17, 30, 36],
            "{config_name}: expected reassigned/bare for-of calls incomplete, got: {incomplete:?}"
        );
        let callbacks = parse_incomplete_lines(&incomplete, "inline-callbacks.spec.mts");
        assert_eq!(
            callbacks,
            vec![11, 20, 29, 38, 47, 65, 74, 81, 91, 121, 139, 149, 168, 186, 197, 208, 230, 238, 247],
            "{config_name}: expected listener/own-param/helper/newPage/page-object callbacks incomplete, route/map/reads clean; got: {incomplete:?}"
        );
        let awaited_locator_calls =
            parse_incomplete_lines(&incomplete, "awaited-locator-calls.spec.mts");
        assert_eq!(
            awaited_locator_calls,
            vec![3, 11, 18],
            "{config_name}: expected awaited locator-named fixture calls in condition/template/array incomplete, non-awaited clean; got: {incomplete:?}"
        );
        let helper_returns = parse_incomplete_lines(&incomplete, "helper-returns.spec.mts");
        assert_eq!(
            helper_returns,
            vec![29, 39],
            "{config_name}: expected plain helper returns clean and calls on returned items incomplete, got: {incomplete:?}"
        );
        let helper_if: Vec<&str> = incomplete
            .iter()
            .filter(|(file, _)| {
                file.as_deref()
                    .is_some_and(|f| f.ends_with("helper-if-reason.spec.mts"))
            })
            .map(|(_, msg)| msg.as_str())
            .collect();
        assert_eq!(
            helper_if.len(),
            1,
            "{config_name}: expected one incomplete entry for helper-if-reason, got: {helper_if:?}"
        );
        assert!(
            helper_if[0].contains("inside a branch"),
            "{config_name}: expected branch failure reason, got: {helper_if:?}"
        );
        assert!(
            !helper_if[0].contains("assertion inside the helper"),
            "{config_name}: helper-if must not overwrite branch failure reason, got: {helper_if:?}"
        );
        assert!(
            findings
                .iter()
                .all(|f| !f.file.ends_with("for-of-heads.spec.mts")),
            "{config_name}: unexpected findings: {findings:?}"
        );
        if config_name == ".no-mistakes.yml" {
            assert!(
                findings.is_empty(),
                "{config_name}: unexpected findings: {findings:?}"
            );
        } else {
            assert_eq!(
                findings.len(),
                1,
                "{config_name}: expected one maxNavigationsPerTest finding, got: {findings:?}"
            );
            assert!(
                findings[0].file.ends_with("helper-if-reason.spec.mts")
                    && findings[0].line == 6
                    && findings[0].message.contains("maxNavigationsPerTest"),
                "{config_name}: unexpected finding: {:?}",
                findings[0]
            );
        }
    }
}

#[test]
fn value_callbacks_matrix_matches_under_default_and_nav_configs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/value-callbacks")
        .canonicalize()
        .unwrap();
    for config_name in [".no-mistakes.yml", ".no-mistakes-nav.yml"] {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(config_name)))
                .unwrap();
        let (findings, incomplete) = run_flow_fixture(&root, &config);
        assert!(
            findings.is_empty(),
            "{config_name}: unexpected findings: {findings:?}"
        );
        let lines = parse_incomplete_lines(&incomplete, "value-callbacks.spec.mts");
        assert_eq!(
            lines,
            vec![79, 89, 99, 108, 117, 125, 133, 143, 151, 161, 169, 177, 185, 193, 210, 219, 236, 245, 256, 276, 286, 304, 313, 322, 330, 348, 356, 364, 373, 381, 389, 397, 408, 427, 437, 448, 465, 474, 504, 512, 521, 529, 538, 546],
            "{config_name}: expected only navigating/acting/awaited/popup callbacks incomplete, got: {incomplete:?}"
        );
        let awaited_new = parse_incomplete_lines(&incomplete, "awaited-new-page-object.spec.mts");
        assert!(
            awaited_new.is_empty(),
            "{config_name}: awaited-new-page-object must stay clean, got: {incomplete:?}"
        );
        let helpers = parse_incomplete_lines(&incomplete, "helpers.spec.mts");
        let expected_helpers = vec![33, 40, 47, 70, 79, 90, 111];
        assert_eq!(
            helpers,
            expected_helpers,
            "{config_name}: expected helpers/page-object returning pending callbacks incomplete, got: {incomplete:?}"
        );
        let sync_results = parse_incomplete_lines(&incomplete, "sync-results.spec.mts");
        assert_eq!(
            sync_results,
            vec![
                61, 69, 126, 136, 146, 163, 173, 182, 198, 207, 221, 251, 258, 269, 282, 317, 326,
                335, 344, 353, 362, 372, 382, 390, 402, 414, 422, 430, 438, 446, 454, 462, 470
            ],
            "{config_name}: expected Promise.all(items.map(clickAction)), deferred helper-calling callback, shadowed built-ins/console, Promise.resolve(p), listener registration, JSON.stringify replacer, deferred page-object calls, waitForEvent promise chain, constructed CookieBanner event methods, callback/spread built-in calls, shadowed Object.keys/structuredClone, and handle forwarding/mutating built-ins incomplete, got: {incomplete:?}"
        );
        let constructed_containers =
            parse_incomplete_lines(&incomplete, "constructed-containers.spec.mts");
        assert_eq!(
            constructed_containers,
            vec![
                26, 34, 41, 48, 57, 68, 80, 96, 106, 117, 127, 148, 157, 166, 175, 184, 210, 219,
                228, 245, 254, 262, 270, 278, 286, 295
            ],
            "{config_name}: expected constructed objects forwarded through containers, members, for-of, conditionals, captured/awaited/extracted PendingAssertion, and mapped/sliced tracked handles incomplete; clean twins clean, got: {incomplete:?}"
        );
        assert!(
            incomplete.iter().all(|(_, msg)| {
                if msg.starts_with("test on line 256:") {
                    msg.contains(
                        "could not analyze Playwright operations inside a branch condition",
                    )
                } else {
                    msg.contains(
                        "could not analyze Playwright operations inside an inline callback",
                    )
                }
            }),
            "{config_name}: unexpected incomplete reason, got: {incomplete:?}"
        );
    }
}

#[test]
fn callback_helpers_matrix_matches_under_default_and_nav_configs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/callback-helpers")
        .canonicalize()
        .unwrap();
    for config_name in [".no-mistakes.yml", ".no-mistakes-nav.yml"] {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(config_name)))
                .unwrap();
        let (findings, incomplete) = run_flow_fixture(&root, &config);
        let callbacks = parse_incomplete_lines(&incomplete, "inline-callbacks.spec.mts");
        assert_eq!(
            callbacks,
            vec![94, 102, 110, 118, 126, 134, 142, 150, 158, 166, 174],
            "{config_name}: expected only unproven callback helpers incomplete, got: {incomplete:?}"
        );
        let lets = parse_incomplete_lines(&incomplete, "immutable-lets.spec.mts");
        assert_eq!(
            lets,
            vec![27, 35, 43, 51, 59, 67, 78, 86],
            "{config_name}: expected only written/using declarations incomplete, got: {incomplete:?}"
        );
        if config_name == ".no-mistakes.yml" {
            assert!(
                findings.is_empty(),
                "{config_name}: unexpected findings: {findings:?}"
            );
        } else {
            assert_eq!(findings.len(), 2, "{config_name}: {findings:?}");
            assert!(
                findings[0].file.ends_with("immutable-lets.spec.mts")
                    && findings[0].line == 94
                    && findings[0].message.contains("3 programmatic navigations"),
                "{config_name}: unexpected finding: {:?}",
                findings[0]
            );
            assert!(
                findings[1].file.ends_with("inline-callbacks.spec.mts")
                    && findings[1].line == 84
                    && findings[1].message.contains("3 programmatic navigations")
                    && findings[1].message.contains("runOnce"),
                "{config_name}: unexpected finding: {:?}",
                findings[1]
            );
        }
    }
}

#[test]
fn discarded_callbacks_under_default_and_nav_configs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/discarded-callbacks")
        .canonicalize()
        .unwrap();
    let expected = vec![
        13, 21, 29, 37, 45, 53, 61, 69, 77, 85, 93, 101, 109, 117, 125, 133, 141, 149, 157, 164,
        171, 179, 187, 195, 203, 211, 219, 227, 235, 244, 260, 267, 275, 283, 312, 320, 328, 336,
        344, 352, 360, 399, 455, 462, 469, 476, 483, 490,
    ];
    let results = [".no-mistakes.yml", ".no-mistakes-nav.yml"].map(|config_name| {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(config_name)))
                .unwrap();
        let (findings, incomplete) = run_flow_fixture(&root, &config);
        assert!(findings.is_empty(), "{config_name}: {findings:?}");
        assert!(
            incomplete
                .iter()
                .all(|(_, reason)| reason.contains("inside an inline callback")),
            "{config_name}: {incomplete:?}"
        );
        parse_incomplete_lines(&incomplete, "discarded.spec.mts")
    });
    assert_eq!(results, [expected.clone(), expected]);
}

#[test]
fn logged_values_and_collections() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/logged-values")
        .canonicalize()
        .unwrap();
    let results = [".no-mistakes.yml", ".no-mistakes-nav.yml"].map(|name| {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(name))).unwrap();
        let (findings, incomplete) = run_flow_fixture(&root, &config);
        assert!(findings.is_empty(), "{name}: {findings:?}");
        let lines = [
            "direct",
            "indirect",
            "screen",
            "writes",
            "nested",
            "expressions",
            "storage",
            "summaries",
            "eager",
            "members",
            "arguments",
            "receivers",
            "conversions",
            "implicit",
            "effects",
            "hooks",
            "selection",
            "results",
            "consumers",
            "protocols",
            "overrides",
            "replaced",
        ]
        .map(|file| parse_incomplete_lines(&incomplete, &format!("{file}.spec.mts")));
        (lines, incomplete)
    });
    for (lines, incomplete) in &results {
        assert_eq!(
            lines,
            &[
                vec![],
                vec![],
                vec![],
                vec![29, 37],
                vec![7, 15, 31, 39],
                vec![37, 44, 51, 58, 65, 72, 80, 89, 106],
                vec![21, 43, 65, 87, 109, 131, 153, 175, 197, 219, 241, 263, 285, 307],
                vec![
                    23, 32, 41, 50, 59, 68, 86, 94, 102, 110, 118, 126, 134, 142, 166, 174, 183,
                    196, 205, 213, 222, 230, 238
                ],
                vec![
                    11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 99, 107, 115, 123, 131, 139, 147,
                    155, 163, 171, 179, 187, 195, 203, 211, 219, 227, 235, 243, 251, 259, 267, 275,
                    283, 291, 299, 307, 315, 444, 452, 460, 476
                ],
                vec![
                    7, 15, 23, 31, 39, 47, 55, 63, 111, 119, 127, 135, 143, 159, 167, 175, 183, 191
                ],
                vec![
                    18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 130, 138, 146, 231,
                    250, 258, 266, 274, 282, 290, 299, 311, 323, 335, 347, 359, 371
                ],
                vec![
                    14, 23, 32, 41, 49, 57, 66, 75, 84, 93, 102, 111, 175, 183, 192, 201, 210, 219,
                    228, 237, 246, 254, 262, 270, 278, 310, 318, 326, 334, 342, 350, 358, 366, 374,
                    382, 417, 430, 443, 456, 482, 498
                ],
                vec![
                    11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 115, 124, 133, 142, 151, 160, 187, 196,
                    212, 220, 228, 236, 244, 252, 260, 268, 302, 314, 326, 338, 398, 406, 414, 422,
                    430, 438
                ],
                vec![
                    8, 16, 24, 32, 40, 48, 56, 64, 72, 81, 105, 113, 121, 129, 137, 194, 201, 240,
                    248, 256, 264, 272, 280, 288, 296, 304, 312, 320, 368, 376, 384, 392, 421
                ],
                vec![
                    7, 16, 25, 34, 51, 59, 67, 75, 91, 100, 109, 161, 169, 185, 193, 201, 209, 217,
                    225, 249, 257, 266, 274, 282, 290, 306, 314, 330, 338, 346, 354, 391, 405, 413,
                    421, 429, 445, 453, 461, 469, 493, 509, 518, 527, 536
                ],
                vec![
                    7, 15, 23, 39, 47, 55, 63, 71, 87, 95, 103, 143, 151, 162, 171, 189, 198, 206,
                    214, 222, 294, 301, 308, 316, 353, 361, 369, 377, 385, 393, 401, 416, 424, 432,
                    440, 448, 456
                ],
                vec![
                    7, 15, 23, 31, 111, 126, 140, 154, 168, 182, 196, 211, 219, 227, 275, 291, 315,
                    323, 330, 344, 352, 360, 376, 384, 392, 408, 416, 424
                ],
                vec![
                    7, 15, 31, 39, 47, 55, 103, 111, 119, 127, 135, 159, 167, 175, 207, 215, 223,
                    231, 239, 247, 271, 279, 303, 319, 335, 367, 375, 383, 447
                ],
                vec![
                    7, 15, 23, 31, 39, 55, 71, 79, 87, 95, 103, 127, 135, 183, 191, 206, 227, 299,
                    315, 331, 382, 389, 396, 403, 410, 417
                ],
                vec![7, 15, 23, 31, 87, 95, 183, 191, 207],
                vec![23, 31, 47, 55, 71, 87, 111, 119, 127],
                vec![]
            ],
            "{results:#?}"
        );
        assert_eq!(incomplete.len(), 437);
    }
}
