use super::{LinkedInputs, LinkedPatterns};
use crate::fx::{fx_map, PathSet};
use globset::GlobBuilder;
use std::path::PathBuf;

#[test]
fn ordered_exclusion_keeps_second_link_to_same_target() {
    let root = PathBuf::from("/repo");
    let link_a = root.join("apps/a/shared");
    let link_b = root.join("apps/b/shared");
    let shared = root.join("shared");
    let mut links = fx_map();
    links.insert(link_a.clone(), shared.clone());
    links.insert(link_b.clone(), shared.clone());
    let mut directory_links = PathSet::default();
    directory_links.insert(link_a.clone());
    directory_links.insert(link_b.clone());
    let inputs = LinkedInputs {
        root: root.clone(),
        links,
        directory_links,
        skip: Vec::new(),
    };
    let include = GlobBuilder::new("apps/**/*.json")
        .literal_separator(false)
        .build()
        .unwrap()
        .compile_matcher();
    let exclude = GlobBuilder::new("apps/a/**")
        .literal_separator(false)
        .build()
        .unwrap()
        .compile_matcher();
    let expressions = vec![
        include.glob().regex().to_owned(),
        exclude.glob().regex().to_owned(),
    ];
    let patterns = LinkedPatterns::new(&inputs, &root, false, &expressions).unwrap();
    let kept: Vec<_> = patterns
        .prefixes()
        .iter()
        .map(|(_, prefix)| prefix.clone())
        .collect();
    assert!(kept.contains(&link_a));
    assert!(kept.contains(&link_b));
    let matches = |alias: &std::path::Path| {
        let rel = alias.strip_prefix(&root).unwrap();
        include.is_match(rel) && !exclude.is_match(rel)
    };
    assert!(patterns.any(&shared.join("x.json"), matches));
}

#[test]
fn directory_aliases_follows_nested_links_and_bounds_cycles() {
    let root = PathBuf::from("/repo");
    let mut links = fx_map();
    let mut directory_links = PathSet::default();
    let mut add = |link: PathBuf, target: PathBuf| {
        links.insert(link.clone(), target);
        directory_links.insert(link);
    };
    let testdata = root.join("pkg/testdata");
    let mid = root.join("mid");
    let mid_sub = mid.join("sub");
    let shared = root.join("shared");
    add(testdata.clone(), mid.clone());
    add(mid_sub.clone(), shared.clone());
    for i in 0..10 {
        add(root.join(format!("loop{i}")), root.clone());
    }
    let inputs = LinkedInputs {
        root: root.clone(),
        links,
        directory_links,
        skip: Vec::new(),
    };
    let aliases = inputs.directory_aliases(&shared.join("x.json"));
    assert!(aliases.contains(&mid_sub.join("x.json")), "{aliases:?}");
    assert!(
        aliases.contains(&testdata.join("sub/x.json")),
        "{aliases:?}"
    );
    // Bounded by 2 * |directory_links|.
    assert!(
        aliases.len() <= 2 * 12,
        "len={}: {aliases:?}",
        aliases.len()
    );
}

#[test]
fn hidden_link_does_not_displace_visible_link_in_linked_patterns() {
    let root = PathBuf::from("/repo");
    let hidden = root.join("links/.hidden");
    let visible = root.join("links/visible");
    let shared = root.join("src");
    let mut links = fx_map();
    links.insert(hidden.clone(), shared.clone());
    links.insert(visible.clone(), shared.clone());
    let mut directory_links = PathSet::default();
    directory_links.insert(hidden.clone());
    directory_links.insert(visible.clone());
    let inputs = LinkedInputs {
        root: root.clone(),
        links,
        directory_links,
        skip: Vec::new(),
    };
    let glob = GlobBuilder::new("links/**/*.js")
        .literal_separator(false)
        .build()
        .unwrap()
        .compile_matcher();
    let patterns =
        LinkedPatterns::new(&inputs, &root, false, &[glob.glob().regex().to_owned()]).unwrap();
    let kept: Vec<_> = patterns
        .prefixes()
        .iter()
        .map(|(_, prefix)| prefix.clone())
        .collect();
    assert!(kept.contains(&hidden), "{kept:?}");
    assert!(kept.contains(&visible), "{kept:?}");
}

#[test]
fn directory_aliases_keeps_distinct_classifier_segments_under_src_root() {
    let root = PathBuf::from("/home/me/src/repo");
    let mut links = fx_map();
    let mut directory_links = PathSet::default();
    let mut add = |link: PathBuf, target: PathBuf| {
        links.insert(link.clone(), target);
        directory_links.insert(link);
    };
    let app_data = root.join("crates/app/data");
    let b_data = root.join("crates/b/data");
    let shared = root.join("shared");
    add(app_data.clone(), b_data.clone());
    add(b_data.join("a"), shared.clone());
    add(b_data.join("fixtures"), shared.clone());
    let inputs = LinkedInputs {
        root,
        links,
        directory_links,
        skip: Vec::new(),
    };
    let aliases = inputs.directory_aliases(&shared.join("x.json"));
    assert!(
        aliases.contains(&app_data.join("fixtures/x.json")),
        "{aliases:?}"
    );
}

#[test]
fn inventory_aliases_sort_links_once_and_keep_file_order() {
    let root = PathBuf::from("/repo");
    let shared = root.join("shared");
    let link = root.join("alias");
    let mut links = fx_map();
    links.insert(link.clone(), shared.clone());
    let inputs = LinkedInputs {
        root,
        links,
        directory_links: [link.clone()].into_iter().collect(),
        skip: Vec::new(),
    };
    let files = [shared.join("z.py"), shared.join("a.py")];
    super::probe::DIRECTORY_SORTS.set(0);
    let aliases: Vec<_> = inputs.aliases_for_files(&files).collect();
    assert_eq!(aliases, [link.join("z.py"), link.join("a.py")]);
    assert_eq!(super::probe::DIRECTORY_SORTS.get(), 1);
}

#[test]
fn pytest_plugins_defer_link_expansion_until_a_file_needs_it() {
    use crate::codebase::test_discovery::python_layout::PythonLayout;
    use crate::codebase::ts_source::VisiblePathSnapshot;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(
            "../../test-cases/tests-plan-from-git-diff/linked-target/native-inputs/testpaths-child",
        )
        .canonicalize()
        .unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let link = root.join("alias");
    let target = root.join("real");
    sources
        .plan_links
        .set(
            LinkedInputs {
                root: root.clone(),
                links: [(link.clone(), target.clone())].into_iter().collect(),
                directory_links: [link.clone()].into_iter().collect(),
                skip: Vec::new(),
            }
            .into(),
        )
        .unwrap();
    let layout = PythonLayout::new(&root, &sources);
    let before = super::probe::DIRECTORY_SORTS.get();
    assert!(layout.configured_plugins().is_empty());
    assert_eq!(super::probe::DIRECTORY_SORTS.get(), before);
    for _ in 0..2 {
        let mut crossed = Vec::new();
        layout.add_testpath_links(&target.join("test_item.py"), &mut crossed);
        assert_eq!(crossed, std::slice::from_ref(&link));
    }
    assert_eq!(super::probe::DIRECTORY_SORTS.get(), before + 1);
}
