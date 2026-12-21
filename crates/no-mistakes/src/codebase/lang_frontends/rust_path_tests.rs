use super::rust_path::path_attr_mods;
use std::path::Path;

#[test]
fn path_attr_mods_resolve_relative_targets() {
    let file = Path::new("/repo/src/lib.rs");
    let paths = path_attr_mods("#[path = \"alt.rs\"]\nmod alt;", file);
    assert_eq!(paths.len(), 1);
    assert!(paths[0].ends_with("src/alt.rs"));
    assert!(path_attr_mods("mod alt;", file).is_empty());
}
