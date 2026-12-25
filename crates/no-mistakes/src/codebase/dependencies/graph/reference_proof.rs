/// What one file writes, for judging names in another package.
struct Written<'a> {
    reached: Vec<(&'a str, &'a str)>,
    pins: Vec<(&'a str, &'a str)>,
}

impl<'a> Written<'a> {
    fn new(facts: &'a LangFactMap, file: &'a LangFileFacts) -> Self {
        Self {
            reached: reached_modules(facts, file),
            pins: module_pins(facts, file),
        }
    }

    /// A name in another package links only along what the file writes. Its own
    /// module name is not written, so it counts for nothing here.
    fn links(
        &self,
        facts: &'a LangFactMap,
        file: &'a LangFileFacts,
        target: &LangFileFacts,
        imports: &ReferenceImports<'_>,
        reference: &str,
    ) -> bool {
        module_reached(&self.reached, target)
            || impl_proven(facts, file, target, reference)
            || (!module_pinned_elsewhere(&self.pins, target)
                && target
                    .module
                    .as_deref()
                    .is_some_and(|module| imports.reaches(module, reference, false)))
    }
}

/// The types whose `impl` in `target` declares `reference`, and that `file` names.
fn named_owners<'a>(
    facts: &'a LangFactMap,
    file: &'a LangFileFacts,
    target: &LangFileFacts,
    reference: &'a str,
) -> impl Iterator<Item = &'a str> + 'a {
    facts
        .rust_members
        .get(&target.path)
        .into_iter()
        .flat_map(|members| &members.impl_members)
        .filter(move |(member, _)| member == reference)
        .map(|(_, owner)| owner.as_str())
        .filter(|owner| file.references.iter().any(|name| name == owner))
}

fn declares_in(facts: &LangFactMap, file: &LangFileFacts, package: &Option<String>, name: &str) -> bool {
    file.resolved_imports
        .iter()
        .chain(&file.named_imports)
        .filter_map(|path| facts.files.get(path))
        .any(|other| &other.package == package && other.declarations.iter().any(|item| item == name))
}

/// The type of an `impl` in `target` is one that `file` imports from that
/// package, and `file` calls the member as a method or writes it after the type.
fn impl_proven(
    facts: &LangFactMap,
    file: &LangFileFacts,
    target: &LangFileFacts,
    reference: &str,
) -> bool {
    let Some(source) = facts.rust_members.get(&file.path) else {
        return false;
    };
    let called = source.method_calls.contains(reference);
    let after = source.written_after.get(reference);
    named_owners(facts, file, target, reference).any(|owner| {
        // A type that `target` declares itself is another one of that name,
        // unless `file` imports `target`.
        (called || after.is_some_and(|names| names.contains(owner)))
            && (!target.declarations.iter().any(|item| item == owner)
                || file.resolved_imports.contains(&target.path)
                || file.named_imports.contains(&target.path))
            && declares_in(facts, file, &target.package, owner)
    })
}
