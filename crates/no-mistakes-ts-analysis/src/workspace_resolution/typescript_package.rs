include!("typescript_manifest.rs");

pub(crate) struct TypeScriptLoad<'a> {
    pub suffixes: Option<&'a [String]>,
    pub missing: Option<&'a dyn Fn(&Path)>,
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
        let mut compiler = CompilerConditions {
            ranges: &self.type_versions.conditions,
            installed: self.type_versions.compiler(importer),
            current: None,
            pending: Vec::new(),
        };
        let resolve = |compiler: &mut CompilerConditions<'_>| {
            self.typescript_target_for_compiler(specifier, importer, visible, &request, compiler)
        };
        let first = resolve(&mut compiler);
        if compiler.pending.is_empty() {
            return first;
        }
        let mut outcomes = std::collections::BTreeSet::from([first]);
        while let Some(range) = compiler.pending.pop() {
            compiler.current = Some(range);
            outcomes.insert(resolve(&mut compiler));
        }
        if outcomes.len() == 1 {
            return outcomes.pop_first().flatten();
        }
        self.record_version_gap(specifier, importer, visible, outcomes.into_iter().flatten().collect());
        request.runtime.map(Path::to_path_buf)
    }

    fn typescript_target_for_compiler(
        &self,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
        request: &TypeScriptLoad<'_>,
        compiler: &mut CompilerConditions<'_>,
    ) -> Option<PathBuf> {
        if request.mode == TypeScriptResolutionMode::Classic {
            return None;
        }
        if !specifier.starts_with('#') {
            return self.typescript_package_target(specifier, specifier, importer, visible, request, compiler);
        }
        if !request.mode.uses_exports() {
            return None;
        }
        let package = self.nearest_package(importer)?;
        let targets = typescript_conditional_subpaths(
            package.imports.as_ref()?,
            specifier,
            true,
            request,
            compiler,
        )?;
        // A bare redirect ends the list of local alternatives. It may
        // still provide types ahead of an earlier JavaScript fallback.
        let end = targets.candidates.iter().position(|path| !path.starts_with("./"))
            .unwrap_or(targets.candidates.len());
        resolve_typescript_candidates(&package.dir, &targets.candidates[..end], request.files(visible), || {
            self.typescript_package_target(
                targets.candidates.get(end)?, specifier, importer, visible, request, compiler,
            )
        })
    }

    fn typescript_package_target(
        &self,
        specifier: &str,
        original: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
        request: &TypeScriptLoad<'_>,
        compiler: &mut CompilerConditions<'_>,
    ) -> Option<PathBuf> {
        let TypeScriptLoad { kind: load, mode, runtime, .. } = *request;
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
                    request,
                    compiler,
                )?;
                return resolve_typescript_candidates(&package.dir, &targets.candidates, request.files(visible), || None);
            }
            return resolve_typescript_workspace_path(
                &package.dir.join(subpath.strip_prefix("./")?),
                request.files(visible),
            );
        }
        if mode.uses_exports() && package.exports.is_some() {
            let exports = package.exports.as_ref()?;
            let root = exports.get(".").unwrap_or(exports);
            let targets = typescript_conditional_root(root, false, request, compiler);
            let resolved = resolve_typescript_candidates(&package.dir, &targets.candidates, request.files(visible), || None);
            if resolved.is_some() || targets.blocked || targets.candidates.is_empty() {
                return resolved;
            }
            // Only missing generated files can fall back to the unbuilt source.
            return resolve_typescript_workspace_path(package.unbuilt_target_entry(load)?, request.files(visible));
        }
        self.typescript_legacy_root(package, request.files(visible))
    }

    fn typescript_legacy_root(
        &self,
        package: &WorkspacePackage,
        files: TypeScriptFiles<'_>,
    ) -> Option<PathBuf> {
        let dir = normalize_path(&package.dir);
        let manifest = self.typescript_entries.get(&dir);
        let entries = [
            manifest.and_then(|m| m.types.as_deref()),
            manifest.and_then(|m| m.main.as_deref()),
            Some("index.js"),
        ];
        for pass in [FilePass::Types, FilePass::JavaScript] {
            for entry in entries.into_iter().flatten() {
                let path = dir.join(entry);
                if let Some(file) = legacy_file(&path, files.manifest(&path), pass) {
                    return Some(file);
                }
            }
        }
        None
    }
}

include!("typescript_conditional.rs");
include!("typescript_path.rs");
