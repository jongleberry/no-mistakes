use super::{ExpandedArgs, HelperValue, Modules, OPAQUE_SPREAD};
use crate::schema::ImportRef;
use crate::test_flow::Class;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::path::Path;

pub(in crate::test_flow::evaluate) struct Constructed<'a, T> {
    pub file: &'a Path,
    pub class: &'a Class,
    pub properties: FxHashMap<&'a str, T>,
    pub params: FxHashMap<SymbolId, T>,
}

pub(in crate::test_flow::evaluate) fn resolve_object<'a, T: HelperValue>(
    modules: &dyn Modules<'a>,
    importer: &'a Path,
    import: Option<&ImportRef>,
    args: &ExpandedArgs<'_, T>,
    is_page: impl Fn(&T) -> bool,
) -> Result<Option<Constructed<'a, T>>, &'static str> {
    if args.evaluated.iter().any(HelperValue::is_unknown_event) {
        return Err("could not resolve the Playwright event name");
    }
    let class_target = import.and_then(|import| modules.class(importer, import));
    let any_fixture = args.evaluated.iter().any(HelperValue::carries);
    if args.opaque_spread && (any_fixture || class_target.is_some()) {
        return Err(OPAQUE_SPREAD);
    }
    if !any_fixture {
        return Ok(None);
    }
    let (file, class) =
        class_target.ok_or("could not resolve a supported page-object class or constructor")?;
    let properties = class
        .constructor_properties
        .iter()
        .map(|(name, index)| {
            (
                name.as_str(),
                args.evaluated
                    .get(*index)
                    .cloned()
                    .unwrap_or_else(T::unknown),
            )
        })
        .collect::<FxHashMap<_, _>>();
    if !properties.values().any(is_page) {
        return Err("could not bind the page fixture to a page-object constructor property");
    }
    let params = class
        .params
        .iter()
        .filter_map(|(symbol, index)| Some((*symbol, args.evaluated.get(*index)?.clone())))
        .collect();
    Ok(Some(Constructed {
        file,
        class,
        properties,
        params,
    }))
}
