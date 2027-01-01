use super::*;
use crate::codebase::ts_source::FileInventory;
use std::sync::Arc;

#[test]
fn custom_php_skips_trees_only_when_abstract_is_impossible() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/php-custom-discovery/fixture/tests");
    let paths = ["PriceTest.php", "PriceBase.php", "LabelTest.php"].map(|name| root.join(name));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let source = read_frontend_source(&paths[0], &sources).unwrap();
    assert!(!needs_support_tree(&source, true));
    assert!(needs_support_tree(&source, false));

    let custom = [root];
    let [price, base, label] = &paths;
    for (path, support, parsed) in [
        (price, false, false),
        (base, true, true),
        (label, false, true),
    ] {
        assert_eq!(
            role(path, &sources, TestRunner::Php, &custom, true) == Role::Support,
            support,
            "{path:?}"
        );
        assert!(sources.existing_queue_tree(path).is_none(), "{path:?}");
        assert_eq!(sources.has_php_discovery_facts(path), parsed, "{path:?}");
    }

    let fresh = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    for (path, support) in [(price, false), (base, true), (label, false)] {
        assert_eq!(
            role(path, &fresh, TestRunner::Php, &custom, false) == Role::Support,
            support,
            "{path:?}"
        );
        assert!(fresh.existing_queue_tree(path).is_none(), "{path:?}");
        assert!(!fresh.has_php_discovery_facts(path), "{path:?}");
    }
}
