pub(crate) fn same_jvm_namespace(
    file: &LangFileFacts,
    target: &LangFileFacts,
    reference: &str,
    kind: EdgeKind,
    symbols: &crate::codebase::lang_frontends::CorrespondenceFacts,
) -> bool {
    if !same_lang_package(file, target) {
        return false;
    }
    if kind == EdgeKind::KotlinReference {
        return symbols.kotlin(&file.path).is_some_and(|file| {
            let namespace = symbols
                .kotlin(&target.path)
                .map(|kt| kt.namespace.as_str())
                .or_else(|| jvm_namespace(target));
            namespace == Some(file.namespace.as_str())
                && !file.imports.contains_key(reference)
                && (file.calls.contains(reference) || file.type_references.contains(reference))
        });
    }
    kind == EdgeKind::JavaReference
        && symbols
            .subject(&file.path)
            .is_some_and(|facts| facts.references.contains(reference))
        && !file
            .imports
            .iter()
            .any(|import| import.rsplit('.').next() == Some(reference))
        && jvm_namespace(file).is_some_and(|namespace| jvm_namespace(target) == Some(namespace))
}

fn jvm_namespace(file: &LangFileFacts) -> Option<&str> {
    file.module
        .as_deref()
        .map(|module| module.rsplit_once('.').map_or("", |(ns, _)| ns))
}
