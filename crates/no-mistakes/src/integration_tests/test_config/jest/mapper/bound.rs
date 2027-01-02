/// Each load has its own ordered fallback list. Interleaving the two lists
/// would let a successful require replacement mask an import replacement.
#[derive(Clone)]
pub enum BoundMapper {
    Vitest(std::sync::Arc<crate::codebase::workspace_resolution::VitestResolver>),
    Replacements {
        mappings: Vec<CompiledModuleNameMapping>,
        load: Option<ImportKind>,
    },
}

impl BoundMapper {
    pub(crate) fn matches_specifier(&self, specifier: &str) -> bool {
        let Self::Replacements { mappings, .. } = self else {
            return !specifier.starts_with(['.', '/']);
        };
        mappings
            .iter()
            .any(|entry| entry.regex.find(specifier).is_some())
    }

    pub(crate) fn project_targets(
        &self,
        source: &Path,
        specifier: &str,
        load: ImportKind,
        exists: impl FnMut(&Path) -> bool,
    ) -> Vec<PathBuf> {
        match self {
            Self::Vitest(resolver) => resolver.targets(
                source,
                specifier,
                matches!(load, ImportKind::Require | ImportKind::RequireResolve),
                exists,
            ),
            Self::Replacements { .. } => self
                .resolve_visible(specifier, std::iter::once(load), exists)
                .into_iter()
                .collect(),
        }
    }

    pub(crate) fn resolve_visible(
        &self,
        specifier: &str,
        kinds: impl Iterator<Item = ImportKind>,
        exists: impl FnMut(&Path) -> bool,
    ) -> Option<PathBuf> {
        self.resolve_visible_mapping(specifier, kinds, exists)
            .map(|(_, path)| path)
    }

    pub(crate) fn resolve_visible_mapping(
        &self,
        specifier: &str,
        mut kinds: impl Iterator<Item = ImportKind>,
        mut exists: impl FnMut(&Path) -> bool,
    ) -> Option<(usize, PathBuf)> {
        let Self::Replacements { mappings, .. } = self else {
            return None;
        };
        if !kinds.any(|kind| self.accepts(kind)) {
            return None;
        }
        let (index, captures) = first_mapping(mappings, specifier)?;
        mappings[index].replacements.iter().find_map(|template| {
            let mapped = replace_js_captures(template, specifier, &captures);
            resolve_path_with_extensions(Path::new(&mapped), &mut exists).map(|path| (index, path))
        })
    }

    fn accepts(&self, kind: ImportKind) -> bool {
        let Self::Replacements { load, .. } = self else {
            return false;
        };
        match kind {
            ImportKind::Static | ImportKind::Dynamic | ImportKind::Type => {
                *load != Some(ImportKind::Require)
            }
            ImportKind::Require | ImportKind::RequireResolve => *load != Some(ImportKind::Dynamic),
        }
    }
}

impl ModuleNameMapperResolver<'_> {
    pub(crate) fn bind_for_graph(&self, importer: &Path) -> Vec<BoundMapper> {
        let mut import = self.mappings.clone();
        let mut require = self.mappings.clone();
        let mut distinct = false;
        for (entry, other) in import.iter_mut().zip(&mut require) {
            for (target, alternate) in entry.replacements.iter_mut().zip(&mut other.replacements) {
                // Capture templates need the actual import before expansion.
                if target.contains('$') || Path::new(target).is_absolute() {
                    continue;
                }
                let require_from = entry
                    .require_from
                    .as_deref()
                    .filter(|_| !target.starts_with('.') && !Path::new(target).is_absolute());
                for (name, kind) in [
                    (&mut *target, ImportKind::Dynamic),
                    (&mut *alternate, ImportKind::Require),
                ] {
                    let (from, load) = require_from.map_or((importer, kind), |origin| {
                        (origin, ImportKind::RequireResolve)
                    });
                    if let Some(path) = self.inner.resolve_for_load(name, from, load) {
                        *name = slash_path(&path);
                    }
                }
                distinct |= target != alternate;
            }
        }
        let mut variants = vec![BoundMapper::Replacements {
            mappings: import,
            load: distinct.then_some(ImportKind::Dynamic),
        }];
        if distinct {
            variants.push(BoundMapper::Replacements {
                mappings: require,
                load: Some(ImportKind::Require),
            });
        }
        variants
    }
}
