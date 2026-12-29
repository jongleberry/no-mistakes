fn import_kind(type_only: bool) -> ImportKind {
    if type_only {
        ImportKind::Type
    } else {
        ImportKind::Static
    }
}

fn merge_star_binding<'a>(left: Binding<'a>, right: Binding<'a>) -> Binding<'a> {
    match (left, right) {
        (Binding::Missing, binding) | (binding, Binding::Missing) => binding,
        (left, right) if left == right => left,
        _ => Binding::Unknown,
    }
}

impl<'a> Modules<'a> {
    fn follow(
        &self,
        file: &Path,
        specifier: &str,
        name: &'a str,
        type_lookup: bool,
        kind: ImportKind,
        seen: &mut FxHashSet<ExportKey<'a>>,
    ) -> Binding<'a> {
        if !type_lookup {
            if let Some(target) = self
                .graph
                .resolved_runtime_import_file_for_kind(file, specifier, kind)
            {
                return self.resolve(target, name, false, seen);
            }
        }
        match self.target(file, specifier, kind) {
            Some(ImportTarget::File(target)) => self.resolve(target, name, type_lookup, seen),
            Some(ImportTarget::External) => Binding::External,
            _ => Binding::Unknown,
        }
    }
}
