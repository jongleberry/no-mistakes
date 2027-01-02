use super::*;
use crate::codebase::rules::rule_selectors::RuleSelection;

#[test]
fn project_importers_reopen_only_for_export_analysis() {
    use no_mistakes::config::v2::schema::ProjectType;

    let source = fixture("rules/production-exports-only-used-by-tests").join("importer-gaps");
    let copy = crate::test_support::materialize_saved_fixture(&source.join("walk"));
    let root = copy.path().join("app");
    let importer = root.join("web/fixtures/palette.ts");
    for typed in [false, true] {
        let mut config = load_config(&root);
        if typed {
            let web = config.projects.get_mut("web").unwrap();
            web.root = None;
            web.type_ = Some(ProjectType::Nextjs);
        }
        let full = discover_check_file_views(&root, &config, &[], false);
        assert!(full.graph.contains(&importer));
        for (rule, needed) in [
            ("production-exports-only-used-by-tests", true),
            ("test-email-domain-policy", false),
        ] {
            let mut selected = config.clone();
            RuleSelection::parse(&[rule.to_owned()], &[])
                .unwrap()
                .apply_to_config(&root, &mut selected, &[]);
            let views = discover_check_file_views(&root, &selected, &[], false);
            assert_eq!(
                views.graph.contains(&importer),
                needed,
                "{rule} typed={typed}"
            );
            assert!(!views.filesystem.contains(&importer));
        }
    }
}

#[test]
fn ordinary_selection_skips_external_lookup() {
    let root =
        fixture("rules/production-exports-only-used-by-tests").join("importer-gaps/outside/app");
    let mut config = load_config(&root);
    RuleSelection::parse(&["test-email-domain-policy".to_owned()], &[])
        .unwrap()
        .apply_to_config(&root, &mut config, &[]);
    let views = super::super::views::discover_check_file_views_with_absolute_lookup(
        &root,
        &config,
        &[],
        false,
        Some(vec![root.join("src/color.ts")]),
        |base| panic!("unexpected external lookup at {}", base.display()),
    );
    assert_eq!(views.filesystem, [root.join("src/color.ts")]);
}
