pub mod ci_graph;
pub mod ci_workflows;
pub mod posix_path;
pub mod structured_value;
pub mod workflow_topology;

pub mod secret_references;
#[cfg(test)]
pub(crate) mod test_support;
pub mod workflow_glob;
pub mod workflow_permissions;

/// A self reference uses the commit containing the caller. GitHub does
/// not permit a ref suffix on this form. Keep workspace paths unchanged.
fn local_target(uses: &str) -> Option<&str> {
    uses.strip_prefix("./")
        .or_else(|| uses.strip_prefix("$/").filter(|path| !path.contains('@')))
}
