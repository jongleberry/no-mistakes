use super::{ConfigProject, Path};

pub(super) fn is_module(project: &ConfigProject, changed: &Path) -> bool {
    oxc_span::SourceType::from_path(changed).is_ok()
        || changed
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                matches!(ext, "json" | "node")
                    || project.jest.as_ref().is_some_and(|jest| {
                        jest.module_extensions
                            .iter()
                            .any(|candidate| candidate == ext)
                    })
            })
}
