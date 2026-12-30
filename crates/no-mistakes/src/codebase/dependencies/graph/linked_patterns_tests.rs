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
