use super::catalog_membership_work::WORK;
use super::visible_candidates;
use std::path::PathBuf;

#[test]
fn visible_candidates_normalize_each_visible_path_once() {
    let visible = ["/r/x.ts", "/r/./b.ts", "/r/y.ts", "/r/a.ts", "/r/z.ts"].map(PathBuf::from);
    let find = |names: &[&str]| {
        WORK.set((0, 0));
        let found = visible_candidates(names.iter().map(PathBuf::from), &visible);
        let mut found: Vec<_> = found.into_iter().collect();
        found.sort();
        (found, WORK.get().0)
    };
    let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
    assert_eq!(find(&["/r/no.ts", "/r/b.ts"]), (paths(&["/r/b.ts"]), 5));
    assert_eq!(
        find(&["/r/b.ts", "/r/a.ts"]),
        (paths(&["/r/a.ts", "/r/b.ts"]), 4)
    );
    assert_eq!(find(&[]), (Vec::new(), 0));
}
