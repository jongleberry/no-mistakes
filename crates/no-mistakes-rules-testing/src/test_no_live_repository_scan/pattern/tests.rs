use super::{cwd, rooted, scan, PathOrigin};

fn segments(origin: &PathOrigin) -> &[String] {
    &origin.segments
}

#[test]
fn rooted_suffixes_follow_the_forwarded_path() {
    let pattern = PathOrigin::literal("outer");
    let scan = rooted(&pattern, &["i*".into(), "*.json".into()]);
    assert_eq!(segments(&scan), ["outer", "i*", "*.json"]);
}

#[test]
fn scan_prefixes_stay_in_the_glob_pattern() {
    let pattern = PathOrigin::literal("i*");
    let scan = scan(&pattern, &["outer".into()]);
    assert_eq!(segments(&scan), ["outer", "i*"]);
    assert_eq!(scan.glob_cwd_len, None);
}

#[test]
fn cwd_prefixes_extend_the_literal_working_directory() {
    let mut pattern = PathOrigin::literal("*.json");
    pattern.glob_cwd_len = Some(1);
    let scan = cwd(&pattern, &["outer".into()]);
    assert_eq!(segments(&scan), ["outer", "*.json"]);
    assert_eq!(scan.glob_cwd_len, Some(2));
}
