use crate::codebase::ts_resolver::VisiblePathLookup;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn union_visible_deduplicates_and_prefers_base_aliases() {
    let a = PathBuf::from("/demo/a.ts");
    let b = PathBuf::from("/demo/b.ts");
    let base: Arc<dyn VisiblePathLookup> =
        Arc::new(crate::fx::PathSet::from_iter([a.clone()]));
    let extra: Arc<dyn VisiblePathLookup> =
        Arc::new(crate::fx::PathSet::from_iter([a.clone(), b.clone()]));
    let union = super::UnionVisible::new(base, extra);
    assert_eq!(union.visible_len(), 2);
    assert!(union.contains_visible(&a));
    assert!(union.contains_visible(&b));
    assert_eq!(union.visible_alias(&b), Some(b.clone()));
    assert_eq!(union.visible_cache_key(), vec![a, b]);
}
