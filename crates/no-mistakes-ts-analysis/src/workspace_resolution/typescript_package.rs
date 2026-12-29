include!("typescript_manifest.rs");

impl IndexedWorkspaceMap {
    pub fn with_typescript_entries(mut self, entries: TypeScriptEntryMap) -> Self {
        self.typescript_entries = std::sync::Arc::new(
            entries
                .into_iter()
                .map(|(dir, entry)| (normalize_path(&dir), entry))
                .collect(),
        );
        self
    }

    pub(crate) fn typescript_workspace_target(
        &self,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
        load: WorkspaceLoadKind,
        mode: TypeScriptResolutionMode,
        conditions: &[String],
    ) -> Option<PathBuf> {
        if mode == TypeScriptResolutionMode::Classic {
            return None;
        }
        let redirect;
        let specifier = if specifier.starts_with('#') {
            if !mode.uses_exports() {
                return None;
            }
            let package = self.nearest_package(importer)?;
            redirect = typescript_conditional_subpath(
                package.imports.as_ref()?, specifier, true, load, mode, conditions,
            )?;
            if redirect.starts_with("./") {
                return resolve_typescript_workspace_path(
                    &package.dir.join(redirect), visible,
                );
            }
            &redirect
        } else {
            specifier
        };
        let (name, subpath) = package_name_and_subpath(specifier)?;
        let package = self
            .package_by_name(&name)
            .or_else(|| self.self_referencing_package(&name, Some(importer)))?;
        if let Some(result) = self.type_versions.targets(
            package,
            importer,
            subpath.as_deref(),
            |base| resolve_typescript_workspace_path(base, visible),
        ) {
            return result.certain;
        }
        if let Some(subpath) = subpath {
            if mode.uses_exports() && package.exports.is_some() {
                let target = typescript_conditional_subpath(
                    package.exports.as_ref()?, &subpath, false, load, mode, conditions,
                )?;
                return resolve_typescript_workspace_path(&package.dir.join(target), visible);
            }
            return resolve_typescript_workspace_path(
                &package.dir.join(subpath.strip_prefix("./")?), visible,
            );
        }
        if mode.uses_exports() && package.exports.is_some() {
            let exports = package.exports.as_ref()?;
            let root = exports.get(".").unwrap_or(exports);
            return typescript_conditional_entry(root, None, false, load, mode, conditions)
                .and_then(|target| {
                    resolve_typescript_workspace_path(&package.dir.join(target), visible)
                });
        }
        self.typescript_legacy_root(package, visible)
    }

    fn typescript_legacy_root(
        &self,
        package: &WorkspacePackage,
        visible: &dyn VisiblePathLookup,
    ) -> Option<PathBuf> {
        let dir = normalize_path(&package.dir);
        let Some(manifest) = self.typescript_entries.get(&dir) else {
            return resolve_typescript_workspace_path(&dir.join("index.js"), visible);
        };
        if let Some(types) = manifest.types.as_deref() {
            if let Some(target) = resolve_typescript_workspace_path(&dir.join(types), visible) {
                return Some(target);
            }
        }
        if let Some(main) = manifest.main.as_deref() {
            if let Some(target) = resolve_typescript_workspace_path(&dir.join(main), visible) {
                return Some(target);
            }
        }
        resolve_typescript_workspace_path(&dir.join("index.js"), visible)
    }
}

fn typescript_conditional_subpath(
    exports: &serde_json::Value,
    subpath: &str,
    internal: bool,
    load: WorkspaceLoadKind,
    mode: TypeScriptResolutionMode,
    conditions: &[String],
) -> Option<String> {
    let (value, capture) = matching_subpath(exports, subpath)?;
    typescript_conditional_entry(value, capture, internal, load, mode, conditions)
}

fn typescript_conditional_entry(
    value: &serde_json::Value,
    capture: Option<&str>,
    internal: bool,
    load: WorkspaceLoadKind,
    mode: TypeScriptResolutionMode,
    conditions: &[String],
) -> Option<String> {
    match typescript_conditional_target(value, internal, load, mode, conditions) {
        PackageTarget::Selected(path) => mapped_path(path, capture),
        _ => None,
    }
}

fn typescript_conditional_target<'a>(
    value: &'a serde_json::Value,
    internal: bool,
    load: WorkspaceLoadKind,
    mode: TypeScriptResolutionMode,
    conditions: &[String],
) -> PackageTarget<'a> {
    use PackageTarget::{Blocked, Invalid, Selected, Unmatched};
    match value {
        serde_json::Value::String(path) if valid_target(path, internal) => Selected(path),
        serde_json::Value::Null => Blocked,
        serde_json::Value::Array(items) if items.is_empty() => Blocked,
        serde_json::Value::Array(items) => {
            let mut last = Unmatched;
            for item in items {
                match typescript_conditional_target(item, internal, load, mode, conditions) {
                    Unmatched => {}
                    result @ Selected(_) => return result,
                    result => last = result,
                }
            }
            last
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                let operation = match load {
                    WorkspaceLoadKind::Require => key == "require",
                    WorkspaceLoadKind::Import | WorkspaceLoadKind::Type => key == "import",
                };
                let applies = key == "types"
                    || key == "default"
                    || operation
                    || (mode.node_condition() && matches!(key.as_str(), "node" | "node-addons"))
                    || conditions.contains(key);
                if applies {
                    let result =
                        typescript_conditional_target(item, internal, load, mode, conditions);
                    if result != Unmatched {
                        return result;
                    }
                }
            }
            Unmatched
        }
        _ => Invalid,
    }
}

include!("typescript_path.rs");
