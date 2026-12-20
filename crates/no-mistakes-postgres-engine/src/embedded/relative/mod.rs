mod package;
mod project;
#[cfg(test)]
mod tests;
mod types;

pub use package::{package_name, package_root_for_specifier};
pub use project::project_relative_scoped_facts;
pub use types::{
    ExportTrust, ImportDemand, PendingRelativeCall, PendingRelativeScope, PendingRelativeSpan,
    RelativeScopedCandidate,
};
