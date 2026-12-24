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
    /// The Dart libraries that the file can name things from. Only these count
    /// for a Dart file, whatever its module or a declared name is called.
    libraries: Option<BTreeSet<usize>>,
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
        match kind {
            EdgeKind::GoReference => Self::go(file, facts),
            EdgeKind::DartReference => Self {
                libraries: Some(facts.dart_libraries.visible_from(&file.path)),
                ..Self::default()
            },
            _ => Self::new(file),
        }
    }

    /// `by_name` also accepts a name that only matches some imported text.
    fn reaches(&self, module: &str, reference: &str, by_name: bool) -> bool {
        // Exact module matches also have equal stems. The emitter indexes
        // these two module-wide cases once for all references in a file.
        self.open_modules.contains(module)
            || self.stems.contains(&reference_stem(module))
            || self.matches_reference(
                module,
                reference,
                by_name && self.exact.contains(reference),
            )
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
    match kind {
        EdgeKind::GoImport => facts.go_modules(&file.path, import),
        // Each URI is resolved to a file, in `resolved_imports`.
        EdgeKind::DartImport => Vec::new(),
        _ => vec![import],
    }
}

fn reference_stem(value: &str) -> Option<&str> {
    Path::new(value).file_stem().and_then(|name| name.to_str())
}

/// A Rust file whose package manifest and syntax were read, and that no other
/// package compiles. Only between two such files can a name be judged by its
/// package.
fn crate_bound(kind: EdgeKind, facts: &LangFactMap, file: &LangFileFacts) -> bool {
    kind == EdgeKind::RustUse && !facts.unbound_files.contains(&file.path)
}

/// How a referenced name can lead from one file to another.
enum NameMatch {
    /// By module, and by a name found anywhere in the imports.
    Open,
    /// By module only: the same Rust package, or one in its closure.
    Module,
    /// Never: the source package cannot use code from the target package.
    Never,
}

/// `reach` is the closure of the source package, when it is proven.
fn name_match(
    bound: bool,
    reach: Option<&BTreeSet<String>>,
    file: &LangFileFacts,
    target: &LangFileFacts,
) -> NameMatch {
    if !bound {
        return NameMatch::Open;
    }
    if file.package == target.package {
        return NameMatch::Module;
    }
    match (reach, &target.package) {
        (Some(reach), Some(package)) if reach.contains(package) => NameMatch::Module,
        (Some(_), Some(_)) => NameMatch::Never,
        _ => NameMatch::Open,
    }
}

fn closure_of<'a>(facts: &'a LangFactMap, file: &LangFileFacts) -> Option<&'a BTreeSet<String>> {
    facts.crate_reach.get(file.package.as_ref()?)
}

fn reference_target_allowed(
    kind: EdgeKind,
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    reference: &str,
) -> bool {
    let imports = ReferenceImports::for_kind(kind, file, facts);
    if let Some(libraries) = &imports.libraries {
        let library = facts.dart_libraries.library_of(&target.path);
        return library.is_some_and(|library| libraries.contains(&library));
    }
    let bound = crate_bound(kind, facts, file) && crate_bound(kind, facts, target);
    // Written paths, followed through declared dependencies, count everywhere.
    let written = || {
        file.resolved_imports.contains(&target.path) || file.named_imports.contains(&target.path)
    };
    match name_match(bound, closure_of(facts, file), file, target) {
        NameMatch::Open => imports.allows(file, target, reference, true),
        NameMatch::Module => written() || imports.allows(file, target, reference, false),
        NameMatch::Never => written(),
    }
}
