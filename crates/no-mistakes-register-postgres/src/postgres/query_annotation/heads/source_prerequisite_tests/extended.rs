use super::{failures, prepared, resolve, BTreeSet, Path, PathBuf};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_invocation::RepoPath;

fn fixture_file(root: &Path, name: &str) -> PathBuf {
    RepoPath::resolve_os_path(root, name)
}

#[test]
fn returned_conditional_requires_every_arm_and_keeps_failed_source_demand() {
    let (mut files, root) = prepared();
    let path = fixture_file(&root, "returned-conditional.mts");
    let heads = files[&path]
        .postgres()
        .query_annotation_heads
        .as_ref()
        .unwrap();
    assert_eq!(heads.pending_returned_params.len(), 1);
    assert_eq!(heads.pending_returned_params[0].imports.len(), 2);
    let span = heads.pending_returned_params[0].span;
    assert!(files[&fixture_file(&root, "literal-helper.mts")]
        .postgres()
        .query_annotation_heads
        .as_ref()
        .unwrap()
        .exported_returned_params
        .contains("suffix"));
    let resolver = resolve(&files);
    super::super::super::project(&mut files, resolver);
    let file = &files[&path];
    assert_eq!(
        file.postgres()
            .query_annotation_heads
            .as_ref()
            .unwrap()
            .calls[&span],
        super::super::super::HeadProof::Unproven
    );
    assert_eq!(
        failures(file, 0),
        [fixture_file(&root, "broken.mts")].into_iter().collect()
    );
    assert!(failures(file, 1).is_empty());
}

#[test]
fn unresolved_returned_conditional_imports_abstain_without_source_failures() {
    let (mut files, root) = prepared();
    let path = fixture_file(&root, "returned-conditional.mts");
    let span = files[&path]
        .postgres()
        .query_annotation_heads
        .as_ref()
        .unwrap()
        .pending_returned_params[0]
        .span;
    super::super::super::project(&mut files, |_, _| None);
    let file = &files[&path];
    assert_eq!(
        file.postgres()
            .query_annotation_heads
            .as_ref()
            .unwrap()
            .calls[&span],
        super::super::super::HeadProof::Unproven
    );
    assert!(failures(file, 0).is_empty());
}

#[test]
fn returned_builder_and_async_append_effect_failures_reach_executor_demands() {
    let (mut files, root) = prepared();
    let returned = &files[&fixture_file(&root, "returned.mts")];
    assert_eq!(
        returned
            .postgres()
            .query_annotation_heads
            .as_ref()
            .unwrap()
            .pending_returned_params
            .len(),
        1
    );
    let factory = &files[&fixture_file(&root, "async-factory.mts")];
    assert!(factory
        .postgres()
        .query_annotation_heads
        .as_ref()
        .unwrap()
        .exported_async_returns
        .contains_key("factory"));
    let caller = files[&fixture_file(&root, "async-effects.mts")]
        .postgres()
        .query_annotation_heads
        .as_ref()
        .unwrap();
    assert_eq!(caller.pending_async_returns.len(), 1);
    let resolver = resolve(&files);
    super::super::super::project(&mut files, resolver);
    let expected = BTreeSet::from([fixture_file(&root, "broken.mts")]);
    for name in ["returned", "async-effects"] {
        let file = &files[&fixture_file(&root, &format!("{name}.mts"))];
        assert_eq!(failures(file, 0), expected, "{name}");
        assert!(failures(file, 1).is_empty(), "{name}");
    }
}

#[test]
fn absent_prepared_targets_remain_unproven_without_claiming_a_source_failure() {
    for missing in ["broken.mts", "async-factory.mts"] {
        let (mut files, root) = prepared();
        let target = fixture_file(&root, missing);
        let resolver = resolve(&files);
        files.remove(&target);
        super::super::super::project(&mut files, resolver);
        let owners: &[&str] = if missing == "broken.mts" {
            &[
                "direct",
                "returned",
                "async",
                "async-effects",
                "callback",
                "effect",
            ]
        } else {
            &["async-effects"]
        };
        for name in owners {
            let file = &files[&fixture_file(&root, &format!("{name}.mts"))];
            assert!(failures(file, 0).is_empty(), "{missing}: {name}");
        }
    }
}
