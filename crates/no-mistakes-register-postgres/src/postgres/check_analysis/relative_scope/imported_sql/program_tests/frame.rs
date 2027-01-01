use super::*;

#[test]
fn frame_call_fails_on_depth_cycles_and_cached_failure() {
    let path = PathBuf::from("/mod.mts");
    let mut files = FileIdMap::default();
    files.insert(path.clone(), CheckFileFacts::default());
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let resolve = |_specifier: &str, _from: &std::path::Path| -> Option<PathBuf> { None };

    {
        let bindings =
            crate::postgres::check_analysis::relative_scope::imported_sql::locate::BindingFiles(
                &files,
            );
        let locator = Locator::new(&bindings, resolve);
        let mut shared = Shared::new(&files, locator);
        let mut deep = Frame {
            shared: &mut shared,
            profile: 0,
            options: &options,
            root: path.clone(),
            file: path.clone(),
            depth: MAX_CALL_DEPTH,
            stack: Vec::new(),
        };
        assert!(matches!(deep.call("h", &[], true), Callee::Failed));
    }
    {
        let bindings =
            crate::postgres::check_analysis::relative_scope::imported_sql::locate::BindingFiles(
                &files,
            );
        let locator = Locator::new(&bindings, resolve);
        let mut shared = Shared::new(&files, locator);
        let mut cyclic = Frame {
            shared: &mut shared,
            profile: 0,
            options: &options,
            root: path.clone(),
            file: path.clone(),
            depth: 0,
            stack: vec![(path.clone(), "h".to_string())],
        };
        assert!(matches!(cyclic.call("h", &[], true), Callee::Failed));
    }
    {
        let bindings =
            crate::postgres::check_analysis::relative_scope::imported_sql::locate::BindingFiles(
                &files,
            );
        let locator = Locator::new(&bindings, resolve);
        let mut shared = Shared::new(&files, locator);
        shared.cache.insert(
            (
                0,
                path.clone(),
                path.clone(),
                "h".to_string(),
                Vec::new(),
                true,
            ),
            (None, Default::default(), false),
        );
        let mut cached = Frame {
            shared: &mut shared,
            profile: 0,
            options: &options,
            root: path.clone(),
            file: path.clone(),
            depth: 0,
            stack: Vec::new(),
        };
        assert!(matches!(cached.call("h", &[], true), Callee::Failed));
        // A run that may assume scalars is another entry.
        assert!(matches!(cached.call("h", &[], false), Callee::Unresolved));
    }
}
