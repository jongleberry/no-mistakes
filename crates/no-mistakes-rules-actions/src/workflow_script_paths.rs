pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_WORKFLOW_SCRIPT_PATHS as RULE_ID;

pub mod emit;
mod extract;
pub use no_mistakes_actions_engine::bun::bun_input;
pub mod options;
pub mod reusable;
pub mod scripts;
mod shell_cmd;
pub mod triggers;
pub mod working_dir;

pub(crate) fn normalize_local_uses(uses: &str) -> Option<String> {
    let trimmed = uses.trim();
    let rest = trimmed.strip_prefix("./")?;
    if rest.contains("${{") {
        return None;
    }
    scripts::resolve_rel_path("", rest)
}

/// A normalized repository root has no path segment before the manifest name.
pub(crate) fn action_manifest_paths(dir: &str) -> [String; 2] {
    let separator = if dir.is_empty() { "" } else { "/" };
    ["action.yml", "action.yaml"].map(|name| format!("{dir}{separator}{name}"))
}
