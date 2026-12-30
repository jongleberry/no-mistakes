use super::*;

// Filename discovery can also produce an unconfigured target for these files.
// Keep the configured root on the target to exercise the ancestor lookup.
#[test]
fn minitest_load_paths_for_targets_rooted_in_test_directories() {
    for (fixture, layout, suite, rel, base) in [
        (
            "minitest-load-paths",
            "test-root",
            "gem/test",
            "gem/test/sum_test.rb",
            "gem/",
        ),
        (
            "minitest-load-paths",
            "inside-test",
            "gem/test/unit",
            "gem/test/unit/sum_test.rb",
            "gem/",
        ),
        ("minitest-prefix", "", "test", "test/example_test.rb", ""),
    ] {
        let root = fixture_root(fixture).join(layout);
        assert!(root.join(rel).is_file());
        let target = targets::target_for(TestRunner::Rails, Some(suite), false, None, rel);
        let mut targets = BTreeSet::from([target]);
        minitest_commands(&root, rel, &mut targets);
        let command = &targets.first().unwrap().base_command;
        assert_eq!(command[0], "ruby", "{suite}");
        assert_eq!(command[1], format!("-I{base}lib"), "{suite}");
        assert_eq!(command[2], format!("-I{base}test"), "{suite}");
    }
}
