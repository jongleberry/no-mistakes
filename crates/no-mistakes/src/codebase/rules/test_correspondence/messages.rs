pub(super) const INLINE_SUBJECT: &str = "inline test module must use its parent module";
pub(super) const TEST_SUBJECT: &str = "test must use its corresponding source module";
pub(super) const FOREIGN_SUBJECT: &str = "test subject lives in another package; move the test to ";
pub(super) const SUBJECT_PARSE_FAILURE: &str = "could not analyze test subject: ";
pub(super) const TEST_LOCATION: &str = "test has no corresponding source in its expected location";
pub(super) const SOURCE_LOCATION: &str = "source has no corresponding test";
pub(super) const MANIFEST_PARSE_FAILURE: &str = "could not parse Cargo.toml, so its crate is not checked";
