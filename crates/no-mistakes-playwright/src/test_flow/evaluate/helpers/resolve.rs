use super::{Arc, Function, Modules, Path, Value};
pub(in crate::test_flow::evaluate) type Followable<'a> =
    Result<(&'a Path, &'a Function), &'static str>;

/// The name of a called identifier or import, and the function it resolves to.
/// No function means the call is not one the check can follow at all.
pub(in crate::test_flow::evaluate) fn resolve<'a>(
    modules: &dyn Modules<'a>,
    file: &'a Path,
    callee: &Value,
    imported: impl FnOnce(oxc_semantic::SymbolId) -> Option<(&'a Path, &'a str)>,
) -> (Option<Arc<str>>, Option<Followable<'a>>) {
    let function = |file: &'a Path, local: &str| {
        let lowered = modules.file_facts(file)?.functions.get(local)?;
        Some(match lowered {
            Ok(function) => Ok((file, function)),
            Err(reason) => Err(*reason),
        })
    };
    match callee {
        Value::Binding(symbol) => {
            if let Some((source, local)) = imported(*symbol) {
                return (Some(local.into()), function(source, local));
            }
            let binding = modules
                .file_facts(file)
                .and_then(|facts| facts.names.get(symbol));
            if let Some(body) = modules
                .file_facts(file)
                .and_then(|facts| facts.nested.get(symbol))
            {
                let target = body
                    .as_ref()
                    .map(|func| (file, func))
                    .map_err(|reason| *reason);
                return (binding.map(|(name, _)| name.clone()), Some(target));
            }
            let target = binding
                .filter(|(_, top_level)| *top_level)
                .and_then(|(name, _)| function(file, name));
            (binding.map(|(name, _)| name.clone()), target)
        }
        Value::Import(import) => {
            let target = modules
                .export(file, import)
                .and_then(|(file, local)| function(file, local));
            let name = if import.name.as_ref() == "default" {
                format!("default import of {}", import.specifier)
            } else {
                import.name.to_string()
            };
            (Some(name.into()), target)
        }
        _ => (None, None),
    }
}
