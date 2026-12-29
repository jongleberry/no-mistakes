include!("typescript_manifest.rs");

pub(crate) struct TypeScriptLoad<'a> {
    pub kind: WorkspaceLoadKind,
    pub mode: TypeScriptResolutionMode,
    pub conditions: &'a [String],
    pub runtime: Option<&'a Path>,
}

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
        request: TypeScriptLoad<'_>,
    ) -> Option<PathBuf> {
        let TypeScriptLoad { kind: load, mode, conditions, runtime } = request;
        if mode == TypeScriptResolutionMode::Classic {
            return None;
        }
        let redirect;
        let specifier = if specifier.starts_with('#') {
            if !mode.uses_exports() {
                return None;
            }
            let package = self.nearest_package(importer)?;
            let TypescriptTargets::Candidates(candidates) = typescript_conditional_subpaths(
                package.imports.as_ref()?,
                specifier,
                true,
                load,
                mode,
                conditions,
            )? else {
                return None;
            };
            let mut bare = None;
            for candidate in &candidates {
                if candidate.starts_with("./") {
                    if let Some(target) =
                        resolve_typescript_export_target(&package.dir.join(candidate), visible)
                    {
                        return Some(target);
                    }
                } else {
                    // A package redirect is decisive in candidate order: once
                    // resolution reaches it, no later local file is tried.
                    bare = Some(candidate);
                    break;
                }
            }
            redirect = bare?.clone();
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
            |base| resolve_exact_workspace_path(base, Some(visible)),
        ) {
            // An unknown compiler cannot select a declaration. Keep the
            // independently resolved value edge. Type loads have no runtime.
            if !result.possible.is_empty() {
                return runtime.map(Path::to_path_buf);
            }
            return result.certain;
        }
        if let Some(subpath) = subpath {
            if mode.uses_exports() && package.exports.is_some() {
                let TypescriptTargets::Candidates(candidates) = typescript_conditional_subpaths(
                    package.exports.as_ref()?,
                    &subpath,
                    false,
                    load,
                    mode,
                    conditions,
                )? else {
                    return None;
                };
                return resolve_typescript_candidates(&package.dir, &candidates, visible);
            }
            return resolve_typescript_workspace_path(
                &package.dir.join(subpath.strip_prefix("./")?),
                visible,
            );
        }
        if mode.uses_exports() && package.exports.is_some() {
            let exports = package.exports.as_ref()?;
            let root = exports.get(".").unwrap_or(exports);
            let targets = typescript_conditional_root(root, false, load, mode, conditions);
            return match targets {
                TypescriptTargets::Blocked | TypescriptTargets::Unmatched => None,
                TypescriptTargets::Candidates(candidates) => {
                    resolve_typescript_candidates(&package.dir, &candidates, visible).or_else(|| {
                        // Declarations and runtime targets are generated: while
                        // none of them exists the package is simply not built,
                        // and its source entry carries the module.
                        resolve_typescript_workspace_path(
                            package.unbuilt_target_entry(load)?,
                            visible,
                        )
                    })
                }
            };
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

include!("typescript_conditional.rs");
include!("typescript_path.rs");
