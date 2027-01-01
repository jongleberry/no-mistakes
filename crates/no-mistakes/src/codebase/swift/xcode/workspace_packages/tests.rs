use super::package_identity;
use std::path::Path;

#[test]
fn local_packages_are_identified_by_their_folder() {
    let identity = package_identity(Path::new("ios/Packages/Networking"));
    assert_eq!(identity, "networking");
    assert_eq!(package_identity(Path::new("/")), "");
}
