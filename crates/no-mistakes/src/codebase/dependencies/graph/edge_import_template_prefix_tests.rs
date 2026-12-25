use super::{GraphFiles, TemplatePathIndex};
use std::path::PathBuf;

#[test]
fn template_path_index_binary_searches_visible_and_indexable_prefixes() {
    let files = GraphFiles::from_files(vec![
        PathBuf::from("/r/src/ui/button.tsx"),
        PathBuf::from("/r/src/content/hello.mdx"),
        PathBuf::from("/r/src/app.ts"),
    ]);
    let index = TemplatePathIndex::new(&files);
    assert!(index.has_visible_prefix("/r/src/content/", "/r/src/app.ts"));
    assert!(!index.has_indexable_prefix("/r/src/content/", "/r/src/app.ts"));
    assert!(index.has_indexable_prefix("/r/src/ui/", "/r/src/app.ts"));
    assert!(!index.has_visible_prefix("/r/src/ui/", "/r/src/ui/button.tsx"));
    assert!(!index.has_visible_prefix("/r/missing/", "/r/src/app.ts"));
}
