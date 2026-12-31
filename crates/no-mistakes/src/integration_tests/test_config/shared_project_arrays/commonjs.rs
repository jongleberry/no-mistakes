use super::ImportBinding;
use oxc_ast::ast::BindingPattern;
use std::collections::BTreeMap;

pub(in super::super) fn commonjs_bindings(
    pattern: &BindingPattern<'_>,
    source: String,
    imported: String,
    bindings: &mut BTreeMap<String, ImportBinding>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(identifier) => {
            bindings.insert(
                identifier.name.to_string(),
                ImportBinding { source, imported },
            );
        }
        // A destructured direct require is equivalent to a static named import.
        // Aliases stay exact; computed/rest patterns remain intentionally dynamic.
        BindingPattern::ObjectPattern(object) if imported == "default" => {
            for property in &object.properties {
                if property.key.is_computed() {
                    continue;
                }
                let Some(imported) =
                    crate::integration_tests::test_config::shared_literals::property_key_name(
                        &property.key,
                    )
                else {
                    continue;
                };
                let BindingPattern::BindingIdentifier(local) = &property.value else {
                    continue;
                };
                bindings.insert(
                    local.name.to_string(),
                    ImportBinding {
                        source: source.clone(),
                        imported,
                    },
                );
            }
        }
        _ => {}
    }
}
