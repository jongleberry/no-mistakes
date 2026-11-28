use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[doc(hidden)]
pub struct PreparedCompanionImportPlan {
    root: PathBuf,
    config: NoMistakesConfig,
    pub(crate) checks: Vec<CompanionImportSourceCheck>,
    pub(crate) import_paths: Vec<PathBuf>,
}

pub(crate) struct CompanionImportSourceCheck {
    pub(crate) rel: String,
    pub(crate) expected: String,
    pub(crate) companions: Arc<Vec<PathBuf>>,
}

impl PreparedCompanionImportPlan {
    pub(crate) fn new(
        root: PathBuf,
        config: NoMistakesConfig,
        checks: Vec<CompanionImportSourceCheck>,
        import_paths: Vec<PathBuf>,
    ) -> Self {
        Self {
            root,
            config,
            checks,
            import_paths,
        }
    }

    pub(crate) fn matches_view(&self, root: &Path, view: &NoMistakesConfig) -> bool {
        self.root == normalize_path(root) && &self.config == view
    }
}

pub(crate) fn merge_companion_import_plans(
    left: &Arc<Vec<Arc<PreparedCompanionImportPlan>>>,
    right: &Arc<Vec<Arc<PreparedCompanionImportPlan>>>,
) -> Arc<Vec<Arc<PreparedCompanionImportPlan>>> {
    if left.is_empty() {
        return Arc::clone(right);
    }
    if right.is_empty() || Arc::ptr_eq(left, right) {
        return Arc::clone(left);
    }
    let mut plans = left.as_ref().clone();
    for plan in right.iter() {
        if !plans.iter().any(|existing| Arc::ptr_eq(existing, plan)) {
            plans.push(Arc::clone(plan));
        }
    }
    Arc::new(plans)
}
