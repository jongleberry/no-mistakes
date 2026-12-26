use super::syntax;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::{ReferenceId, Semantic, SymbolId};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub struct ReceiverImport {
    pub module: Option<String>,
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
    let mut key = None;
    while visited.insert(id) {
        let node = scopes.symbol_declaration(id);
        match semantic.nodes().kind(node) {
            AstKind::ImportSpecifier(_)
            | AstKind::ImportDefaultSpecifier(_)
            | AstKind::ImportNamespaceSpecifier(_) => {
                let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(node) else {
                    break;
                };
                if import.import_kind.is_type() {
                    break;
                }
                let module = no_mistakes_ts_facts::ast::js_literal(&import.source);
                let imported = match (semantic.nodes().kind(node), key) {
                    (AstKind::ImportSpecifier(binding), None) if !binding.import_kind.is_type() => {
                        binding.imported.name().to_string()
                    }
                    (AstKind::ImportNamespaceSpecifier(_), Some(name)) => name,
                    (AstKind::ImportDefaultSpecifier(_), None) => "default".to_owned(),
                    _ => return uncertain(receiver),
                };
                if framework_export(&module, &imported, receiver) {
                    return Origin::Framework;
                }
                if !matches!(module.as_ref(), "vitest" | "@jest/globals") {
                    return Origin::Imported(ReceiverImport {
                        module: Some(module.into_owned()),
                        imported,
                        receiver: receiver.to_string(),
                    });
                }
                break;
            }
            AstKind::VariableDeclarator(decl) => {
                if scopes.symbol_is_mutated(id) {
                    return uncertain(receiver);
                }
                let Some(mut value) = decl.init.as_ref().map(unwrap_ts_wrappers) else {
                    break;
                };
                if let BindingPattern::ObjectPattern(object) = &decl.id {
                    let Some(name) = object.properties.iter().find_map(|property| {
                        let BindingPattern::BindingIdentifier(binding) = &property.value else {
                            return None;
                        };
                        if binding.symbol_id.get() != Some(id) {
                            return None;
                        }
                        property.key.static_name()?.as_str().map(str::to_owned)
                    }) else {
                        return uncertain(receiver);
                    };
                    if key.replace(name).is_some() {
                        return uncertain(receiver);
                    }
                } else if !matches!(decl.id, BindingPattern::BindingIdentifier(_)) {
                    return uncertain(receiver);
                }
                if let Some(member) = value.as_member_expression() {
                    let Some(name) = member.static_property_name().and_then(|k| k.as_str()) else {
                        return uncertain(receiver);
                    };
                    if key.replace(name.to_owned()).is_some() {
                        return uncertain(receiver);
                    }
                    value = unwrap_ts_wrappers(member.object());
                }
                if let Some(module) = required_module(semantic, value) {
                    if key.is_some_and(|name| framework_export(&module, &name, receiver)) {
                        return Origin::Framework;
                    }
                    break;
                }
                let Expression::Identifier(alias) = value else {
                    // A literal object or a shadowed require is a local stand-in.
                    if matches!(value, Expression::ObjectExpression(_) if key.is_none())
                        || matches!(value, Expression::CallExpression(call)
                            if matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(loader)
                                if loader.name == "require" && !semantic.is_reference_to_global_variable(loader)))
                    {
                        break;
                    }
                    return uncertain(receiver);
                };
                let Some(target) = alias
                    .reference_id
                    .get()
                    .and_then(|r| scopes.get_reference(r).symbol_id())
                else {
                    return uncertain(receiver);
                };
                id = target;
            }
            _ => break,
        }
    }
    Origin::Local
}

fn uncertain(receiver: &str) -> Origin {
    Origin::Imported(ReceiverImport {
        module: None,
        imported: String::new(),
        receiver: receiver.to_owned(),
    })
}

pub fn framework_export(source: &str, imported: &str, local: &str) -> bool {
    matches!(
        (source, imported, local),
        ("vitest", "vi" | "vitest", "vi") | ("@jest/globals", "jest", "jest")
    )
}

fn required_module(semantic: &Semantic<'_>, value: &Expression<'_>) -> Option<String> {
    if let Expression::AwaitExpression(awaited) = value {
        let Expression::ImportExpression(import) = unwrap_ts_wrappers(&awaited.argument) else {
            return None;
        };
        return syntax::literal_expr(unwrap_ts_wrappers(&import.source));
    }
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
