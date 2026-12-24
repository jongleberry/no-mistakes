use crate::support::glob_with;

fn glob(pattern: &str) -> usize {
    pattern.len()
}

fn read_dir(path: &str) -> usize {
    path.len()
}

#[test]
fn calls_its_own_functions() {
    assert!(glob(env!("CARGO_MANIFEST_DIR")) > 0);
    assert!(read_dir(env!("CARGO_MANIFEST_DIR")) > 0);
    assert!(glob_with(env!("CARGO_MANIFEST_DIR")) > 0);
}

#[test]
fn names_the_real_one() {
    std::fs::read_dir(env!("CARGO_MANIFEST_DIR")).unwrap();
}
