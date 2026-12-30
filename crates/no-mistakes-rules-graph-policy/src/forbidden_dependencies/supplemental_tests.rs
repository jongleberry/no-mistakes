use super::*;
use std::path::Path;

#[test]
fn unresolved_relative_repo_path_normalizes_inside_and_above_root() {
    let root = Path::new("/repo");
    assert_eq!(
        unresolved_relative_repo_path(
            root,
            Path::new("/repo/packages/web/src/index.mts"),
            "../missing/listener",
        ),
        "packages/web/missing/listener"
    );
    assert_eq!(
        unresolved_relative_repo_path(
            root,
            Path::new("/repo/src/index.mts"),
            "./missing/listener?raw#part",
        ),
        "src/missing/listener"
    );
    assert_eq!(
        unresolved_relative_repo_path(root, Path::new("/repo/index.mts"), "../outside/listener"),
        "../outside/listener"
    );
    assert_eq!(
        unresolved_relative_repo_path(root, Path::new("/repo/src/index.mts"), ".."),
        "."
    );
}
