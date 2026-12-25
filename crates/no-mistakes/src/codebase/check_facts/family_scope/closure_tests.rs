#[cfg(unix)]
mod unix {
    use super::super::*;
    use crate::codebase::ts_source::FileInventory;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn unreadable_file_widens_closure_to_all_while_missing_file_continues() {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/unreadable-vite-config");
        let copy = crate::test_support::materialize_saved_fixture(&src);
        let root = copy.path().canonicalize().unwrap();
        let entry = root.join("src/entry.ts");
        let helper = root.join("src/helper.ts");
        let extra = root.join("vite.config.ts");
        let missing = root.join("src/missing.ts");
        let files = vec![entry.clone(), helper.clone(), extra];
        let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));

        let with_missing = with_import_closure(&root, &files, &sources, BTreeSet::from([missing]));
        assert!(matches!(with_missing, FamilyPathScope::Only(_)));

        std::fs::set_permissions(&entry, std::fs::Permissions::from_mode(0o000)).unwrap();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let widened =
                with_import_closure(&root, &files, &sources, BTreeSet::from([entry.clone()]));
            assert!(matches!(widened, FamilyPathScope::All));
        }));
        std::fs::set_permissions(&entry, std::fs::Permissions::from_mode(0o644)).unwrap();
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
    }
}
