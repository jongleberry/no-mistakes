use crate::codebase::dependencies::graph::swift_dependency_targets;
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts, SwiftTargetFacts};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

// A module name alone is not an identity: independent packages may both
// declare a target with that name. Use the target's ordinal in this fact map.
pub(super) struct Modules<'a> {
    owners: FxHashMap<&'a Path, usize>,
    targets: Vec<&'a SwiftTargetFacts>,
    imports: Vec<Vec<usize>>,
    reexports: Vec<Vec<usize>>,
}

impl<'a> Modules<'a> {
    pub fn new(facts: &'a SwiftFactMap) -> Self {
        let mut owners = fx_map();
        let mut ids = fx_map();
        let mut targets = Vec::new();
        for package in &facts.packages {
            for target in package.targets.values() {
                let id = targets.len();
                targets.push(target);
                ids.insert((package.identity_path(), target.name.as_str()), id);
                for path in &target.members {
                    owners.entry(path.as_path()).or_insert(id);
                }
            }
        }
        let mut imports = Vec::new();
        let mut reexports = Vec::new();
        for package in &facts.packages {
            for target in package.targets.values() {
                let mut deps = Vec::new();
                for dep in &target.dependencies {
                    for (path, names) in swift_dependency_targets(facts, package, target, dep) {
                        for name in names {
                            if let Some(&id) = ids.get(&(path.as_path(), name.as_str())) {
                                deps.push(id);
                            }
                        }
                    }
                }
                deps.sort_unstable();
                deps.dedup();
                let exported = target
                    .members
                    .iter()
                    .filter_map(|p| facts.files.get(p))
                    .flat_map(|f| &f.invocations.exported_imports);
                reexports.push(
                    exported
                        .flat_map(|name| {
                            deps.iter().copied().filter(|&id| targets[id].name == *name)
                        })
                        .collect(),
                );
                imports.push(deps);
            }
        }
        Self {
            owners,
            targets,
            imports,
            reexports,
        }
    }

    pub fn owner(&self, file: &SwiftFileFacts) -> Option<usize> {
        self.owners.get(file.path.as_path()).copied()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.targets.iter().any(|t| t.name == name)
    }
    pub fn name(&self, id: usize) -> &str {
        &self.targets[id].name
    }

    pub fn visible(&self, file: &SwiftFileFacts, owner: usize) -> Vec<usize> {
        let mut visible = vec![owner];
        visible.extend(self.imports[owner].iter().copied().filter(|&id| {
            file.invocations
                .whole_module_imports
                .contains(&self.targets[id].name)
        }));
        let mut index = 1;
        while let Some(&id) = visible.get(index) {
            index += 1;
            for &dep in &self.reexports[id] {
                if !visible.contains(&dep) {
                    visible.push(dep);
                }
            }
        }
        visible
    }

    pub fn scoped<'b>(&'b self, owner: usize, name: &'b str) -> impl Iterator<Item = usize> + 'b {
        self.imports[owner]
            .iter()
            .copied()
            .filter(move |&id| self.name(id) == name)
    }
}
