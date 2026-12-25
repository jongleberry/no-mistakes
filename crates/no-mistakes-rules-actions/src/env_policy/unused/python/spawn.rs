/// Modules whose use loads or runs code outside the visible script: child
/// processes, dynamic imports and foreign-function calls all pass the process
/// environment to readers this check cannot see.
pub(super) fn is_spawn_module(root: &str) -> bool {
    matches!(
        root,
        "subprocess" | "multiprocessing" | "runpy" | "importlib" | "ctypes"
    )
}

pub(super) fn is_os_spawn_attr(attr: &str) -> bool {
    attr == "system"
        || attr == "popen"
        || attr.starts_with("exec")
        || attr.starts_with("spawn")
        || attr.starts_with("posix_spawn")
}
