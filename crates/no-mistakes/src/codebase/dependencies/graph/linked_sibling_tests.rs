use super::{fx_map, LinkedInputs};
use std::path::PathBuf;

#[test]
fn sibling_routes_survive_one_outer_link_without_multiplying_cycles() {
    let root = PathBuf::from("/repo");
    let real = root.join("real");
    let container = root.join("container");
    let mut links = fx_map();
    links.insert(root.join("outer"), container.clone());
    for index in 0..64 {
        links.insert(container.join(format!("link{index}")), real.clone());
        links.insert(root.join(format!("loop{index}")), root.clone());
    }
    let inputs = LinkedInputs {
        root: root.clone(),
        directory_links: links.keys().cloned().collect(),
        links,
        skip: Vec::new(),
    };
    let aliases = inputs.directory_aliases(&real.join("input.ts"));
    for index in 0..64 {
        let suffix = format!("link{index}/input.ts");
        assert!(aliases.contains(&container.join(&suffix)));
        assert!(aliases.contains(&root.join("outer").join(suffix)));
    }
    assert!(aliases.len() <= 2 * inputs.directory_links.len());
}
