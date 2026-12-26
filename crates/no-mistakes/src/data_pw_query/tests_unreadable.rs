#[cfg(unix)]
mod unix {
    use super::super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn unreadable_source_is_listed_in_incomplete_files_and_skipped_when_excluded() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/data-pw/unreadable-source");
        let source = base.join("fixture");
        let clean_root = base.join("clean").canonicalize().unwrap();
        let copy = crate::test_support::materialize_saved_fixture(&source);
        let root = copy.path().canonicalize().unwrap();
        let locked = root.join("app/locked.tsx");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&locked).is_ok() {
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
            return;
        }

        let result = std::panic::catch_unwind(|| {
            let both = run(&root, None, "checkout", &[], &[], &DataPwInclude::default()).unwrap();
            let src_files: Vec<&str> = both
                .source
                .as_ref()
                .unwrap()
                .iter()
                .map(|h| h.file.as_str())
                .collect();
            assert_eq!(src_files, vec!["app/ok.tsx"]);
            assert_eq!(both.test.as_ref().unwrap().len(), 1);
            assert_eq!(
                both.incomplete_files.len(),
                1,
                "{:?}",
                both.incomplete_files
            );
            assert_eq!(both.incomplete_files[0].file, "app/locked.tsx");
            assert_eq!(both.incomplete_files[0].reason, "operational-error");

            let test_only = run(
                &root,
                None,
                "checkout",
                &[],
                &[],
                &DataPwInclude {
                    source: false,
                    test: true,
                },
            )
            .unwrap();
            assert!(test_only.incomplete_files.is_empty());
        });

        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }

        let clean = run(
            &clean_root,
            None,
            "checkout",
            &[],
            &[],
            &DataPwInclude::default(),
        )
        .unwrap();
        assert!(clean.incomplete_files.is_empty());
        let json = serde_json::to_value(&clean).unwrap();
        assert!(json.get("incompleteFiles").is_none());
    }
}
