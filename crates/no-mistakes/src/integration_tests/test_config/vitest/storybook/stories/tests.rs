use super::*;

#[test]
fn object_entry_files_with_dot_slash_select_stories_below_root() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/vitest-storybook-object-dir/fixture"),
    );
    let dir = root.join(".storybook");
    let main = dir.join("main.ts");
    let source = std::fs::read_to_string(&main).unwrap();
    let (globs, incomplete) =
        crate::integration_tests::runner_config::with_program(&main, &source, |program, source| {
            patterns(program, source, &dir, &root)
        })
        .unwrap();
    assert!(!incomplete);
    assert_eq!(globs, [r"\[ui\]/*.stories.ts", "packages/*.stories.ts"]);
    let filter = crate::integration_tests::project_config::build_globset(&globs).unwrap();
    let story = "packages/button.stories.ts";
    assert!(root.join(story).is_file());
    assert!(filter.is_match(story));
}
