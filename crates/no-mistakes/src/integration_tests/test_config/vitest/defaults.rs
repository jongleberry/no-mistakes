use crate::integration_tests::runner_config::{cached_sources, read_request_source};
use nodejs_semver::Range;
use std::path::Path;
use std::sync::Arc;

pub(super) fn local_manifest(dir: &Path) -> Option<Arc<serde_json::Value>> {
    let path = dir.join("package.json");
    if let Some(sources) = cached_sources() {
        let path = sources.validated_regular_path(dir, &path)?;
        return sources.parse_json_path(&path).ok();
    }
    let source = read_request_source(&path).ok()?;
    serde_json::from_str(&source).ok().map(Arc::new)
}

/// Vitest 4 removed dist from the default exclusions. Keep tests eligible
/// when the local manifest cannot establish an older runner.
pub(crate) fn excludes_dist(dir: &Path) -> bool {
    before(dir, ">=4")
}

pub(super) fn modern_projects(dir: &Path) -> bool {
    if before(dir, ">=5") {
        return false;
    }
    // A project can use a hoisted runner without declaring it locally.
    dir.ancestors()
        .find_map(|base| {
            let package = local_manifest(&no_mistakes_invocation::RepoPath::resolve_os_path(
                base,
                "node_modules/vitest",
            ))?;
            let version = semver::Version::parse(package.get("version")?.as_str()?).ok()?;
            Some(version.major >= 5)
        })
        .unwrap_or(true)
}

fn before(dir: &Path, threshold: &str) -> bool {
    let Some(manifest) = local_manifest(dir) else {
        return false;
    };
    let declarations = ["dependencies", "devDependencies"]
        .into_iter()
        .filter_map(|group| manifest.get(group)?.get("vitest"));
    let mut declared = false;
    for value in declarations {
        let Some(range) = value.as_str().and_then(|raw| Range::parse(raw).ok()) else {
            return false;
        };
        if range.allows_any(&Range::parse(threshold).expect("valid Vitest version range")) {
            return false;
        }
        declared = true;
    }
    declared
}

pub(super) fn exclude(dir: &Path) -> Vec<String> {
    if excludes_dist(dir) {
        vec!["**/dist/**".into()]
    } else {
        Vec::new()
    }
}
