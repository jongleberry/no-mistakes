//! SQL fragments handed to a helper of another module. Each fixture line that
//! writes a lock ends in `// LOCK`, and each unresolved call in `// GAP`.

use super::super::check_json_snapshot::{assert_saved_fixture, rules_path};
use no_mistakes::postgres_lock_inventory::{
    run, LockInventoryReport, PostgresLockInventoryOptions,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

type Marks = BTreeSet<(String, usize)>;

fn fixture(name: &str) -> PathBuf {
    rules_path("postgres-lock-inventory", "fixture", name)
}

fn report(root: &Path, config: &str) -> LockInventoryReport {
    run(&PostgresLockInventoryOptions {
        root: root.to_path_buf(),
        config: Some(config.into()),
        write_baseline: false,
    })
    .unwrap()
}

fn marked(root: &Path, files: &[&str], mark: &str) -> Marks {
    let mut marks = Marks::new();
    for file in files {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        for (index, line) in source.lines().enumerate() {
            if line.trim_end().ends_with(mark) {
                marks.insert((file.to_string(), index + 1));
            }
        }
    }
    marks
}

fn assert_marked(root: &Path, config: &str, files: &[&str]) {
    let report = report(root, config);
    let json = serde_json::to_value(&report).unwrap();
    let lines = |key: &str| -> Marks {
        json[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                (
                    entry["file"].as_str().unwrap().to_string(),
                    entry["line"].as_u64().unwrap() as usize,
                )
            })
            .collect()
    };
    assert_eq!(lines("sites"), marked(root, files, "// LOCK"), "{config}");
    assert_eq!(
        lines("unanalyzed"),
        marked(root, files, "// GAP"),
        "{config}"
    );
}

const APPLICATION: [&str; 2] = ["src/read.mts", "src/save.mts"];

#[test]
fn file_backed_sql_preserves_locks_and_unresolved_reads() {
    // No sqlInclude: only tracing the executor argument can reveal this lock.
    let root = fixture("file-backed");
    let files = [
        "src/use.mts",
        "src/other.mts",
        "src/alias.mts",
        "src/shadow.mts",
    ];
    assert_marked(&root, ".no-mistakes.yml", &files);
    assert_saved_fixture(
        "postgres_lock_inventory_file_backed",
        &[("file-backed", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn a_fragment_given_to_an_imported_helper_is_read() {
    let root = fixture("imported-fragments");
    let mut files = APPLICATION.to_vec();
    files.extend([
        "src/aliases.mts",
        "src/defaults.mts",
        "src/forms.mts",
        "src/forwarded.mts",
        "src/given.mts",
        "src/given-branches.mts",
        "src/given-breaks.mts",
        "src/given-callbacks.mts",
        "src/given-constants.mts",
        "src/given-globals.mts",
        "src/given-leaving-try.mts",
        "src/given-table.mts",
        "src/kept.mts",
        "src/skipped.mts",
        "src/statements.mts",
        "src/unknown.mts",
    ]);
    assert_marked(&root, ".no-mistakes.yml", &files);
}

/// The helper modules only supply facts, so narrowing the rule to its callers
/// keeps their locks and drops everything else.
#[test]
fn narrowing_keeps_the_locks_of_the_files_that_stay() {
    let root = fixture("imported-fragments");
    assert_marked(&root, "project.yml", &APPLICATION);
    assert_marked(
        &root,
        "given.yml",
        &["src/given.mts", "src/given-table.mts"],
    );
    assert_marked(
        &root,
        "issue-9236.yml",
        &[
            "src/given-leaving-try.mts",
            "src/given-callbacks.mts",
            "src/given-globals.mts",
        ],
    );
    assert_marked(
        &root,
        "issue-9284.yml",
        &["src/given-breaks.mts", "src/given-constants.mts"],
    );
    let issue_sites = report(&root, "issue-9236.yml").sites;
    let unique: BTreeSet<_> = issue_sites
        .iter()
        .map(|site| (site.file.as_str(), site.line))
        .collect();
    assert_eq!(issue_sites.len(), unique.len(), "duplicate lock site");
    assert_marked(&root, "skipped.yml", &["src/skipped.mts"]);
    let mut files = APPLICATION.to_vec();
    files.push("src/forms.mts");
    assert_marked(&root, "exclude-helpers.yml", &files);
}

#[test]
fn a_tag_that_splices_fragments_never_hides_an_unknown_one() {
    let root = fixture("imported-fragments-inline-tag");
    let files = ["src/constant-uses.mts", "src/uses.mts"];
    assert_marked(&root, ".no-mistakes.yml", &files);
}

#[test]
fn imported_reads_preserve_the_holder_only_when_every_call_is_a_reader() {
    let root = fixture("imported-reader-chain");
    assert_marked(&root, ".no-mistakes.yml", &["src/read.mts"]);
    assert_saved_fixture(
        "imported_reader_chain",
        &[(
            "imported-reader-chain",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn a_fragment_held_in_a_variable_reaches_an_imported_helper() {
    let root = fixture("imported-fragments-variable-holders");
    assert_marked(
        &root,
        ".no-mistakes.yml",
        &[
            "src/uses.mts",
            "src/plain-uses.mts",
            "src/same-file.mts",
            "src/spread-uses.mts",
            "src/silent-forms.mts",
            "src/forms/spread-twins.mts",
            "src/reuse.mts",
            "src/forms/object-inline.mts",
            "src/forms/object-variable.mts",
            "src/forms/copied.mts",
            "src/forms/destructured.mts",
            "src/forms/conditional-object.mts",
            "src/forms/conditional-value.mts",
            "src/forms/reassigned.mts",
            "src/forms/shadowed.mts",
            "src/forms/spread-destructured.mts",
            "src/forms/aliased-mutation.mts",
            "src/forms/copied-property.mts",
            "src/forms/round-four.mts",
            "src/forms/round-five.mts",
            "src/forms/round-six.mts",
            "src/forms/round-seven.mts",
            "src/forms/round-eight.mts",
            "src/forms/round-nine.mts",
            "src/forms/round-ten.mts",
            "src/forms/round-eleven.mts",
            "src/forms/round-twelve.mts",
            "src/forms/round-thirteen.mts",
            "src/forms/round-fourteen.mts",
            "src/forms/round-fifteen.mts",
            "src/forms/round-sixteen.mts",
            "src/forms/round-seventeen.mts",
            "src/forms/round-eighteen.mts",
            "src/forms/round-nineteen.mts",
            "src/forms/round-twenty.mts",
            "src/forms/round-twenty-one.mts",
            "src/forms/round-twenty-two.mts",
            "src/forms/round-twenty-three.mts",
            "src/forms/round-twenty-four.mts",
            "src/forms/round-twenty-five.mts",
            "src/forms/round-twenty-six.mts",
            "src/forms/round-twenty-seven.mts",
            "src/forms/round-twenty-eight.mts",
            "src/forms/round-twenty-nine.mts",
            "src/forms/round-thirty.mts",
            "src/forms/round-thirty-one.mts",
            "src/forms/round-thirty-two.mts",
            "src/forms/round-thirty-three.mts",
            "src/forms/round-thirty-four.mts",
            "src/forms/round-thirty-five.mts",
            "src/forms/round-thirty-six.mts",
            "src/forms/round-thirty-seven.mts",
            "src/forms/round-thirty-eight.mts",
            "src/forms/round-thirty-nine.mts",
            "src/forms/round-forty.mts",
            "src/forms/round-forty-one.mts",
            "src/forms/round-forty-two.mts",
            "src/forms/round-forty-three.mts",
            "src/forms/round-forty-four.mts",
            "src/forms/round-forty-six.mts",
            "src/forms/round-forty-eight.mts",
            "src/forms/round-forty-nine.mts",
            "src/forms/round-fifty.mts",
            "src/forms/round-fifty-four.mts",
            "src/forms/round-fifty-five.mts",
            "src/forms/round-fifty-six.mts",
            "src/forms/round-fifty-seven.mts",
        ],
    );
}

#[test]
fn same_file_conditional_and_spread_arguments_are_read_or_unresolved() {
    let root = fixture("same-file-fragment-args");
    assert_marked(&root, ".no-mistakes.yml", &["src/uses.mts"]);
    let inventory = report(&root, ".no-mistakes.yml");
    let conditional = inventory
        .sites
        .iter()
        .filter(|site| site.file == "src/uses.mts" && site.line == 26)
        .collect::<Vec<_>>();
    assert_eq!(conditional.len(), 2, "{conditional:?}");
    assert!(
        conditional.iter().all(|site| site.category == "for-update"),
        "{conditional:?}"
    );
}

#[test]
fn same_file_fragment_args_check_output_is_reviewed() {
    let root = fixture("same-file-fragment-args");
    assert_saved_fixture(
        "same_file_fragment_args",
        &[(
            "same-file-fragment-args",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn helper_argument_matrix_check_output_is_reviewed() {
    let root = fixture("helper-argument-matrix");
    assert_saved_fixture(
        "helper_argument_matrix",
        &[(
            "helper-argument-matrix",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn an_imported_constant_in_a_template_hole_is_read_or_unresolved() {
    let root = fixture("imported-constant-holes");
    assert_marked(
        &root,
        ".no-mistakes.yml",
        &["src/uses.mts", "src/twins.mts", "src/export-uses.mts"],
    );
}

#[test]
fn an_imported_fragment_reports_its_lock_strength_and_wait_policy() {
    let report = report(&fixture("imported-fragments"), "project.yml");
    let json = serde_json::to_string_pretty(&report).unwrap();
    insta::assert_snapshot!("imported_fragments", json);
}

#[test]
fn exported_properties_keep_only_the_selected_fragment_subtree() {
    for name in [
        "fragment-properties",
        "namespace-default-value",
        "fragment-arguments",
        "ordinary-helper-values",
        "fragment-call-writes",
    ] {
        assert_marked(&fixture(name), ".no-mistakes.yml", &["src/use.mts"]);
    }
}

#[test]
fn multiline_workspace_fragments_keep_locks_and_open_arguments_stay_unanalyzed() {
    assert_marked(
        &fixture("workspace-template"),
        ".no-mistakes.yml",
        &["packages/app/direct.mts"],
    );
}

#[test]
fn delegated_returns_and_fixed_helpers_preserve_fragment_arguments() {
    let root = fixture("delegated-returns");
    assert_marked(&root, ".no-mistakes.yml", &["src/uses.mts"]);
    assert_saved_fixture(
        "delegated_returns",
        &[(
            "delegated-returns",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn fixed_helpers_keep_ordinary_binds_beside_imported_scalars() {
    assert_marked(
        &fixture("ordinary-binds"),
        ".no-mistakes.yml",
        &["src/uses.mts"],
    );
}

#[test]
fn local_writes_keep_unknown_fields_unresolved_and_plain_binds_quiet() {
    for name in ["writer-loop", "writer-sources"] {
        assert_marked(&fixture(name), ".no-mistakes.yml", &["src/use.mts"]);
    }
    assert_marked(
        &fixture("writer-untagged"),
        ".no-mistakes.yml",
        &["src/use.mts", "src/inline.mts"],
    );
    assert_marked(
        &fixture("writer-binds"),
        ".no-mistakes.yml",
        &["src/uses.mts"],
    );
}

#[test]
fn shared_choice_arguments_keep_the_control_lock() {
    assert_marked(
        &fixture("shared-choices"),
        ".no-mistakes.yml",
        &["src/use.mts"],
    );
}

#[test]
fn shared_writer_arguments_keep_the_control_lock() {
    assert_marked(
        &fixture("shared-writers"),
        ".no-mistakes.yml",
        &["src/use.mts"],
    );
}

#[test]
fn writer_reports_preserve_lock_categories_and_gap_reasons() {
    for name in [
        "writer-loop",
        "writer-sources",
        "writer-binds",
        "writer-untagged",
        "writer-reads",
        "writer-rows",
        "writer-values",
        "writer-lookups",
        "shared-writers",
    ] {
        let inventory = report(&fixture(name), ".no-mistakes.yml");
        insta::assert_snapshot!(name, serde_json::to_string_pretty(&inventory).unwrap());
    }
}

#[test]
fn written_imports_reach_indirect_helper_arguments_with_or_without_a_tag() {
    assert_marked(
        &fixture("writer-reads"),
        ".no-mistakes.yml",
        &[
            "src/tagged.mts",
            "src/untagged.mts",
            "src/isolated.mts",
            "src/order.mts",
            "src/receivers.mts",
        ],
    );
}

#[test]
fn query_row_writes_only_expose_fragments_in_the_selected_field() {
    assert_marked(
        &fixture("writer-rows"),
        ".no-mistakes.yml",
        &[
            "src/write_after.mts",
            "src/tagged.mts",
            "src/untagged.mts",
            "src/nested.mts",
            "src/nested-tagged.mts",
            "src/aliases.mts",
            "src/aliases-tagged.mts",
            "src/ordinary.mts",
            "src/ordinary-tagged.mts",
            "src/pairs.mts",
            "src/pairs-tagged.mts",
            "src/method.mts",
            "src/setters.mts",
            "src/calls.mts",
        ],
    );
}

#[test]
fn imported_data_binds_but_fragment_alternatives_stay_visible() {
    assert_marked(
        &fixture("writer-values"),
        ".no-mistakes.yml",
        &["src/use.mts", "src/fragments.mts"],
    );
}

#[test]
fn imported_lookups_bind_data_and_keep_returned_fragments_visible() {
    assert_marked(
        &fixture("writer-lookups"),
        ".no-mistakes.yml",
        &["src/use.mts", "src/risk.mts"],
    );
}

#[test]
fn imported_local_data_survives_callbacks_and_iteration() {
    let root = fixture("bind-parcels");
    assert_marked(&root, ".no-mistakes.yml", &["src/risk.mts"]);
    assert_saved_fixture("parcel_bindings", &[("calls", root, "rules.yml".into())]);
}

#[test]
fn executor_rows_bind_in_registered_callbacks() {
    assert_saved_fixture(
        "crate_bindings",
        &[("calls", fixture("bind-crates"), ".no-mistakes.yml".into())],
    );
}

#[test]
fn generated_binds_and_selected_query_columns_survive_setup_calls() {
    assert_saved_fixture(
        "ticket_bindings",
        &[("calls", fixture("bind-tickets"), ".no-mistakes.yml".into())],
    );
}

#[test]
fn query_row_calls_keep_sql_fragments_out_of_bound_ids() {
    let root = fixture("row-calls");
    for (config, file) in [
        ("before.yml", "src/before.mts"),
        ("after.yml", "src/after.mts"),
    ] {
        assert_marked(&root, config, &[file]);
        let inventory = report(&root, config);
        insta::assert_snapshot!(
            format!("row-calls-{config}"),
            serde_json::to_string_pretty(&inventory).unwrap()
        );
    }
}

#[path = "cli_postgres_lock_inventory_static_append.rs"]
mod static_append;
