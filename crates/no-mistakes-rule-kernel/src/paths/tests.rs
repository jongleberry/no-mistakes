use super::{relative_slash_path, relative_slash_path_cow};
use std::borrow::Cow;
use std::path::Path;

#[test]
fn relative_slash_path_cow_borrows_a_clean_nested_utf8_path() {
    let cow = relative_slash_path_cow(Path::new("/repo"), Path::new("/repo/src/app.ts"));
    assert!(matches!(cow, Cow::Borrowed("src/app.ts")));
    assert_eq!(
        relative_slash_path(Path::new("/repo"), Path::new("/repo/src/app.ts")),
        "src/app.ts"
    );
}

#[test]
fn relative_slash_path_cow_matches_the_owned_fallback_outside_the_root() {
    let root = Path::new("/repo");
    let path = Path::new("/other/src/app.ts");
    assert_eq!(
        relative_slash_path_cow(root, path).as_ref(),
        relative_slash_path(root, path)
    );
}
