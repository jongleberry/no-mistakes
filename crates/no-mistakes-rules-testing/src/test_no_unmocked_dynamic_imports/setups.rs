use super::runner_filter::TestFilter;
use std::path::PathBuf;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Runner {
    Vitest,
    Jest,
    Playwright,
}

pub struct ConfigSetupData<T> {
    pub aliases: Option<T>,
    pub workspace: bool,
    pub filter: TestFilter,
    pub setup_files: Vec<PathBuf>,
    pub explicit_project: bool,
    pub runner: Runner,
    pub project_name: Option<String>,
    /// These tests can belong to the project, although its config was not fully read.
    pub unproven: bool,
}

impl<T> ConfigSetupData<T> {
    pub fn filter_matches(&self, rel_path: &str) -> bool {
        self.filter.is_match(rel_path)
    }
}

#[derive(Clone, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Execution {
    /// Index in the prepared, policy-filtered config list.
    pub project: Option<usize>,
    pub files: Vec<PathBuf>,
}

/// Analyze each matching named Vitest project and Jest config separately.
/// Only setup files from the executing runner can cover its dynamic imports. The result
/// is empty for a test that only an unread part of a config can own.
pub fn setup_contexts_for_test_precomputed<T>(
    rel_path: &str,
    config_data: &[ConfigSetupData<T>],
    vitest: bool,
    jest: bool,
) -> Vec<Execution> {
    let mut vitest_configs = Vec::new();
    let mut jest_contexts = Vec::new();
    let mut projects = Vec::new();
    let mut playwright = false;
    for (index, data) in config_data.iter().enumerate() {
        if !data.filter_matches(rel_path) {
            continue;
        }
        if data.explicit_project {
            projects.push(data);
        } else if data.runner == Runner::Vitest {
            vitest_configs.push((index, data));
        } else if data.runner == Runner::Jest {
            jest_contexts.push(Execution {
                project: Some(index),
                files: data.setup_files.clone(),
            });
        } else if data.runner == Runner::Playwright {
            playwright = true;
        }
    }
    // A project that certainly runs the test decides which setup files it gets. The
    // others only can run it, with setups that may not be known.
    let mut possible = Vec::new();
    if vitest_configs.iter().any(|(_, data)| !data.unproven) {
        vitest_configs.retain(|(_, data)| !data.unproven);
    } else {
        possible.append(&mut vitest_configs);
    }
    let possible_setups = unique(possible.iter().flat_map(|(_, data)| &data.setup_files));
    let mut contexts = Vec::new();
    if vitest {
        if projects.is_empty() {
            contexts.extend(vitest_configs.iter().map(|(index, data)| Execution {
                project: Some(*index),
                files: data.setup_files.clone(),
            }));
        } else {
            contexts.extend(
                vitest_configs
                    .iter()
                    .filter(|(_, data)| {
                        (data.project_name.is_some() || jest)
                            && !projects
                                .iter()
                                .any(|project| project.project_name == data.project_name)
                    })
                    .map(|(index, data)| Execution {
                        project: Some(*index),
                        files: data.setup_files.clone(),
                    }),
            );
            for project in projects {
                let configs = vitest_configs
                    .iter()
                    .filter(|(_, data)| {
                        data.project_name.is_none() || data.project_name == project.project_name
                    })
                    .collect::<Vec<_>>();
                if configs.is_empty() {
                    contexts.push(Execution {
                        project: None,
                        files: unique(possible_setups.iter().chain(&project.setup_files)),
                    });
                }
                for (index, config) in configs {
                    contexts.push(Execution {
                        project: Some(*index),
                        files: unique(config.setup_files.iter().chain(&project.setup_files)),
                    });
                }
            }
        }
    }
    if jest {
        contexts.extend(jest_contexts);
    }
    if playwright {
        contexts.push(Execution::default());
    }
    // Without a proven owner there is nothing to judge; the unread config is reported.
    if contexts.is_empty() && !(vitest && !possible.is_empty()) {
        contexts.push(Execution::default());
    }
    contexts
}

fn unique<'a>(files: impl Iterator<Item = &'a PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    files.filter(|path| seen.insert(*path)).cloned().collect()
}
