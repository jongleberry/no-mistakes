use crate::integration_tests::runner_config::read_request_source;
use nodejs_semver::Range;
use std::path::Path;

/// Vitest 4 removed dist from the default exclusions. Keep tests eligible
/// when the local manifest cannot establish an older runner.
pub(crate) fn excludes_dist(dir: &Path) -> bool {
    let Ok(source) = read_request_source(&dir.join("package.json")) else {
        return false;
    };
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&source) else {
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
