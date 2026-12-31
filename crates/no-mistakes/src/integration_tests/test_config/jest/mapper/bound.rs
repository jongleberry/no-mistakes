/// Each load has its own ordered fallback list. Interleaving the two lists
/// would let a successful require replacement mask an import replacement.
#[derive(Clone)]
pub struct BoundMapper {
    mappings: Vec<CompiledModuleNameMapping>,
    load: Option<ImportKind>,
}

impl BoundMapper {
    pub(crate) fn matches_specifier(&self, specifier: &str) -> bool {
        self.mappings
            .iter()
            .any(|entry| entry.regex.find(specifier).is_some())
    }

    pub(crate) fn resolve_visible(
        &self,
        specifier: &str,
        mut kinds: impl Iterator<Item = ImportKind>,
        mut exists: impl FnMut(&Path) -> bool,
    ) -> Option<PathBuf> {
        if !kinds.any(|kind| self.accepts(kind)) {
            return None;
        }
        apply_compiled_mapper(&self.mappings, specifier)
            .into_iter()
            .find_map(|mapped| resolve_path_with_extensions(Path::new(&mapped), &mut exists))
    }

    fn accepts(&self, kind: ImportKind) -> bool {
        match kind {
            ImportKind::Static | ImportKind::Dynamic | ImportKind::Type => {
                self.load != Some(ImportKind::Require)
            }
            ImportKind::Require | ImportKind::RequireResolve => {
                self.load != Some(ImportKind::Dynamic)
            }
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
        let mut variants = vec![BoundMapper {
            mappings: import,
            load: distinct.then_some(ImportKind::Dynamic),
        }];
        if distinct {
            variants.push(BoundMapper {
                mappings: require,
                load: Some(ImportKind::Require),
            });
        }
        variants
    }
}
