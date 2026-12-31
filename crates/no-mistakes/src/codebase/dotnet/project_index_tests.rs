use super::*;
use crate::codebase::dependencies::graph::LinkedInputs;
use crate::codebase::dotnet::{linked_items, project_static};

#[test]
fn linked_compile_membership_preserves_owner_and_direct_members() {
    let root =
        normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/tests-plan-from-git-diff/linked-target/native-inputs/ownership",
        ));
    let alias = root.join("alias");
    let dir = root.join("a");
    let links = LinkedInputs {
        root: root.clone(),
        links: [(alias.clone(), dir.clone())].into_iter().collect(),
        directory_links: [alias.clone()].into_iter().collect(),
        skip: Vec::new(),
    };
    let names = ["Item.cs", "Both.cs", "Removed.cs", "Other.cs"];
    let files = names.map(|name| dir.join(name));
    let visible = files.iter().map(PathBuf::as_path).collect();
    let mut candidates = files.to_vec();
    candidates.extend(names.map(|name| alias.join(name)));
    let mut projects = BTreeMap::new();
    let owner = dir.join("Owner.csproj");
    let reader = root.join("z/Reader.csproj");
    for path in [&owner, &reader] {
        let xml = std::fs::read_to_string(path).unwrap();
        let mut facts = project_static::parse_with_sources(path, &xml, &candidates, &visible, None);
        linked_items::project_links(&mut facts, &visible, &links);
        projects.insert(path.clone(), facts);
    }
    let index = project_index(&projects);
    assert_eq!(index[&files[0]], owner);
    assert_eq!(index[&files[1]], reader);
    let facts = &projects[&reader];
    assert_eq!(facts.build_inputs, [files[0].clone()].into_iter().collect());
    assert!(facts.item_links.contains(&alias));
    assert!(facts.uncertain_removed_files.contains(&files[2]));
    assert!(facts.widened_compile_files.contains(&files[3]));
    assert!(facts.speculative_files.contains(&files[3]));
}
