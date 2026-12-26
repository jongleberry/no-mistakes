use crate::codebase::dependencies::graph::swift_dependency_targets;
use crate::codebase::swift::{SwiftFactMap, SwiftFileFacts, SwiftTargetFacts};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::path::Path;

// A module name alone is not an identity: independent packages may both
// declare a target with that name. Use the target's ordinal in this fact map.
pub(super) struct Modules<'a> {
    owners: FxHashMap<&'a Path, Vec<usize>>,
    external: FxHashMap<&'a Path, FxHashSet<(&'a str, Option<&'a str>)>>,
    names: FxHashSet<&'a str>,
    targets: Vec<&'a SwiftTargetFacts>,
    imports: Vec<Vec<usize>>,
    reexports: Vec<Vec<usize>>,
}

impl<'a> Modules<'a> {
    pub fn new(facts: &'a SwiftFactMap) -> Self {
        let mut owners: FxHashMap<_, Vec<usize>> = fx_map();
        let mut ids = fx_map();
        let mut targets = Vec::new();
        for package in &facts.packages {
            for target in package.targets.values() {
                let id = targets.len();
                targets.push(target);
                ids.insert((package.identity_path(), target.name.as_str()), id);
                for path in &target.members {
                    let ids = owners.entry(path.as_path()).or_default();
                    if ids.last() != Some(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        let mut imports = Vec::new();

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
                imports.push(deps);
            }
        }
        // An explicit import can reach a transitive SwiftPM dependency.
        // Only imports marked @_exported propagate to another source file.
        let imports: Vec<_> = (0..targets.len())
            .map(|id| reachable(&imports, id))
            .collect();
        let reexports = targets
            .iter()
            .enumerate()
            .map(|(id, target)| {
                target
                    .members
                    .iter()
                    .filter_map(|p| facts.files.get(p))
                    .flat_map(|f| &f.invocations.exported_imports)
                    .flat_map(|name| {
                        imports[id]
                            .iter()
                            .copied()
                            .filter(|&dep| targets[dep].name == *name)
                    })
                    .collect()
            })
            .collect();
        let names: FxHashSet<_> = targets.iter().map(|target| target.name.as_str()).collect();
        let binaries: FxHashSet<_> = targets
            .iter()
            .filter(|t| t.roots.is_empty() && t.members.is_empty())
            .map(|t| t.name.as_str())
            .collect();
        let mut external = fx_map();
        for file in facts.files.values() {
            let imports = &file.invocations;
            for (module, symbol) in imports
                .whole_module_imports
                .iter()
                .map(|m| (m, None))
                .chain(
                    imports
                        .scoped_imports
                        .iter()
                        .map(|s| (&s.module, Some(s.symbol.as_str()))),
                )
            {
                if !names.contains(module.as_str()) || binaries.contains(module.as_str()) {
                    external
                        .entry(file.path.as_path())
                        .or_insert_with(crate::fx::fx_set)
                        .insert((module.as_str(), symbol));
                }
            }
        }
        Self {
            owners,
            external,
            names,
            targets,
            imports,
            reexports,
        }
    }

    pub fn owners(&self, file: &SwiftFileFacts) -> &[usize] {
        self.owners
            .get(file.path.as_path())
            .map_or(&[], Vec::as_slice)
    }

    // Two files can import unrelated external types with the same spelling.
    pub fn same_imports(&self, a: &Path, b: &Path) -> bool {
        a == b || self.external.get(a) == self.external.get(b)
    }

    pub fn binary(&self, id: usize) -> bool {
        // SwiftPM binary targets have no source root. An empty source target
        // still has a root even when discovery did not find any members.
        let target = self.targets[id];
        target.roots.is_empty() && target.members.is_empty()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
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

    // A scoped import exposes only the specified symbol and its members.
    pub fn for_symbol<'b>(
        &self,
        file: &SwiftFileFacts,
        visible: &'b [usize],
        scope: &str,
    ) -> std::borrow::Cow<'b, [usize]> {
        let mut ids = std::borrow::Cow::Borrowed(visible);
        for import in &file.invocations.scoped_imports {
            if scope.split('.').next() != Some(import.symbol.as_str()) {
                continue;
            }
            for id in self.scoped(visible[0], &import.module) {
                if !ids.contains(&id) {
                    ids.to_mut().push(id);
                }
            }
        }
        ids
    }

    pub fn scoped<'b>(&'b self, owner: usize, name: &'b str) -> impl Iterator<Item = usize> + 'b {
        self.imports[owner]
            .iter()
            .copied()
            .filter(move |&id| self.name(id) == name)
    }
}

fn reachable(direct: &[Vec<usize>], owner: usize) -> Vec<usize> {
    let mut seen = crate::fx::fx_set();
    let mut result = Vec::new();
    let mut pending = direct[owner].clone();
    seen.insert(owner);
    while let Some(id) = pending.pop() {
        if seen.insert(id) {
            result.push(id);
            pending.extend_from_slice(&direct[id]);
        }
    }
    result
}
