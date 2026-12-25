use crate::check_json_snapshot::assert_saved_fixture_report;
use std::path::PathBuf;

#[test]
fn postgres_schema_gap_policy_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/schema-gap-policy");
    let fixtures = [
        ("default", "fixture"),
        ("report", "fixture"),
        ("advise", "fixture"),
        ("ignore", "fixture"),
        ("error", "fixture"),
        ("override", "fixture"),
        ("supplement", "fixture"),
        ("suppressed", "suppressed"),
        ("unrelated", "unrelated"),
        ("database-only", "fixture"),
        ("stale-view", "stale-view"),
        ("proven-view", "proven-view"),
        ("duplicate-table-gap", "duplicate-table-gap"),
        ("duplicate-routine-gap", "duplicate-routine-gap"),
        ("dropped-view", "dropped-view"),
        ("dropped-routine-inventory", "dropped-routine-inventory"),
        ("cross-schema-routine-gap", "cross-schema-routine-gap"),
        ("in-schema-routine-gap", "in-schema-routine-gap"),
        ("unknown-target", "unknown-target"),
        ("drop-recreate", "drop-recreate"),
        ("renamed", "renamed"),
        ("message", "fixture"),
        ("baseline", "fixture"),
        ("ordering-resolved", "fixture"),
        ("ordering-index", "ordering-index"),
        ("ordering-stale", "ordering-stale"),
        ("ordering-stale-error", "ordering-stale"),
        ("ordering-comments", "ordering-comments"),
        ("ordering-comments-error", "ordering-comments"),
        ("ordering-enum", "ordering-enum"),
        ("ordering-enum-error", "ordering-enum"),
        ("ordering-generated-trigger", "ordering-generated-trigger"),
        (
            "ordering-generated-trigger-maintained",
            "ordering-generated-trigger",
        ),
        ("ordering-mutation-overlay", "ordering-mutation-overlay"),
        ("ordering-proven-comments", "ordering-proven-comments"),
        ("ordering-table-comments", "ordering-table-comments"),
        ("ordering-range-array", "ordering-range-array"),
        ("ordering-range-control", "ordering-range-array"),
        ("ordering-stale-lock", "ordering-stale-lock"),
        ("escalation-include", "escalation-include"),
        ("mutation-inherit", "mutation-inherit"),
        ("ordering-type-conflict", "ordering-type-conflict"),
        ("conditional-comment", "conditional-comment"),
        ("conditional-comment-ordering", "conditional-comment"),
        ("query-include-scope", "query-include-scope"),
        ("include-scope", "include-scope"),
        ("include-control", "include-scope"),
        ("index-only-gap", "index-only-gap"),
        ("index-only-control", "index-only-gap"),
        ("exact-routine-scope", "exact-routine-scope"),
        ("exact-routine-overload-control", "exact-routine-scope"),
        ("exact-routine-serial-control", "exact-routine-scope"),
        ("ordering-absent-table", "ordering-absent-table"),
        ("ordering-present-control", "ordering-absent-table"),
        ("bulk-index-tablespace", "bulk-index-tablespace"),
        ("finding-literals", "finding-literals"),
        ("mutation-like-escalation", "mutation-like-escalation"),
        ("external-first-routine", "external-first-routine"),
        ("lock-include-scope", "lock-include-scope"),
        ("lock-control", "lock-include-scope"),
        ("routine-drop-strict", "routine-drop-strict"),
        ("routine-drop-unrelated", "routine-drop-strict"),
        ("routine-parse-failure", "routine-parse-failure"),
        ("ordering-out-of-schema", "ordering-out-of-schema"),
        ("ordering-in-schema-control", "ordering-out-of-schema"),
        ("ordering-schema-qualified", "ordering-schema-qualified"),
        ("ordering-qualified-control", "ordering-schema-qualified"),
        ("ordering-wrong-schema-control", "ordering-schema-qualified"),
        ("ordering-cross-schema-stale", "ordering-cross-schema-stale"),
        ("routine-parse-catalog", "routine-parse-catalog"),
        ("view-move-multi-candidate", "view-move-multi-candidate"),
    ];
    let mut cases: Vec<_> = fixtures
        .iter()
        .map(|&(name, path)| {
            let fixture = root.join(path);
            (
                name,
                fixture.clone(),
                fixture.join(format!("schema-gap-{name}.yml")),
            )
        })
        .collect();
    let ordering_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture");
    cases.push((
        "ordering",
        ordering_root.clone(),
        ordering_root.join("ordering-strict.yml"),
    ));
    let output = assert_saved_fixture_report("postgres_schema_gap_policy", &cases, &[], &[]);
    for name in ["default", "advise", "ignore"] {
        assert_eq!(output[name], output["report"], "{name}");
    }
    for (name, line) in [
        ("error", 5),
        ("override", 5),
        ("unknown-target", 3),
        ("ordering", 5),
        ("baseline", 5),
        ("ordering-generated-trigger-maintained", 6),
        ("ordering-stale-error", 1),
        ("ordering-comments-error", 1),
        ("ordering-enum-error", 1),
        ("database-only", 5),
        ("stale-view", 7),
        ("duplicate-routine-gap", 8),
    ] {
        assert_eq!(output[name]["exitCode"], 1, "{name}");
        let findings: Vec<_> = output[name]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .collect();
        assert_eq!(findings.len(), 1, "{name}: {findings:?}");
        assert_eq!(findings[0]["target"], "unanalyzable", "{name}");
        assert_eq!(findings[0]["file"], "01_accounts.sql", "{name}");
        assert_eq!(findings[0]["line"], line, "{name}");
    }
    {
        let findings: Vec<_> = output["cross-schema-routine-gap"]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .collect();
        assert_eq!(output["cross-schema-routine-gap"]["exitCode"], 1);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0]["line"], 6, "{findings:?}");
    }
    {
        let findings: Vec<_> = output["dropped-routine-inventory"]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .collect();
        assert_eq!(output["dropped-routine-inventory"]["exitCode"], 1);
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert_eq!(findings[0]["line"], 2, "{findings:?}");
        assert_eq!(findings[1]["line"], 3, "{findings:?}");
    }
    {
        // A catalog carrying only a different overload of the same routine
        // name never resolves the exact replacement scope.
        let findings: Vec<_> = output["exact-routine-overload-control"]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .collect();
        assert_eq!(output["exact-routine-overload-control"]["exitCode"], 1);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0]["line"], 8, "{findings:?}");
    }
    {
        // PostgreSQL never renders the serial pseudo-type in identity
        // arguments, so a catalogued `serial` overload is a user-defined
        // type and never covers the integer replacement scope.
        let findings: Vec<_> = output["exact-routine-serial-control"]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .collect();
        assert_eq!(output["exact-routine-serial-control"]["exitCode"], 1);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0]["line"], 8, "{findings:?}");
    }
    assert!(output["override"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["target"] == "column:public.accounts.display_name"));
    // A stale ordering snapshot must not hide replay-proven columns.
    assert_eq!(output["ordering-stale"]["exitCode"], 1);
    assert!(output["ordering-stale"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["target"] == "column:public.account_archive.BadName"));
    // Ordering rows never carry comments: no violations, incomplete warning.
    assert_eq!(output["ordering-comments"]["exitCode"], 0);
    assert_eq!(
        output["ordering-comments"]["report"]["rules"],
        serde_json::json!([])
    );
    // A builtin element type is still flagged; a possible enum type is not.
    let enum_findings = output["ordering-enum"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(enum_findings.len(), 1, "{enum_findings:?}");
    assert_eq!(
        enum_findings[0]["target"],
        "column:public.account_archive.tags"
    );
    assert_eq!(output["message"]["exitCode"], 1);
    assert!(output["message"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| {
            finding["target"] == "unanalyzable"
                && finding["message"].as_str().unwrap().starts_with(
                    "Use the application-specific schema evidence instructions. PostgreSQL schema replay could not verify",
                )
        }));
    assert_eq!(
        output["baseline"]["report"]["baselineRatchet"]["new"],
        serde_json::json!([])
    );
    // Strict findings honor the rule's include scope; the control without
    // include patterns keeps the same gap at the migration source.
    assert_eq!(
        output["include-control"]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .count(),
        1
    );
    assert_eq!(output["include-control"]["exitCode"], 1);
    // An opaque mutation invalidates replay column coverage, so the observed
    // ordering row wins for the overlapping column and the array type is
    // scanned; mutation-invalidated coverage never resolves from ordering
    // evidence, so the strict gap is reported alongside it.
    assert_eq!(output["ordering-mutation-overlay"]["exitCode"], 1);
    let overlay = output["ordering-mutation-overlay"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(
        overlay
            .iter()
            .any(|finding| finding["target"] == "column:public.items.tags"),
        "{overlay:?}"
    );
    assert!(
        overlay
            .iter()
            .any(|finding| finding["target"] == "unanalyzable"),
        "{overlay:?}"
    );
    // Builtin range and multirange element types can never be enums, so
    // ordering-coverage rows do not excuse them; a genuine enum element type
    // stays exempt while allowEnumElements is on and reports without it.
    for name in ["ordering-range-array", "ordering-range-control"] {
        assert_eq!(output[name]["exitCode"], 1, "{name}");
    }
    let ranged = output["ordering-range-array"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(ranged.len(), 12, "{ranged:?}");
    assert!(
        ranged
            .iter()
            .any(|finding| finding["target"] == "column:public.events.int4_ranges"),
        "{ranged:?}"
    );
    let control = output["ordering-range-control"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(
        control
            .iter()
            .any(|finding| finding["target"] == "column:public.events.statuses"),
        "{control:?}"
    );
    // A static type change contradicting the saved type means the snapshot
    // predates the migration: it cannot resolve the strict gap, and the
    // replay-proven post-migration array type still reaches the column check.
    assert_eq!(output["ordering-type-conflict"]["exitCode"], 1);
    let conflict = output["ordering-type-conflict"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(
        conflict
            .iter()
            .any(|finding| finding["target"] == "unanalyzable"),
        "{conflict:?}"
    );
    assert!(
        conflict
            .iter()
            .any(|finding| finding["target"] == "column:public.t.tags"),
        "{conflict:?}"
    );
    // A conditional comment mutation invalidates the table comment evidence:
    // strict replay fails for a table-only application, with or without
    // ordering coverage, because ordering rows never prove comments.
    for name in ["conditional-comment", "conditional-comment-ordering"] {
        assert_eq!(output[name]["exitCode"], 1, "{name}");
        let findings = output[name]["report"]["rules"].as_array().unwrap();
        assert!(
            findings
                .iter()
                .any(|finding| finding["target"] == "unanalyzable"),
            "{name}: {findings:?}"
        );
    }
    // Replay-proven columns keep their comment checks under the ordering
    // overlay; the purely ordering-sourced column is not treated as uncommented.
    assert_eq!(output["ordering-proven-comments"]["exitCode"], 1);
    let proven = output["ordering-proven-comments"]["report"]["rules"]
        .as_array()
        .unwrap();
    for target in [
        "column:public.items.id",
        "column:public.items.tags",
        "table:public.items",
    ] {
        assert!(
            proven.iter().any(|finding| finding["target"] == target),
            "{target}: {proven:?}"
        );
    }
    assert!(
        !proven
            .iter()
            .any(|finding| finding["target"] == "column:public.items.extra"),
        "{proven:?}"
    );
    // A table-only required-comments application consumes no column evidence,
    // so the ordering-covered column gap cannot fail strict replay.
    assert_eq!(output["ordering-table-comments"]["exitCode"], 0);
    assert_eq!(
        output["ordering-table-comments"]["report"]["rules"],
        serde_json::json!([])
    );
    // A query rule's include scopes its query files, not the separately
    // selected migration evidence: the strict gap survives at the migration.
    assert_eq!(output["query-include-scope"]["exitCode"], 1);
    let query_gap = output["query-include-scope"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(
        query_gap
            .iter()
            .any(|finding| finding["target"] == "unanalyzable"
                && finding["file"] == "01_accounts.sql"),
        "{query_gap:?}"
    );
    // An indexes-only gap still fails a rule consuming index evidence.
    assert_eq!(output["index-only-control"]["exitCode"], 1);
    assert_eq!(
        output["index-only-control"]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .count(),
        1
    );
    // #6332: an ordering snapshot with no row for the target table is not
    // evidence, so the targeted IF NOT EXISTS gap at line 4 survives alongside
    // the untargeted search_path gap at line 2. The present control keeps the
    // targeted gap too: replay cannot prove the table's creation, so the
    // ordering row is never projected into usable evidence for the rule.
    for (name, lines) in [
        ("ordering-absent-table", vec![2, 4]),
        ("ordering-present-control", vec![2, 4]),
    ] {
        assert_eq!(output[name]["exitCode"], 1, "{name}");
        let findings: Vec<_> = output[name]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .collect();
        let actual: Vec<_> = findings
            .iter()
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect();
        assert_eq!(actual, lines, "{name}: {findings:?}");
    }
    // Strict findings carry a source-free reason; the raw-output sentinel
    // coverage lives in strict_replay_findings_never_print_source_literals
    // (this snapshot output is enriched with sourceLine by the test harness).
    assert_eq!(output["finding-literals"]["exitCode"], 1);
    let literal_findings: Vec<_> = output["finding-literals"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    assert_eq!(literal_findings.len(), 2, "{literal_findings:?}");
    // A mutation invalidating additive-unknown coverage escalates it: the
    // ordering snapshot matching pre-mutation types can no longer clear the
    // gaps, and escalation keeps the LIKE copy's own provenance at line 1
    // alongside the conditional mutation's own record at line 5.
    assert_eq!(output["mutation-like-escalation"]["exitCode"], 1);
    let escalation: Vec<_> = output["mutation-like-escalation"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    let escalation_lines: Vec<_> = escalation
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(escalation_lines, [1, 5], "{escalation:?}");
    // The first routine in a schema outside the catalog keeps its strict
    // gap: relation coverage and object completeness never resolve a
    // routine-scoped gap without catalog evidence for the routine itself.
    assert_eq!(output["external-first-routine"]["exitCode"], 1);
    let external: Vec<_> = output["external-first-routine"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    assert_eq!(external.len(), 1, "{external:?}");
    assert_eq!(external[0]["line"], 5, "{external:?}");
    // An embedded lock check's include filter selects its query files; the
    // migration evidence behind them is selected separately, so strict
    // migration gaps survive a TypeScript-only include.
    for name in ["lock-include-scope", "lock-control"] {
        assert_eq!(output[name]["exitCode"], 1, "{name}");
        let lock_gaps: Vec<_> = output[name]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] == "unanalyzable")
            .collect();
        assert_eq!(lock_gaps.len(), 1, "{name}: {lock_gaps:?}");
        assert_eq!(lock_gaps[0]["line"], 1, "{name}: {lock_gaps:?}");
    }
    // A non-cascading DROP ROUTINE records no relation categories, but its
    // routine inventory scope still fails strict mode for the routine
    // consumer: report mode has always flagged the same evidence hole.
    assert_eq!(output["routine-drop-strict"]["exitCode"], 1);
    let routine_gaps: Vec<_> = output["routine-drop-strict"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    assert_eq!(routine_gaps.len(), 1, "{routine_gaps:?}");
    assert_eq!(routine_gaps[0]["line"], 3, "{routine_gaps:?}");
    // The schema-scoped inventory drop does not apply outside the affected
    // schema, so the unrelated selection stays clean.
    assert_eq!(output["routine-drop-unrelated"]["exitCode"], 0);
    assert_eq!(
        output["routine-drop-unrelated"]["report"]["rules"],
        serde_json::json!([])
    );
    // A stale ordering snapshot never resolves through the ordering query
    // rule either: the contradicting pre-migration type cannot clear the
    // columns gap for postgres-lock-ordering.
    assert_eq!(output["ordering-stale-lock"]["exitCode"], 1);
    let stale_lock: Vec<_> = output["ordering-stale-lock"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    assert_eq!(stale_lock.len(), 1, "{stale_lock:?}");
    assert_eq!(stale_lock[0]["line"], 1, "{stale_lock:?}");
    // Mutation escalation keeps the additive gap's own provenance: the
    // strict finding stays at the unresolved LIKE copy inside the included
    // migration instead of moving to the conditional ALTER's file, where the
    // rule's include filter would drop it.
    assert_eq!(output["escalation-include"]["exitCode"], 1);
    let escalated: Vec<_> = output["escalation-include"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    assert!(
        escalated
            .iter()
            .any(|finding| finding["file"] == "01_create.sql" && finding["line"] == 1),
        "{escalated:?}"
    );
    // A conditional parent type change invalidates inherited columns too:
    // neither table reports an array violation from stale pre-mutation
    // types, since replay no longer treats descendant rows as proven.
    let inherited = output["mutation-inherit"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(
        inherited.iter().all(|finding| !finding["target"]
            .as_str()
            .is_some_and(|target| target.starts_with("column:"))),
        "{inherited:?}"
    );
    // Mutation-invalidated coverage never resolves from ordering evidence in
    // either projection: the unsupported ALTER INDEX keeps its strict gap even
    // though the snapshot carries the index.
    assert_eq!(output["ordering-index"]["exitCode"], 1);
    let index_findings: Vec<_> = output["ordering-index"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    assert_eq!(index_findings.len(), 1, "{index_findings:?}");
    assert_eq!(index_findings[0]["line"], 3, "{index_findings:?}");
    // #6315: bulk ALTER INDEX ALL IN TABLESPACE stays untargeted, so dropping
    // the table that happens to have an index named "all" cannot erase the gap.
    assert_eq!(output["bulk-index-tablespace"]["exitCode"], 1);
    let findings: Vec<_> = output["bulk-index-tablespace"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "unanalyzable")
        .collect();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["line"], 5, "{findings:?}");
    for name in [
        "report",
        "supplement",
        "suppressed",
        "unrelated",
        "drop-recreate",
        "renamed",
        "proven-view",
        "duplicate-table-gap",
        "dropped-view",
        "in-schema-routine-gap",
        "ordering-resolved",
        "ordering-generated-trigger",
        "include-scope",
        "index-only-gap",
        "exact-routine-scope",
    ] {
        assert_eq!(output[name]["exitCode"], 0, "{name}: {}", output[name]);
        assert_eq!(
            output[name]["report"]["rules"],
            serde_json::json!([]),
            "{name}"
        );
    }
}
