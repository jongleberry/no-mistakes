use super::UnreadUses;
use crate::codebase::queries::lang_refs::load::prepare_file;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn suggested_warnings_narrow_once_and_keep_per_name_answers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/borrowed-rust-files-anywhere/fixture");
    let view = prepare_file(Path::new("crates/host/src/helper.rs"), Some(&root), None)
        .expect("prepare facts")
        .expect("rust view");
    let mut warnings = UnreadUses::new(&view);
    let mut exhaustive = UnreadUses::new(&view);
    let empty = BTreeSet::new();
    let known = view.reference_files("shared");
    let file = &view.abs_file;
    warnings.add_suggestion(file, "lonely", &empty);
    assert!(warnings.restricted.is_none());
    assert!(exhaustive.add(file, "lonely", &empty));
    warnings.add_suggestion(file, "shared", &known);
    exhaustive.add(file, "shared", &known);
    let index = warnings
        .restricted
        .as_ref()
        .expect("both unrestricted includes reported");
    #[cfg(feature = "test-instrumentation")]
    assert_eq!(index.probes.get(), 0);
    let new_warnings =
        warnings
            .facts
            .possible_uses(file, "shared", &known, &warnings.by_name, Some(index));
    assert!(new_warnings.is_empty());
    warnings.add_suggestion(file, "lonely", &empty);
    #[cfg(feature = "test-instrumentation")]
    assert!(warnings.restricted.as_ref().unwrap().probes.get() > 0);
    assert_eq!(warnings.found, exhaustive.found);
    assert!(warnings.add(file, "lonely", &empty));
}
