use super::super::unit_tests::include_config_directory_fixture;
use super::super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingSources {
    aliases: AtomicUsize,
    walks: AtomicUsize,
}

impl crate::source_access::SourceAccess for CountingSources {
    fn read_path(&self, path: &Path) -> crate::source_access::SourceReadOutcome {
        crate::source_access::read_prepared_or_open(None, path)
    }

    fn read_source_path(&self, path: &Path) -> crate::source_access::SourceReadOutcome {
        crate::source_access::read_prepared_or_open(None, path)
    }

    fn parse_json_path(&self, path: &Path) -> crate::source_access::JsonParseOutcome {
        let text = crate::source_access::read_prepared_or_open(None, path)
            .map_err(crate::source_access::DocumentLoadError::Io)?;
        jsonc_parser::parse_to_serde_value(&text, &jsonc_parser::ParseOptions::default())
            .map(|value: Option<serde_json::Value>| {
                std::sync::Arc::new(value.unwrap_or(serde_json::Value::Null))
            })
            .map_err(|error| {
                crate::source_access::DocumentLoadError::Io(std::sync::Arc::new(
                    std::io::Error::new(std::io::ErrorKind::InvalidData, error),
                ))
            })
    }

    fn has_directory_links(&self) -> bool {
        false
    }

    fn project_linked_walk(&self, _path: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
        self.walks.fetch_add(1, Ordering::Relaxed);
        (Vec::new(), Vec::new())
    }

    fn linked_visible_aliases(&self) -> &[crate::source_access::LinkedDirectoryAlias] {
        self.aliases.fetch_add(1, Ordering::Relaxed);
        &[]
    }
}

#[test]
fn catalog_builder_skips_linked_alias_lookups_without_directory_links() {
    let root = include_config_directory_fixture();
    let visible = vec![
        root.join("tsconfig.json"),
        root.join("src/entry.ts"),
        root.join("src/nested/value.ts"),
    ];
    let sources = CountingSources {
        aliases: AtomicUsize::new(0),
        walks: AtomicUsize::new(0),
    };
    let _catalog = CatalogBuilder::new(
        &root,
        std::slice::from_ref(&root),
        &visible,
        Some(&sources),
        None,
    )
    .with_visible_covering_ownership()
    .build();
    assert_eq!(sources.aliases.load(Ordering::Relaxed), 0);
    assert_eq!(sources.walks.load(Ordering::Relaxed), 0);
}
