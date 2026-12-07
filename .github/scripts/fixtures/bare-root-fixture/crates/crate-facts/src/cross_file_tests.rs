use crate::fixture_helper::test_cases_fixture;
use std::path::PathBuf;

pub fn load_cross_file_fixture() -> PathBuf {
    test_cases_fixture("codebase-analysis", "scale-16/fixture/src/cross-file.mts")
}
