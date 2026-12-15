use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    no_mistakes::invocation::RepoPath::parse(
        "test-cases/codebase-analysis/postgres-catalog-supplement/fixture",
    )
    .unwrap()
    .to_os_path(workspace)
}

#[test]
fn postgres_supplement_legacy_view_index_check_json_snapshot() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_legacy_view_index",
        &[(
            "legacy_index",
            root.clone(),
            root.join("legacy-view-index.yml"),
        )],
        &[],
        &[],
    );
    assert_eq!(reports["legacy_index"]["exitCode"], 0);
    assert_eq!(
        reports["legacy_index"]["report"]["rules"],
        serde_json::json!([])
    );
}

#[test]
fn postgres_supplement_conditional_view_move_keeps_index_coverage_uncertain() {
    let root = fixture().join("conditional-view-move");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_conditional_view_move",
        &[
            ("index_collision", root.clone(), root.join("supplement.yml")),
            ("unrelated_drift", root.clone(), root.join("stale.yml")),
            (
                "observed_destination",
                root.clone(),
                root.join("observed-destination.yml"),
            ),
            (
                "destination_view",
                root.clone(),
                root.join("migration-only.yml"),
            ),
            (
                "copied_primary_key",
                root.clone(),
                root.join("copy-key.yml"),
            ),
            (
                "copied_unique_key",
                root.clone(),
                root.join("copy-unique.yml"),
            ),
            (
                "dropped_generated_key",
                root.clone(),
                root.join("drop-generated-key.yml"),
            ),
        ],
        &[],
        &[],
    );
    let result = &reports["index_collision"];
    assert_eq!(result["exitCode"], 0);
    assert_eq!(result["report"]["warnings"], serde_json::json!([]));
    let drift = &reports["unrelated_drift"];
    assert_eq!(drift["exitCode"], 1);
    let conflicts = drift["report"]["warnings"][0].as_str().unwrap();
    assert!(conflicts.contains("jobs.id (dataType)"));
    assert!(conflicts.contains("jobs.jobs_explicit_idx (structure)"));
    let observed = &reports["observed_destination"];
    assert_eq!(observed["exitCode"], 1);
    assert_eq!(observed["report"]["warnings"], serde_json::json!([]));
    let finding = &observed["report"]["rules"][0];
    assert_eq!(finding["target"], "materialized-view:jobs_summary");
    assert_eq!(finding["file"], "schema.sql");
    assert_eq!(finding["line"], 9);
    let view = &reports["destination_view"]["report"]["warnings"][0];
    assert!(view
        .as_str()
        .unwrap()
        .contains("incomplete migration evidence"));
    assert_eq!(reports["copied_primary_key"]["exitCode"], 0);
    assert_eq!(
        reports["copied_primary_key"]["report"]["rules"],
        serde_json::json!([])
    );
    let bad_key = &reports["copied_unique_key"];
    assert_eq!(bad_key["exitCode"], 1);
    assert!(bad_key["report"]["rules"][0]["message"]
        .as_str()
        .unwrap()
        .contains("primary key column id must be uuid, found bigint"));
    assert_eq!(reports["dropped_generated_key"]["exitCode"], 0);
    assert_eq!(
        reports["dropped_generated_key"]["report"]["rules"],
        serde_json::json!([])
    );
}

#[test]
fn postgres_supplement_unprojected_view_comment_check_json_snapshot() {
    let root = fixture();
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_unprojected_view_comment",
        &[(
            "removed_comment",
            root.clone(),
            root.join("unprojected-view-comment.yml"),
        )],
        &[],
        &[],
    );
    let result = &reports["removed_comment"];
    assert_eq!(result["exitCode"], 1);
    assert_eq!(
        result["report"]["rules"][0]["target"],
        serde_json::json!("view:account_ids")
    );
    assert!(result["report"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning
                .as_str()
                .unwrap_or_default()
                .contains("view:public.account_ids (comment)")
        }));
}

#[test]
fn postgres_supplement_shape_checks_require_proven_view_presence() {
    let root = fixture().join("uncertain-view-presence");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_uncertain_view_presence",
        &[
            ("static", root.clone(), root.join("static.yml")),
            ("supplement", root.clone(), root.join("supplement.yml")),
        ],
        &[],
        &[],
    );
    for (mode, expected) in [
        ("static", ["materialized-view:legacy_summary"].as_slice()),
        (
            "supplement",
            [
                "materialized-view:legacy_summary",
                "materialized-view:observed_summary",
            ]
            .as_slice(),
        ),
    ] {
        let result = &reports[mode];
        assert_eq!(result["exitCode"], 1);
        let findings = result["report"]["rules"].as_array().unwrap();
        for rule in ["postgres-object-naming", "postgres-required-comments"] {
            let targets: Vec<_> = findings
                .iter()
                .filter(|finding| finding["rule"] == rule)
                .map(|finding| finding["target"].as_str().unwrap())
                .collect();
            assert_eq!(targets, expected, "{mode}: {rule}");
        }
    }
}

#[test]
fn postgres_supplement_generated_primary_names_check_json_snapshot() {
    let root = fixture().join("generated-primary-names");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_generated_primary_names",
        &[
            (
                "rename_without_move",
                root.clone(),
                root.join("rename-off.yml"),
            ),
            ("rename_with_move", root.clone(), root.join("rename-on.yml")),
            ("drop_later_suffix", root.clone(), root.join("drop.yml")),
            ("leaf_writes", root.clone(), root.join("writes.yml")),
            (
                "remote_parent",
                root.clone(),
                root.join("remote-parent.yml"),
            ),
            (
                "remote_branch",
                root.clone(),
                root.join("remote-branch.yml"),
            ),
            ("composite", root.clone(), root.join("composite.yml")),
            ("sequence_gap", root.clone(), root.join("sequence-gap.yml")),
            ("deficit", root.clone(), root.join("deficit.yml")),
            ("nested", root.clone(), root.join("nested.yml")),
            ("nested_live", root.clone(), root.join("nested-live.yml")),
            (
                "independent_foreign_keys",
                root.clone(),
                root.join("partitions.yml"),
            ),
        ],
        &[],
        &[],
    );
    let composite = &reports["composite"]["report"];
    assert_eq!(composite["rules"].as_array().unwrap().len(), 1);
    assert_eq!(
        composite["rules"][0]["target"],
        "constraint:fabric.fabric_palette_fk"
    );
    assert_eq!(composite["warnings"].as_array().unwrap().len(), 1);
    let gap = reports["sequence_gap"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(gap.len(), 3);
    assert!(gap
        .iter()
        .any(|rule| rule["target"] == "constraint:strips.cloth_dye_fk"));
    let branch = reports["remote_branch"]["report"]["rules"]
        .as_array()
        .unwrap();
    let targets: std::collections::BTreeSet<_> = branch
        .iter()
        .map(|rule| rule["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        [
            "constraint:cloth.cloth_dye_fk",
            "constraint:strips.rolls_trim_fk",
            "constraint:strips.strips_base_fk"
        ]
        .into()
    );
    let remote = reports["remote_parent"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(remote.len(), 1);
    assert_eq!(remote[0]["target"], "constraint:strips.cloth_dye_fk");
    assert_eq!(reports["deficit"]["exitCode"], 1);
    assert!(reports["deficit"]["report"]["warnings"][0]
        .as_str()
        .unwrap()
        .contains("omittedPartitionLeaves"));
    let writes = reports["leaf_writes"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0]["line"], 2);
    assert!(reports["nested"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["target"] == "constraint:strips.strips_dye_fk"));
    for branch in ["rename_without_move", "rename_with_move", "nested_live"] {
        assert_eq!(reports[branch]["exitCode"], 0);
        assert_eq!(reports[branch]["report"]["rules"], serde_json::json!([]));
    }
    let shape = &reports["drop_later_suffix"]["report"]["rules"][0];
    assert_eq!(shape["rule"], "postgres-table-shape");
    assert!(shape["message"]
        .as_str()
        .unwrap()
        .contains("must be uuid, found bigint"));
    let findings = reports["independent_foreign_keys"]["report"]["rules"]
        .as_array()
        .unwrap();
    let targets: Vec<_> = findings
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        [
            "constraint:warps_blue.warps_blue_dye_fk",
            "constraint:wefts_red.wefts_red_dye_fk",
            "constraint:wefts_green.wefts_green_pattern_fk",
            "constraint:wefts_mint.wefts_mint_dye_fk",
        ]
    );
}

#[test]
fn postgres_supplement_nested_view_order_check_json_snapshot() {
    let root = fixture().join("nested-view-order");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_supplement_nested_view_order",
        &[
            ("matching", root.clone(), root.join(".no-mistakes.yml")),
            ("different_slot", root.clone(), root.join("drift.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["matching"]["exitCode"], 0);
    assert_eq!(reports["different_slot"]["exitCode"], 1);
}
