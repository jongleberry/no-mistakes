/// One project's runtime projection. The ordinary resolver retains its own
/// Node and compiler conditions, including their different built-in keys.
#[derive(Clone, Debug)]
pub struct VitestResolver {
    workspace: IndexedWorkspaceMap,
    conditions: Vec<String>,
    unknown: bool,
}

impl IndexedWorkspaceMap {
    pub fn vitest_resolver(
        &self,
        names: &[String],
        browser: bool,
        unknown: bool,
    ) -> VitestResolver {
        let mut conditions = names.to_vec();
        conditions.push(if browser { "browser" } else { "node" }.into());
        VitestResolver {
            workspace: self.clone(),
            conditions,
            unknown,
        }
    }
}

impl VitestResolver {
    /// Resolve against the caller's visibility tier, including virtual output
    /// paths when admitting imports to the runner's shared fact pass.
    pub fn targets(
        &self,
        source: &Path,
        specifier: &str,
        mut visible: impl FnMut(&Path) -> bool,
    ) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        if specifier.starts_with(['.', '/']) {
            return paths;
        }
        let mut admit = |base: PathBuf| {
            if let Some(path) = try_resolve_matching(&base, |_| true, &mut visible) {
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
        };
        let mut export = |name: &str, redirected: bool| {
            let Some(package) = self.workspace.package_for_specifier(name, source) else {
                return;
            };
            let Some((_, subpath)) = package_name_and_subpath(name) else {
                return;
            };
            let Some(exports) = &package.exports else {
                if redirected {
                    if let Some(subpath) = subpath {
                        admit(package.dir.join(subpath));
                    } else if let Some(entry) = &package.entry {
                        admit(entry.clone());
                    }
                }
                return;
            };
            let (value, capture) = if let Some(subpath) = &subpath {
                let Some(matched) = matching_subpath(exports, subpath) else {
                    return;
                };
                matched
            } else {
                (exports.get(".").unwrap_or(exports), None)
            };
            self.visit(value, false, capture, |target| admit(package.dir.join(target)));
        };
        if specifier.starts_with('#') {
            if let Some(package) = self.workspace.nearest_package(source) {
                if let Some((value, capture)) = package
                    .imports
                    .as_ref()
                    .and_then(|imports| matching_subpath(imports, specifier))
                {
                    let mut redirects = Vec::new();
                    self.visit(value, true, capture, |target| redirects.push(target));
                    for target in redirects.iter().filter(|target| !target.starts_with('.')) {
                        export(target, true);
                    }
                    for target in redirects.iter().filter(|target| target.starts_with("./")) {
                        admit(package.dir.join(target));
                    }
                }
            }
        } else {
            export(
                crate::ts_resolver::strip_specifier_query_fragment(specifier),
                false,
            );
        }
        paths
    }

    fn visit(
        &self,
        value: &serde_json::Value,
        internal: bool,
        capture: Option<&str>,
        mut emit: impl FnMut(String),
    ) {
        let mut add = |target: &str| {
            if let Some(path) = mapped_path(target, capture) {
                emit(path);
            }
        };
        if self.unknown {
            // An opaque list can switch on multiple nested keys together.
            visit_possible_targets(value, internal, &mut add);
            return;
        }
        for mode in ["development", "production"] {
            let applies = |key: &String| {
                matches!(key.as_str(), "default" | "import" | "module")
                    || key == mode
                    || self.conditions.contains(key)
            };
            if let PackageTarget::Selected(target) =
                select_package_target(value, internal, &applies)
            {
                add(target);
            }
        }
    }
}

fn visit_possible_targets(value: &serde_json::Value, internal: bool, add: &mut impl FnMut(&str)) {
    match value {
        serde_json::Value::String(path) if valid_target(path, internal) => add(path),
        serde_json::Value::Array(items) => {
            for item in items {
                visit_possible_targets(item, internal, add);
            }
        }
        serde_json::Value::Object(map) => {
            for item in map.values() {
                visit_possible_targets(item, internal, add);
            }
        }
        _ => {}
    }
}
