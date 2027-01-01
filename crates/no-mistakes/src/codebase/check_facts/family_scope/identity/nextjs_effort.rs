use super::{fixture, FamilyPathScope};
use crate::codebase::check_facts::CheckFactPlan;

#[test]
fn nextjs_scopes_merge_all_effort_owners_in_both_orders() {
    use std::sync::Arc;
    let path = fixture("check-facts/family-scope-nextjs/web/src/selected.ts");
    let scope = FamilyPathScope::Only(Arc::new([path].into_iter().collect()));
    for scoped_low in [false, true] {
        let scoped = CheckFactPlan {
            nextjs_caching: !scoped_low,
            nextjs_caching_low: scoped_low,
            nextjs_caching_paths: scope.clone(),
            ..Default::default()
        };
        // A disabled plan has no scope ownership, including with low-only demand.
        let mut disabled_first = CheckFactPlan::default();
        disabled_first.include(scoped.clone());
        assert_eq!(disabled_first.nextjs_caching_paths, scope);
        let mut disabled_last = scoped.clone();
        disabled_last.include(CheckFactPlan::default());
        assert_eq!(disabled_last.nextjs_caching_paths, scope);
        for direct_low in [false, true] {
            let direct = CheckFactPlan {
                nextjs_caching: !direct_low,
                nextjs_caching_low: direct_low,
                ..Default::default()
            };
            let mut left = scoped.clone();
            left.include(direct.clone());
            let mut right = direct;
            right.include(scoped.clone());
            assert_eq!(left.nextjs_caching_paths, FamilyPathScope::All);
            assert_eq!(right.nextjs_caching_paths, FamilyPathScope::All);
        }
    }
}
