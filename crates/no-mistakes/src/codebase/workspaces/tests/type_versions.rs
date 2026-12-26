use super::super::load_indexed_from_files;
use crate::codebase::ts_source::discover_visible_paths;
use crate::codebase::workspace_resolution::{TypeVersions, WorkspaceLoadKind};
use no_mistakes_ts_analysis::source_access::{JsonParseOutcome, SourceAccess, SourceReadOutcome};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct InstalledCompiler(PathBuf);

impl SourceAccess for InstalledCompiler {
    fn read_path(&self, path: &Path) -> SourceReadOutcome {
        std::fs::read_to_string(path)
            .map(Arc::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> SourceReadOutcome {
        self.read_path(path)
    }

    fn parse_json_path(&self, path: &Path) -> JsonParseOutcome {
        assert_eq!(path, self.0.join("node_modules/typescript/package.json"));
        let manifest = self.read_path(&self.0.join("compiler.json")).unwrap();
        Ok(Arc::new(serde_json::from_str(&manifest).unwrap()))
    }
}

#[test]
fn installed_consumer_compiler_selects_a_declaration_without_changing_runtime_loads() {
    let root = crate::codebase::ts_resolver::normalize_path(&super::saved_workspace_fixture(
        "types-versions-unknown",
    ));
    let files = discover_visible_paths(&root);
    let map = load_indexed_from_files(&root, &files).unwrap();
    let visible: HashSet<_> = files.into_iter().collect();
    let sources = InstalledCompiler(root.clone());
    let dir = root.join("modules/reef");
    let manifest = sources.read_path(&dir.join("package.json")).unwrap();
    let mut versions = TypeVersions::default();
    versions.add_package(&dir, &serde_json::from_str(&manifest).unwrap());
    versions.add_consumer(&root, &sources);
    let map = map.with_type_versions(versions);
    let reader = root.join("reader.test.ts");
    let resolve =
        |kind| map.resolve_specifier_from_file_visible_for_load("reef", &reader, &visible, kind);
    assert_eq!(
        resolve(WorkspaceLoadKind::Type),
        Some(dir.join("modern/index.d.ts"))
    );
    assert_eq!(
        resolve(WorkspaceLoadKind::Import),
        Some(dir.join("index.d.ts"))
    );
    assert!(map.version_candidates(&reader, "reef").is_empty());
}
