use super::{LinkedInputs, LinkedResolverScope, LinkedVisible};
use crate::codebase::ts_resolver::{ResolverCacheScopeKey, TsConfig, VisiblePathLookup};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct CountedInventory {
    file: PathBuf,
    copies: AtomicUsize,
}

impl VisiblePathLookup for CountedInventory {
    fn contains_visible(&self, path: &Path) -> bool {
        path == self.file
    }

    fn visible_len(&self) -> usize {
        1
    }

    fn visible_cache_key(&self) -> Vec<PathBuf> {
        self.copies.fetch_add(1, Ordering::Relaxed);
        vec![self.file.clone()]
    }
}

#[test]
fn linked_resolver_scopes_do_not_copy_inventory_per_config() {
    let root = crate::test_support::fixture_root("linked-scope");
    let inventory = Arc::new(CountedInventory {
        file: root.join("lib/value.ts"),
        copies: AtomicUsize::new(0),
    });
    let mut links = crate::fx::fx_map();
    for name in ["outer", "shared/nested", "direct"] {
        let path = root.join(name);
        // Git may check links out as text on Windows.
        let target = std::fs::read_link(&path)
            .unwrap_or_else(|_| PathBuf::from(std::fs::read_to_string(&path).unwrap()));
        links.insert(
            path.clone(),
            crate::codebase::ts_resolver::normalize_path(&path.parent().unwrap().join(target)),
        );
    }
    let inputs = Arc::new(LinkedInputs {
        root: root.clone(),
        directory_links: links.keys().cloned().collect(),
        links,
        skip: Vec::new(),
    });
    let scope = || {
        LinkedResolverScope::new(LinkedVisible {
            ordinary: inventory.clone(),
            inputs: inputs.clone(),
        })
    };
    let lookup = scope();
    for alias in ["outer/nested/value.ts", "direct/value.ts"] {
        assert!(lookup.contains_visible(&root.join(alias)));
    }
    assert!(!lookup.contains_visible(&root.join("outer/nested/missing.ts")));
    let key = |lookup: &LinkedResolverScope, dir| {
        ResolverCacheScopeKey::for_lookup(
            &TsConfig {
                dir,
                ..Default::default()
            },
            Some(lookup),
            None,
            &[],
        )
    };
    for i in 0..32 {
        let dir = root.join(i.to_string());
        assert_eq!(key(&lookup, dir.clone()), key(&lookup, dir));
    }
    assert_ne!(key(&lookup, root.clone()), key(&scope(), root.clone()));
    assert_eq!(inventory.copies.load(Ordering::Relaxed), 0);

    // Explicit inventory requests still return the ordinary files exactly once.
    assert_eq!(lookup.visible_len(), 1);
    assert_eq!(lookup.visible_cache_key(), vec![inventory.file.clone()]);
    assert_eq!(inventory.copies.load(Ordering::Relaxed), 1);
}
