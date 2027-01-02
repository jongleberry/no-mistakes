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
    bindings: FxHashMap<SymbolId, (String, String, bool)>,
    global: bool,
}

impl<'a> Requires<'a> {
    pub fn new(scope: Option<&'a Scoping>) -> Self {
        let global = scope.is_some_and(|scope| {
            scope
                .root_unresolved_references()
                .get("require")
                .is_some_and(|refs| refs.iter().all(|id| !scope.get_reference(*id).is_write()))
        });
        Self {
            global,
            scope,
            bindings: Default::default(),
        }
    }

    pub fn register(&mut self, declaration: &VariableDeclaration<'_>) {
        self.register_with(declaration, |_| None);
    }

    pub fn register_with(
        &mut self,
        declaration: &VariableDeclaration<'_>,
        loader: impl Fn(&oxc_ast::ast::IdentifierReference<'_>) -> Option<bool>,
    ) {
        if self.scope.is_none() || declaration.kind != VariableDeclarationKind::Const {
            return;
        }
        for decl in &declaration.declarations {
            let Some((source, imported, certain)) = decl
                .init
                .as_ref()
                .and_then(|init| self.resolve_with(init, &loader))
            else {
                continue;
            };
            match &decl.id {
                BindingPattern::BindingIdentifier(id) => self.bind(id, source, imported, certain),
                BindingPattern::ObjectPattern(pattern) => {
                    for prop in &pattern.properties {
                        if let BindingPattern::BindingIdentifier(id) = &prop.value {
                            if let Some(key) =
                                property_key_name(&prop.key).filter(|_| !prop.key.is_computed())
                            {
                                self.bind(id, source.clone(), through(&imported, &key), certain);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn bind(
        &mut self,
        id: &BindingIdentifier<'_>,
        source: String,
        imported: String,
        certain: bool,
    ) {
        if let (Some(scope), Some(symbol)) = (self.scope, id.symbol_id.get()) {
            if !scope.symbol_is_mutated(symbol) && scope.symbol_redeclarations(symbol).is_empty() {
                self.bindings.insert(symbol, (source, imported, certain));
            }
        }
    }

    pub fn resolve(&self, value: &Expression<'_>) -> Option<(String, String)> {
        self.resolve_with(value, |_| None)
            .map(|(source, name, _)| (source, name))
    }

    pub fn resolve_with(
        &self,
        value: &Expression<'_>,
        loader: impl Fn(&oxc_ast::ast::IdentifierReference<'_>) -> Option<bool>,
    ) -> Option<(String, String, bool)> {
        let scope = self.scope?;
        let mut root = value.get_inner_expression();
        while let Some(member) = root.as_member_expression() {
            root = member.object().get_inner_expression();
        }
        let (source, imported, certain) = match root {
            Expression::Identifier(id) => {
                let symbol = scope.get_reference(id.reference_id.get()?).symbol_id()?;
                self.bindings.get(&symbol)?.clone()
            }
            Expression::CallExpression(call) => {
                let Expression::Identifier(id) = call.callee.get_inner_expression() else {
                    return None;
                };
                if id.name != "require" {
                    return None;
                }
                let certain = match scope.get_reference(id.reference_id.get()?).symbol_id() {
                    Some(_) => loader(id)?,
                    None => self.global.then_some(true)?,
                };
                (static_source(call)?, "*".to_owned(), certain)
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
            return Some((source, imported, certain));
        }
        path.reverse();
        Some((source, through(&imported, &path.join("\0")), certain))
    }
}

mod exports;
pub use exports::exports;

pub fn static_source(call: &oxc_ast::ast::CallExpression<'_>) -> Option<String> {
    match call.arguments.as_slice() {
        [Argument::StringLiteral(source)] => Some(js_literal(source).into_owned()),
        [Argument::TemplateLiteral(template)] if template.expressions.is_empty() => {
            let quasi = template.quasis.first()?;
            quasi.value.cooked?;
            Some(crate::ast::template_quasi_text(quasi).into_owned())
        }
        _ => None,
    }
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
