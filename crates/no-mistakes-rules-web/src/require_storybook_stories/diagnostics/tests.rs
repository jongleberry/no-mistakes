use super::super::coverage;
use super::super::findings;
use super::super::tests::{empty_resolver, fixture, same_resolver};
use super::malformed_stories;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use no_mistakes_core::codebase::ts_resolver::normalize_path;

#[test]
fn prepared_story_errors_use_authoritative_causes_and_sources() {
    let root = normalize_path(&fixture("malformed-stories"));
    let story = normalize_path(&root.join("web/stories/Broken.stories.tsx"));
    let disabled =
        normalize_path(&fixture("malformed-selected").join("components/FileDisabled.tsx"));
    let mut shared = no_mistakes_core::codebase::check_facts::collect_check_facts(
        &root,
        vec![story.clone(), disabled.clone()],
        CheckFactPlan {
            storybook: true,
            source: true,
            ..Default::default()
        },
    );
    let stories = std::collections::BTreeSet::from([story.clone()]);
    let causes = [
        (String::new(), "could not be analyzed,"),
        ("  ".into(), "could not be analyzed,"),
        (
            "cause\nprivate detail".into(),
            "could not be analyzed (cause),",
        ),
        (
            format!("failed to read {}: unavailable", story.display()),
            "could not be analyzed (failed to read web/stories/Broken.stories.tsx: unavailable),",
        ),
    ];
    for (cause, expected) in causes {
        std::sync::Arc::get_mut(shared.ts.get_mut(&story).unwrap())
            .unwrap()
            .parse_error = Some(cause.clone());
        let (incomplete, findings) = malformed_stories(&root, &shared, &stories, false);
        assert!(incomplete.is_some());
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains(expected), "{findings:#?}");
        assert!(!findings[0].message.contains("()"));
        assert!(!findings[0].message.contains("private detail"));
        assert!(!findings[0].message.contains(root.to_str().unwrap()));
        assert_eq!(
            shared.ts.get(&story).unwrap().parse_error.as_ref(),
            Some(&cause)
        );
    }
    // The on-disk story has no exemption; prepared text alone is authoritative.
    let source = shared.ts.get(&disabled).unwrap().source.clone();
    std::sync::Arc::get_mut(shared.ts.get_mut(&story).unwrap())
        .unwrap()
        .source = source;
    let (incomplete, findings) = malformed_stories(&root, &shared, &stories, false);
    assert!(incomplete.is_some());
    assert!(findings.is_empty());
    assert_eq!(malformed_stories(&root, &shared, &stories, true).1.len(), 1);
    std::sync::Arc::get_mut(shared.ts.get_mut(&story).unwrap())
        .unwrap()
        .source = None;
    assert_eq!(
        malformed_stories(&root, &shared, &stories, false).1.len(),
        1
    );
}

#[test]
fn malformed_recovered_story_facts_cannot_prove_coverage_or_namespace_errors() {
    let root = normalize_path(&fixture("malformed-stories"));
    let story = normalize_path(&root.join("web/stories/Card.stories.tsx"));
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let mut shared = no_mistakes_core::codebase::check_facts::collect_check_facts(
        &root,
        files,
        CheckFactPlan {
            react: true,
            symbols: true,
            storybook: true,
            source: true,
            ..Default::default()
        },
    );
    let stories = std::collections::BTreeSet::from([story.clone()]);
    let resolver = empty_resolver(&root);
    let keys = coverage::all_react_component_keys(&root, &shared);
    assert!(!coverage::directly_covered_components(
        &root,
        &shared,
        &stories,
        same_resolver(&resolver),
        &keys,
        None
    )
    .is_empty());
    let facts = std::sync::Arc::get_mut(shared.ts.get_mut(&story).unwrap()).unwrap();
    facts.parse_error = Some("recovered parse failure".into());
    facts.storybook.as_mut().unwrap().used_runtime_imports[0].namespace = true;
    assert!(
        findings::namespace_import_findings(&root, &root, &shared, &stories, &resolver).is_empty()
    );
    std::sync::Arc::get_mut(shared.ts.get_mut(&story).unwrap())
        .unwrap()
        .storybook
        .as_mut()
        .unwrap()
        .used_runtime_imports[0]
        .namespace = false;
    assert!(coverage::directly_covered_components(
        &root,
        &shared,
        &stories,
        same_resolver(&resolver),
        &keys,
        None
    )
    .is_empty());
    assert!(!malformed_stories(&root, &shared, &stories, false)
        .1
        .is_empty());
    std::sync::Arc::get_mut(shared.ts.get_mut(&story).unwrap())
        .unwrap()
        .parse_error = None;
    assert!(malformed_stories(&root, &shared, &stories, false)
        .0
        .is_none());
    assert!(
        malformed_stories(&root, &CheckFactMap::default(), &stories, false)
            .0
            .is_none()
    );
}
