use crate::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite};
pub(super) use no_mistakes_rules_testing::test_no_live_repository_scan::subprocess::command::{
    launches, matched, uses_shell, wrapper_dir, OptionsSlot,
};
const LAUNCHERS: &[&str] = &[
    "exec",
    "execFile",
    "execFileSync",
    "execSync",
    "fork",
    "spawn",
    "spawnSync",
];

pub(super) fn launcher_name(site: &ResolvedCallSite) -> Option<&str> {
    site.targets().find_map(|candidate| match candidate.target {
        KnownCallTargetRef::ModuleExport {
            specifier,
            export_path,
            ..
        } => {
            let module = specifier.strip_prefix("node:").unwrap_or(specifier);
            let path = export_path.strip_prefix("default.").unwrap_or(export_path);
            (module == "child_process" && LAUNCHERS.contains(&path)).then_some(path)
        }
        _ => None,
    })
}
