use super::syntax;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::{ReferenceId, Semantic, SymbolId};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub struct ReceiverImport {
    pub module: String,
    pub imported: String,
    pub receiver: String,
}

#[derive(Default)]
pub(super) struct Bindings {
    pub shadowed: HashSet<ReferenceId>,
    pub pending: HashMap<ReferenceId, ReceiverImport>,
}

enum Origin {
    Framework,
    Imported(ReceiverImport),
    Local,
}

pub(super) fn bindings(semantic: &Semantic<'_>) -> Bindings {
    let scopes = semantic.scoping();
    let mut result = Bindings::default();
    for id in scopes.symbol_ids() {
        let receiver = scopes.symbol_name(id);
        if !matches!(receiver, "vi" | "jest") {
            continue;
        }
        // Unresolved runner globals have no symbol and remain accepted.
        let refs = scopes.get_resolved_reference_ids(id);
        match origin(semantic, id, receiver) {
            Origin::Framework => {}
            Origin::Local => result.shadowed.extend(refs.iter().copied()),
            Origin::Imported(import) => {
                result
                    .pending
                    .extend(refs.iter().map(|&r| (r, import.clone())));
            }
        }
    }
    result
}

fn origin(semantic: &Semantic<'_>, mut id: SymbolId, receiver: &str) -> Origin {
    let scopes = semantic.scoping();
    let mut visited = HashSet::new();
    while visited.insert(id) {
        let node = scopes.symbol_declaration(id);
        match semantic.nodes().kind(node) {
            AstKind::ImportSpecifier(binding) => {
                let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(node) else {
                    break;
                };
                if import.import_kind.is_type() || binding.import_kind.is_type() {
                    break;
                }
                let module = no_mistakes_ts_facts::ast::js_literal(&import.source);
                let imported = binding.imported.name();
                if framework_export(&module, imported.as_str(), receiver) {
                    return Origin::Framework;
                }
                if !matches!(module.as_ref(), "vitest" | "@jest/globals") {
                    return Origin::Imported(ReceiverImport {
                        module: module.into_owned(),
                        imported: imported.to_string(),
                        receiver: receiver.to_string(),
                    });
                }
                break;
            }
            AstKind::VariableDeclarator(decl) if !scopes.symbol_is_mutated(id) => {
                if commonjs_binding(semantic, decl, id) {
                    return Origin::Framework;
                }
                let Some(Expression::Identifier(alias)) =
                    decl.init.as_ref().map(unwrap_ts_wrappers)
                else {
                    break;
                };
                let Some(target) = alias
                    .reference_id
                    .get()
                    .and_then(|r| scopes.get_reference(r).symbol_id())
                else {
                    break;
                };
                id = target;
            }
            _ => break,
        }
    }
    Origin::Local
}

pub fn framework_export(source: &str, imported: &str, local: &str) -> bool {
    matches!(
        (source, imported, local),
        ("vitest", "vi" | "vitest", "vi") | ("@jest/globals", "jest", "jest")
    )
}

fn commonjs_binding(
    semantic: &Semantic<'_>,
    declaration: &VariableDeclarator<'_>,
    id: SymbolId,
) -> bool {
    let Some(value) = declaration.init.as_ref().map(unwrap_ts_wrappers) else {
        return false;
    };
    let local = semantic.scoping().symbol_name(id);
    match &declaration.id {
        BindingPattern::ObjectPattern(object) => {
            let Some(source) = required_module(semantic, value) else {
                return false;
            };
            object.properties.iter().any(|property| {
                let BindingPattern::BindingIdentifier(binding) = &property.value else {
                    return false;
                };
                binding.symbol_id.get() == Some(id)
                    && property.key.static_name().is_some_and(|name| {
                        name.as_str()
                            .is_some_and(|key| framework_export(&source, key, local))
                    })
            })
        }
        BindingPattern::BindingIdentifier(_) => {
            let Some(member) = value.as_member_expression() else {
                return false;
            };
            let Some(name) = member.static_property_name().and_then(|key| key.as_str()) else {
                return false;
            };
            required_module(semantic, unwrap_ts_wrappers(member.object()))
                .is_some_and(|source| framework_export(&source, name, local))
        }
        _ => false,
    }
}

fn required_module(semantic: &Semantic<'_>, value: &Expression<'_>) -> Option<String> {
    let Expression::CallExpression(call) = value else {
        return None;
    };
    let Expression::Identifier(loader) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if loader.name != "require" || !semantic.is_reference_to_global_variable(loader) {
        return None;
    }
    if call.optional || call.arguments.len() != 1 {
        return None;
    }
    syntax::literal_arg(call.arguments.first()?)
}
