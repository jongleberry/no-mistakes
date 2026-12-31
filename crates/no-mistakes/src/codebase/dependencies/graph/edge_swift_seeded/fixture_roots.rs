use super::*;
use no_mistakes_invocation::RepoPath;

fn fixture_root(relative: &str) -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(manifest, relative))
}

pub(super) fn plan_fixture_root(name: &str) -> PathBuf {
    fixture_root(&format!("../../fixtures/test-plan/{name}"))
}

pub(super) fn analysis_fixture_root(name: &str) -> PathBuf {
    fixture_root(&format!(
        "../../test-cases/codebase-analysis/{name}/fixture"
    ))
}
