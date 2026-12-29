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
        let original = specifier;
        let redirect;
        let specifier = if specifier.starts_with('#') {
            if !mode.uses_exports() {
                return None;
            }
            let package = self.nearest_package(importer)?;
            let targets = typescript_conditional_subpaths(
                package.imports.as_ref()?,
                specifier,
                true,
                load,
                mode,
                conditions,
            )?;
            let mut bare = None;
            for candidate in &targets.candidates {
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
            mode.uses_exports(),
            |base| resolve_exact_workspace_path(base, Some(visible)),
        ) {
            // An unknown compiler cannot select a declaration. Keep the
            // independently resolved value edge. Type loads have no runtime.
            if !result.possible.is_empty() {
                self.record_version_gap(original, importer, visible, result.possible);
                return runtime.map(Path::to_path_buf);
            }
            return result.certain;
        }
        if let Some(subpath) = subpath {
            if mode.uses_exports() && package.exports.is_some() {
                let targets = typescript_conditional_subpaths(
                    package.exports.as_ref()?,
                    &subpath,
                    false,
                    load,
                    mode,
                    conditions,
                )?;
                return resolve_typescript_candidates(&package.dir, &targets.candidates, visible);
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
            let resolved = resolve_typescript_candidates(&package.dir, &targets.candidates, visible);
            if resolved.is_some() || targets.blocked || targets.candidates.is_empty() {
                return resolved;
            }
            // Only missing generated files can fall back to the unbuilt source.
            return resolve_typescript_workspace_path(package.unbuilt_target_entry(load)?, visible);
        }
        self.typescript_legacy_root(package, visible)
    }

    fn typescript_legacy_root(
        &self,
        package: &WorkspacePackage,
        visible: &dyn VisiblePathLookup,
    ) -> Option<PathBuf> {
        let dir = normalize_path(&package.dir);
        let manifest = self.typescript_entries.get(&dir);
        let entries = [
            manifest.and_then(|m| m.types.as_deref()),
            manifest.and_then(|m| m.main.as_deref()),
            Some("index.js"),
        ];
        for pass in [LegacyPass::Types, LegacyPass::JavaScript] {
            for entry in entries.into_iter().flatten() {
                if let Some(file) = legacy_file(&dir.join(entry), visible, pass) {
                    return Some(file);
                }
            }
        }
        None
    }
}

include!("typescript_conditional.rs");
include!("typescript_path.rs");
