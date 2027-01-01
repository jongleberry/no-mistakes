use no_mistakes_core::codebase::dependencies::graph::{KnownCallTargetRef, ResolvedCallSite};
pub(super) use no_mistakes_rules_testing::test_no_live_repository_scan::subprocess::command::{
    bun_spawn_launches, launches, matched, unresolved, uses_shell, wrapper_dir, OptionsSlot,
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

pub(super) enum Launcher<'a> {
    Node(&'a str),
    BunSpawn,
    BunShell,
}

pub(super) fn launcher(site: &ResolvedCallSite) -> Option<Launcher<'_>> {
    site.targets().find_map(|candidate| match candidate.target {
        KnownCallTargetRef::ModuleExport {
            specifier,
            export_path,
            ..
        } => {
            let module = specifier.strip_prefix("node:").unwrap_or(specifier);
            let path = export_path.strip_prefix("default.").unwrap_or(export_path);
            if module == "child_process" && LAUNCHERS.contains(&path) {
                Some(Launcher::Node(path))
            } else if specifier == "bun" {
                match path {
                    "spawn" | "spawnSync" => Some(Launcher::BunSpawn),
                    "$" => Some(Launcher::BunShell),
                    _ => None,
                }
            } else {
                None
            }
        }
        KnownCallTargetRef::Global { name } => {
            let path = name
                .strip_prefix("globalThis.")
                .or_else(|| name.strip_prefix("global."))
                .or_else(|| name.strip_prefix("self."))
                .or_else(|| name.strip_prefix("window."))
                .unwrap_or(name);
            match path {
                "Bun.spawn" | "Bun.spawnSync" => Some(Launcher::BunSpawn),
                "Bun.$" => Some(Launcher::BunShell),
                _ => None,
            }
        }
        _ => None,
    })
}
