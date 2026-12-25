//! Findings name the line to change and the change that clears them.

use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/finding-advice")
        .join(name)
}

#[test]
fn stale_entries_point_at_the_entry_check_json_snapshot() {
    let root = fixture("stale-entries");
    assert_saved_fixture(
        "finding_advice_stale_entries",
        &[
            ("stale", root.clone(), root.join(".no-mistakes.yml")),
            ("clean", root.clone(), root.join("clean.yml")),
        ],
    );
}

#[test]
fn stale_entries_follow_the_file_that_holds_them_check_json_snapshot() {
    let root = fixture("split-config");
    assert_saved_fixture(
        "finding_advice_split_config",
        &[
            // `--config` skips fragments, so this case names no config.
            ("fragments", root.clone(), PathBuf::new()),
            ("aliases", root.clone(), root.join("aliases.yml")),
            ("suppressed", root.clone(), root.join("suppressed.yml")),
        ],
    );
}

#[test]
fn a_disabled_file_hides_its_stale_entries_check_json_snapshot() {
    let root = fixture("disabled-files");
    assert_saved_fixture(
        "finding_advice_disabled_files",
        &[("entries", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn manifest_findings_point_at_the_key_check_json_snapshot() {
    let root = fixture("manifest-lines");
    assert_saved_fixture(
        "finding_advice_manifest_lines",
        &[("lines", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn findings_say_what_to_change_check_json_snapshot() {
    let root = fixture("next-step");
    assert_saved_fixture(
        "finding_advice_next_step",
        &[("advice", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn findings_name_the_exact_place_check_json_snapshot() {
    let root = fixture("exact-places");
    assert_saved_fixture(
        "finding_advice_exact_places",
        &[
            ("places", root.clone(), root.join(".no-mistakes.yml")),
            ("message", root.clone(), root.join("custom-message.yml")),
        ],
    );
}
