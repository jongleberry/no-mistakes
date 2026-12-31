//! Static CommonJS loads, indexed by lexical binding rather than local spelling.
use crate::ast::{
    js_literal, member_property_name,
    namespace_path::{through, COMPUTED},
    property_key_name,
};
use crate::fx::FxHashMap;
use oxc_ast::ast::{
    Argument, BindingIdentifier, BindingPattern, Expression, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

#[derive(Default)]
pub struct Requires<'a> {
    scope: Option<&'a Scoping>,
    bindings: FxHashMap<SymbolId, (String, String)>,
}

impl<'a> Requires<'a> {
    pub fn new(scope: Option<&'a Scoping>) -> Self {
        let scope = scope.filter(|scope| {
            scope
                .root_unresolved_references()
                .get("require")
                .is_some_and(|refs| refs.iter().all(|id| !scope.get_reference(*id).is_write()))
        });
        Self {
            scope,
            bindings: Default::default(),
        }
    }

    pub fn register(&mut self, declaration: &VariableDeclaration<'_>) {
        if self.scope.is_none() || declaration.kind != VariableDeclarationKind::Const {
            return;
        }
        for decl in &declaration.declarations {
            let Some((source, imported)) = decl.init.as_ref().and_then(|init| self.resolve(init))
            else {
                continue;
            };
            match &decl.id {
                BindingPattern::BindingIdentifier(id) => self.bind(id, source, imported),
                BindingPattern::ObjectPattern(pattern) => {
                    for prop in &pattern.properties {
                        if let BindingPattern::BindingIdentifier(id) = &prop.value {
                            if let Some(key) =
                                property_key_name(&prop.key).filter(|_| !prop.key.is_computed())
                            {
                                self.bind(id, source.clone(), through(&imported, &key));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn bind(&mut self, id: &BindingIdentifier<'_>, source: String, imported: String) {
        if let (Some(scope), Some(symbol)) = (self.scope, id.symbol_id.get()) {
            if !scope.symbol_is_mutated(symbol) && scope.symbol_redeclarations(symbol).is_empty() {
                self.bindings.insert(symbol, (source, imported));
            }
        }
    }

    pub fn resolve(&self, value: &Expression<'_>) -> Option<(String, String)> {
        let scope = self.scope?;
        let mut root = value.get_inner_expression();
        while let Some(member) = root.as_member_expression() {
            root = member.object().get_inner_expression();
        }
        let (source, imported) = match root {
            Expression::Identifier(id) => {
                let symbol = scope.get_reference(id.reference_id.get()?).symbol_id()?;
                self.bindings.get(&symbol)?.clone()
            }
            Expression::CallExpression(call) => {
                let Expression::Identifier(id) = call.callee.get_inner_expression() else {
                    return None;
                };
                if id.name != "require"
                    || scope
                        .get_reference(id.reference_id.get()?)
                        .symbol_id()
                        .is_some()
                {
                    return None;
                }
                let [Argument::StringLiteral(source)] = call.arguments.as_slice() else {
                    return None;
                };
                (js_literal(source).into_owned(), "*".to_owned())
            }
            _ => return None,
        };
        let mut expr = value.get_inner_expression();
        let mut path = Vec::new();
        while let Some(member) = expr.as_member_expression() {
            path.push(member_property_name(member).unwrap_or_else(|| COMPUTED.into()));
            expr = member.object().get_inner_expression();
        }
        if path.is_empty() {
            return Some((source, imported));
        }
        path.reverse();
        Some((source, through(&imported, &path.join("\0"))))
    }
}

/// Only publish unambiguous, top-level writes to the CommonJS globals.
/// An additional use can alias the object or overwrite one of the properties.
pub fn exports<'a, 'b>(
    program: &'b oxc_ast::ast::Program<'a>,
    scope: &Scoping,
) -> Vec<(String, &'b Expression<'a>)> {
    use oxc_ast::ast::{AssignmentTarget, ObjectPropertyKind, Statement};
    let globals = scope.root_unresolved_references();
    let expected: usize = ["exports", "module"]
        .iter()
        .filter_map(|name| globals.get(*name))
        .map(|ids| ids.len())
        .sum();
    if expected == 0 {
        return Vec::new();
    }
    let mut values = FxHashMap::default();
    let mut writes = 0;
    for stmt in &program.body {
        let Statement::ExpressionStatement(stmt) = stmt else {
            continue;
        };
        let Expression::AssignmentExpression(assign) = stmt.expression.get_inner_expression()
        else {
            continue;
        };
        let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
            continue;
        };
        if !assign.operator.is_assign() {
            continue;
        }
        let object = member.object.get_inner_expression();
        let value = assign.right.get_inner_expression();
        let module = globals.contains_key("module");
        let named = globals.contains_key("exports") && object.is_specific_id("exports")
            || module
                && matches!(object, Expression::StaticMemberExpression(m)
                if m.object.is_specific_id("module") && m.property.name == "exports");
        if named {
            values.insert(member.property.name.to_string(), value);
        } else if module
            && object.is_specific_id("module")
            && member.property.name == "exports"
            && expected == 1
        {
            if let Expression::ObjectExpression(obj) = value {
                for item in &obj.properties {
                    let ObjectPropertyKind::ObjectProperty(prop) = item else {
                        return Vec::new();
                    };
                    let Some(key) =
                        property_key_name(&prop.key).filter(|_| !prop.key.is_computed())
                    else {
                        return Vec::new();
                    };
                    values.insert(key.into_owned(), prop.value.get_inner_expression());
                }
            } else {
                values.insert("*".into(), value);
            }
        } else {
            continue;
        }
        writes += 1;
    }
    if writes != expected {
        return Vec::new();
    }
    let mut entries: Vec<_> = values.into_iter().collect();
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    entries
}

/// Avoid building scopes for prose and identifiers like `required`. Keep
/// comments, grouped expressions and TS wrappers for the parser to decide.
pub fn may_need_scoping(source: &str) -> bool {
    fn followed_by(source: &str, name: &str, punctuation: &[char]) -> bool {
        memchr::memmem::find_iter(source.as_bytes(), name.as_bytes()).any(|start| {
            let tail = source[start + name.len()..]
                .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            tail.starts_with(punctuation) || tail.starts_with("as") || tail.starts_with("satisfies")
        })
    }
    followed_by(source, "require", &['(', '/', ')', '<', '?', '!'])
        || followed_by(source, "exports", &['.', '=', '/', ')', '!'])
}
