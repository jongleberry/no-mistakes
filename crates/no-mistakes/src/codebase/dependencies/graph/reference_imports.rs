include!("reference_reached.rs");

#[cfg(feature = "test-instrumentation")]
thread_local! {
    static IMPORT_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Default)]
struct ReferenceImports<'a> {
    exact: BTreeSet<&'a str>,
    /// Modules where every referenced name is reachable.
    open_modules: BTreeSet<&'a str>,
    qualified: BTreeSet<(&'a str, &'a str)>,
    stems: BTreeSet<Option<&'a str>>,
}

impl<'a> ReferenceImports<'a> {
    fn new(file: &'a LangFileFacts) -> Self {
        let mut index = Self::default();
        for import in file.imports.iter().chain(&file.path_modules) {
            #[cfg(feature = "test-instrumentation")]
            IMPORT_VISITS.with(|count| count.set(count.get() + 1));
            index.exact.insert(import);
            index.stems.insert(reference_stem(import));
            // A dotted prefix reaches every reference. Slash qualification
            // requires the entire remaining suffix, including nested slashes.
            for (offset, _) in import.match_indices('.') {
                index.open_modules.insert(&import[..offset]);
            }
            for (offset, _) in import.match_indices('/') {
                index
                    .qualified
                    .insert((&import[..offset], &import[offset + 1..]));
            }
        }
        index
    }

    /// A Go name is reached only in a module that an import path leads to.
    fn go(file: &'a LangFileFacts, facts: &'a LangFactMap) -> Self {
        let mut index = Self::default();
        for import in &file.imports {
            #[cfg(feature = "test-instrumentation")]
            IMPORT_VISITS.with(|count| count.set(count.get() + 1));
            index
                .open_modules
                .extend(facts.go_modules(&file.path, import));
        }
        index
    }

    fn for_kind(kind: EdgeKind, file: &'a LangFileFacts, facts: &'a LangFactMap) -> Self {
        if kind == EdgeKind::GoReference {
            Self::go(file, facts)
        } else {
            let mut imports = Self::new(file);
            if kind == EdgeKind::ElixirReference {
                // A fully written module names its declaration directly. Do not
                // open its prefix or make other modules with the same tail visible.
                imports.exact.extend(
                    file.references.iter().map(String::as_str).filter(|name| name.contains('.')),
                );
            }
            imports
        }
    }

    /// `by_name` also accepts a name that only matches some imported text.
    fn reaches(&self, module: &str, reference: &str, by_name: bool) -> bool {
        // Exact module matches also have equal stems. The emitter indexes
        // these two module-wide cases once for all references in a file.
        self.open_modules.contains(module)
            || self.stems.contains(&reference_stem(module))
            || self.matches_reference(module, reference, by_name && self.exact.contains(reference))
    }

    fn matches_reference(&self, module: &str, reference: &str, exact: bool) -> bool {
        exact || self.qualified.contains(&(module, reference))
    }

    fn allows(
        &self,
        file: &LangFileFacts,
        target: &LangFileFacts,
        reference: &str,
        by_name: bool,
    ) -> bool {
        (file.module.is_some() && file.module == target.module)
            || ((file.module.is_none() || reference.contains("::"))
                && same_lang_package(file, target))
            || target
                .module
                .as_deref()
                .is_some_and(|module| self.reaches(module, reference, by_name))
    }
}

/// The modules that one import of `file` leads to, for an import edge.
fn imported_modules<'a>(
    facts: &'a LangFactMap,
    file: &LangFileFacts,
    import: &'a str,
    kind: EdgeKind,
) -> Vec<&'a str> {
    if kind == EdgeKind::GoImport {
        facts.go_modules(&file.path, import)
    } else {
        vec![import]
    }
}

fn reference_stem(value: &str) -> Option<&str> {
    Path::new(value).file_stem().and_then(|name| name.to_str())
}
