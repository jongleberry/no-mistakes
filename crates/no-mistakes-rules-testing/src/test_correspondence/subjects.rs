use no_mistakes_testing_engine::test_correspondence::language_meta::test_target_stem;
use no_mistakes_ts_facts::fx::FxHashMap;
use std::path::{Path, PathBuf};

pub fn dotnet_project_subjects<'a, I>(
    configured: &[(PathBuf, bool)],
    dependencies: impl Fn(&Path) -> I,
) -> FxHashMap<PathBuf, PathBuf>
where
    I: Iterator<Item = &'a Path> + Clone,
{
    let projects: FxHashMap<&Path, _> = configured
        .iter()
        .map(|(path, test)| (path.as_path(), *test || dotnet_source_stem(path).is_some()))
        .collect();
    projects
        .iter()
        .filter_map(|(test, &is_test)| {
            if !is_test {
                return None;
            }
            let mut references =
                dependencies(test).filter(|target| projects.get(*target) == Some(&false));
            let first = references.next()?;
            let target = if references.clone().next().is_none() {
                first
            } else {
                let stem = dotnet_source_stem(test)?;
                let mut named = std::iter::once(first)
                    .chain(references)
                    .filter(|target| target.file_stem().is_some_and(|name| name == stem));
                let target = named.next()?;
                if named.next().is_some() {
                    return None;
                }
                target
            };
            test.parent()
                .zip(target.parent())
                .map(|(test, target)| (test.to_path_buf(), target.to_path_buf()))
        })
        .collect()
}

fn dotnet_source_stem(project: &Path) -> Option<&str> {
    project
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(test_target_stem)
}

#[cfg(test)]
#[path = "subjects_tests.rs"]
mod tests;
