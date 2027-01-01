//! A spread of a local function returning only a literal map has a bounded
//! set of targets. Preserve property order for Jest's first-match semantics.
mod entries;
mod ts_jest;
use super::{
    factory, shared, BTreeMap, Expression, JestRawOptions, ObjectExpression, ObjectPropertyKind,
    Program,
};
use crate::integration_tests::test_config::shared_project_arrays::parameterless_functions;
pub(super) use entries::extract;
use entries::{mapper_entry, upsert_entry};

impl JestRawOptions {
    pub(in super::super) fn record_mapper_pattern(&mut self, property: &ObjectPropertyKind<'_>) {
        let key = match property {
            ObjectPropertyKind::ObjectProperty(prop) if !prop.key.is_computed() => {
                shared::property_key_name(&prop.key)
            }
            _ => None,
        };
        if let (Some(patterns), Some(key)) = (&mut self.unread_mapper_patterns, key) {
            patterns.push(key);
        } else {
            self.unread_mapper_patterns = None;
        }
    }

    pub(in super::super) fn write_module_settings(
        &mut self,
        jest: &mut Option<Box<crate::integration_tests::types::JestMatchers>>,
    ) {
        if self.mapper_unread || !matches!(self.module_extensions, super::ModuleExtensions::Inherit)
        {
            let settings = jest.get_or_insert_default();
            settings.module_extensions = std::mem::take(&mut self.module_extensions);
            settings.unread_mapper_patterns = self.unread_mapper_patterns.take();
        }
    }
}

pub(super) fn recover<'a>(
    program: &'a Program<'a>,
    object: &'a ObjectExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    source: &str,
    scope: &super::Scope<'_>,
    options: &mut JestRawOptions,
) -> Option<()> {
    let value = shared::property_expression_deep(object, "moduleNameMapper", bindings)?;
    let Expression::ObjectExpression(map) = shared::expression_value(value, bindings) else {
        return None;
    };
    let functions = parameterless_functions(program);
    let reassigned = shared::reassigned_program_names(program);
    let mut entries = Vec::new();
    let mut require_froms = BTreeMap::new();
    for item in &map.properties {
        if let ObjectPropertyKind::SpreadProperty(spread) = item {
            let Expression::CallExpression(call) = &spread.argument else {
                return None;
            };
            let Expression::Identifier(id) = &call.callee else {
                return None;
            };
            if reassigned.contains(id.name.as_str()) {
                return None;
            }
            let body = functions.get(id.name.as_str())?;
            if !call.arguments.is_empty() || body.statements.len() != 1 {
                return None;
            }
            let Expression::ObjectExpression(extra) = factory::last_return(body)? else {
                return None;
            };
            for property in &extra.properties {
                let (entry, require_from) = mapper_entry(property, bindings, source, scope)?;
                upsert_entry(&mut entries, &mut require_froms, entry, require_from);
            }
        } else {
            let (entry, require_from) = mapper_entry(item, bindings, source, scope)?;
            upsert_entry(&mut entries, &mut require_froms, entry, require_from);
        }
    }
    options.module_name_mapper = entries;
    options.require_resolve_mappers = require_froms;
    options.mapper_unread = false;
    Some(())
}
