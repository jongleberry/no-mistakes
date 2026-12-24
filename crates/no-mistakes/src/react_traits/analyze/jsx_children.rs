use crate::codebase::ts_source::facts::react_analysis::component::RenderedChild;
use crate::react_traits::analyze::import_table::ImportTable;
use crate::react_traits::analyze::jsx_resolve::{element_root_and_suffix, resolve_target};
use std::collections::HashMap;
use std::path::Path;

#[cfg(test)]
mod tests;

/// The component an element renders: one declared in this file, or one that an
/// import brings in, which the request still has to resolve.
pub(crate) fn jsx_element_child(
    elem: &oxc_ast::ast::JSXElement<'_>,
    import_table: &ImportTable,
    local_components: &HashMap<String, String>,
    file_path: &Path,
) -> Option<RenderedChild> {
    let (root_name, member_suffix) = element_root_and_suffix(&elem.opening_element.name);
    let root = root_name?;
    let (module, name) = resolve_target(
        &root,
        member_suffix.as_deref(),
        import_table,
        local_components,
        file_path,
    )?;
    let specifier = import_table
        .contains_key(&root)
        .then_some(&module)
        .and_then(|module| module.to_str())
        .map(str::to_owned);
    Some(RenderedChild { name, specifier })
}
