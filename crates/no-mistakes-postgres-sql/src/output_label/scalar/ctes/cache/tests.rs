use super::{LayoutCache, MAX_CTE_LAYOUT_VISITS};

#[test]
fn take_visit_stays_exhausted_at_the_inference_limit() {
    let cache = LayoutCache::default();
    for _ in 0..MAX_CTE_LAYOUT_VISITS {
        assert!(cache.take_visit());
    }
    assert!(!cache.take_visit());
    assert!(!cache.take_visit());
}
