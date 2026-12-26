#[path = "../../no-mistakes-cli/tests/common/saved_fixture.rs"]
mod saved_fixture;

pub(crate) fn materialize_invocation_fixture(name: &str) -> tempfile::TempDir {
    saved_fixture::materialize("invocation", name)
}
