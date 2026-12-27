use crate::integration_tests::runner_config::{cached_sources, read_request_source};
use nodejs_semver::Range;
use std::path::Path;
use std::sync::Arc;

fn local_manifest(dir: &Path) -> Option<Arc<serde_json::Value>> {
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
        if range.allows_any(&Range::parse(">=4").expect("valid Vitest version range")) {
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
