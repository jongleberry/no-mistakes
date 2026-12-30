use super::super::{load::prepare_file, tests::fixture_root};
use std::path::Path;

#[test]
fn every_lookup_of_a_view_reuses_one_pass_for_undecided_names() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rust-name-proof/fixture");
    let view = prepare_file(Path::new("crates/tally/src/config.rs"), Some(&root), None)
        .expect("prepare facts")
        .expect("rust view");
    assert!(view.undecided.get().is_none());
    assert!(view.linked_sources.get().is_none());

    let live = view.reference_files("limit");
    assert!(live.contains(&view.root.join("crates/kiosk/src/factory.rs")));
    let first = view.undecided.get().expect("undecided names");
    let first_linked = view.linked_sources.get().expect("linked sources");

    view.reference_files_from(&view.root.join("crates/tally/src/ledger.rs"), "make");
    assert!(std::ptr::eq(
        first,
        view.undecided.get().expect("reused names")
    ));
    assert!(std::ptr::eq(
        first_linked,
        view.linked_sources.get().expect("reused linked sources")
    ));
}

#[test]
fn multiple_declarations_reuse_the_view_reference_sources() {
    let root = fixture_root();
    let view = prepare_file(Path::new("python/greeter.py"), Some(&root), None)
        .expect("prepare facts")
        .expect("python view");
    assert!(view.linked_sources.get().is_none());

    let live = view.reference_files("Greeter");
    assert_eq!(live.len(), 1);
    assert!(live.contains(&view.root.join("python/caller.py")));
    let linked = view.linked_sources.get().expect("cached sources");

    assert!(view.reference_files("Unused").is_empty());
    assert!(std::ptr::eq(
        linked,
        view.linked_sources.get().expect("reused sources")
    ));
}

#[test]
fn rust_origin_traces_are_only_run_for_reference_queries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rust-binding-paths");
    let file = Path::new("src/parser.rs");
    let count = |view: &super::View| {
        let super::Facts::Lang(facts, project, _) = &view.facts else {
            unreachable!()
        };
        let rust = project(facts);
        assert!(rust.rust_members.values().any(|m| !m.items.uses.is_empty()));
        rust.rust_origin_traces
    };
    let ordinary = prepare_file(file, Some(&root), None).unwrap().unwrap();
    assert_eq!(count(&ordinary), 0);
    let references = super::super::reference_view(file, Some(&root), None, None)
        .unwrap()
        .unwrap();
    assert!(count(&references) > 0);
}

#[test]
fn python_reuses_receiver_matches_without_mixing_same_named_methods() {
    use super::super::python_receivers::method_matches;
    use std::sync::Arc;

    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/symbols/python-receiver-reuse");
    let view = super::super::reference_view(Path::new("meters.py"), Some(&root), None, None)
        .unwrap()
        .unwrap();
    let reader = view.root.join("reader.py");
    let matches = |name| method_matches(&view, name).unwrap().1;
    let first = matches("Meter.read");
    assert_eq!(view.reference_files("Meter.read"), [reader.clone()].into());
    assert!(Arc::ptr_eq(&first, &matches("Meter.read")));
    assert_eq!(first.certain[0].line, 5);
    assert_eq!(first.uncertain[0].line, 9);

    assert!(view.reference_files("Clock.read").is_empty());
    let clock = matches("Clock.read");
    assert!(clock.certain.is_empty());
    assert_eq!(clock.uncertain, first.uncertain);
    assert_eq!(view.reference_files("reset"), [reader].into());
    assert_eq!(matches("Meter.read"), first);
}
