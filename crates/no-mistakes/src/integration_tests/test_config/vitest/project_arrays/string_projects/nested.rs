use super::{Options, Path};
use crate::integration_tests::test_config::vitest::{defaults, merge, project_arrays};

pub(super) fn expand(path: &Path, root: Options, projects: Vec<Options>) -> Vec<Options> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let container = root
        .name
        .clone()
        .or_else(|| {
            Some(
                defaults::local_manifest(dir)?
                    .get("name")?
                    .as_str()?
                    .to_owned(),
            )
        })
        .unwrap_or_else(|| {
            dir.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_owned()
        });
    let (projects, _) = project_arrays::finish_project_options(projects);
    projects
        .into_iter()
        .enumerate()
        .map(|(index, mut project)| {
            let label = project.name.clone().unwrap_or_else(|| index.to_string());
            if !project.standalone_config {
                project = merge::merge_options(&root, project, true);
                project.standalone_config = true;
                project.config_base = Some(dir.to_owned());
                project.standalone_config_path = Some(path.to_owned());
            }
            project.name = Some(format!("{container} ({label})"));
            project
        })
        .collect()
}
