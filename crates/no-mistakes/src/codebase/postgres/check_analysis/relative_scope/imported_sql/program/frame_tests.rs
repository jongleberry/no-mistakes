use super::{Frame, Shared};
use crate::codebase::postgres::check_analysis::relative_scope::imported_sql::{
    locate::Locator,
    tests::{prepared_in, variant_root},
};
use crate::codebase::postgres::{Callee, Callees, EmbeddedSqlOptions, SiteArg};
use std::path::Path;

/// A failure read from the cache still says whether the helper may change SQL.
#[test]
fn a_cached_failure_answers_like_the_first_one() {
    let root = variant_root("../../postgres-lock-inventory/fixture/imported-fragments");
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let files = prepared_in(&root, &["mts"], options.clone());
    let path = root.join("src/statement-helpers.mts");
    let mut shared = Shared::new(&files, Locator::new(&files, |_: &str, _: &Path| None));
    let mut frame = Frame::new(&mut shared, 0, &options, &path);
    for (strict, cached) in [(true, 2), (true, 2), (false, 4), (false, 4)] {
        // `checkLabel` and `printTail` have no program, so they are not cached.
        for name in ["checkKind", "checkLabel"] {
            let answer = frame.call(name, &[SiteArg::Null], strict);
            assert!(matches!(answer, Callee::Silent), "{name}");
        }
        for name in ["addLock", "printTail", "absent"] {
            let answer = frame.call(name, &[SiteArg::Null], strict);
            assert!(matches!(answer, Callee::Unresolved), "{name}");
        }
        assert_eq!(frame.shared.cache.len(), cached);
    }
}
