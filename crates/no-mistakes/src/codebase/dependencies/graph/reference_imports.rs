#[cfg(feature = "test-instrumentation")]
thread_local! {
    static IMPORT_VISITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Default)]
struct ReferenceImports<'a> {
    exact: BTreeSet<&'a str>,
    prefixes: BTreeSet<&'a str>,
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
                index.prefixes.insert(&import[..offset]);
            }
            for (offset, _) in import.match_indices('/') {
                index
                    .qualified
                    .insert((&import[..offset], &import[offset + 1..]));
            }
        }
        index
    }

    fn reaches(&self, module: &str, reference: &str) -> bool {
        // Exact module matches also have equal stems. The emitter indexes
        // these two module-wide cases once for all references in a file.
        self.prefixes.contains(module)
            || self.stems.contains(&reference_stem(module))
            || self.matches_reference(module, reference, self.exact.contains(reference))
    }

    fn matches_reference(&self, module: &str, reference: &str, exact: bool) -> bool {
        exact || self.qualified.contains(&(module, reference))
    }

    fn allows(&self, file: &LangFileFacts, target: &LangFileFacts, reference: &str) -> bool {
        (file.module.is_some() && file.module == target.module)
            || ((file.module.is_none() || reference.contains("::"))
                && same_lang_package(file, target))
            || target
                .module
                .as_deref()
                .is_some_and(|module| self.reaches(module, reference))
    }
}

fn reference_stem(value: &str) -> Option<&str> {
    Path::new(value).file_stem().and_then(|name| name.to_str())
}

fn reference_target_allowed(file: &LangFileFacts, target: &LangFileFacts, reference: &str) -> bool {
    ReferenceImports::new(file).allows(file, target, reference)
}
