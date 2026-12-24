#[test]
fn batched_check_reports_untracked_resource_dependencies_like_standalone() {
    // `data/route.json` is untracked but not ignored: it must join the
    // `resource` edges in a batched check exactly as it does in a standalone
    // `check()`. `data/ignored.json` is untracked and gitignored, so it stays
    // out of the inventory in both.
    let fixture = no_mistakes::test_support::materialize_gitignore_fixture(
        "forbidden-dependencies-untracked-resource",
    );
    no_mistakes::test_support::git_init(fixture.path());
    no_mistakes::test_support::git_add_all(fixture.path());
    let output = std::process::Command::new("git")
        .current_dir(fixture.path())
        .args(["rm", "--cached", "--", "data/route.json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(fixture.path().join("data/ignored.json").exists());
    let root = fixture.path();

    let standalone =
        parse_json(crate::check_json_impl(crate::options::test_json_arg(json!({ "root": root }).to_string())).unwrap());
    let aggregate = parse_json(
        analyze_project_json_impl(
            crate::options::test_json_arg(json!({
                "root": root,
                "reports": [{ "type": "check", "id": "check" }]
            })
            .to_string(),)
        )
        .unwrap(),
    );
    let prepared = &aggregate["reports"][0]["result"];

    assert_eq!(prepared, &standalone);
    let findings = standalone["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["rule"] == "forbidden-dependencies")
        .collect::<Vec<_>>();
    assert_eq!(findings.len(), 1, "{standalone}");
    assert_eq!(findings[0]["file"], "src/api.ts");
    assert!(
        findings[0]["message"].as_str().unwrap().contains("data/route.json"),
        "{standalone}"
    );
    assert!(
        !findings[0]["message"].as_str().unwrap().contains("ignored.json"),
        "the gitignored file must stay out of resource edges: {standalone}"
    );
}
