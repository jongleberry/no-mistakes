use std::path::{Path, PathBuf};

pub(crate) fn fixture_path(relative: impl AsRef<Path>) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

pub(crate) fn fixture_bytes(relative: impl AsRef<Path>) -> Vec<u8> {
    let path = fixture_path(relative);
    std::fs::read(&path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()))
}

pub(crate) fn fixture_text(relative: impl AsRef<Path>) -> String {
    String::from_utf8(fixture_bytes(relative)).expect("UTF-8 fixture")
}
