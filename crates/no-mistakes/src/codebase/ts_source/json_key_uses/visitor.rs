use super::{asset_uses::AssetBindings, JsonKeyUseIndex, JsonKeyUses};
use oxc_ast::ast::*;
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;
use std::{collections::HashMap, path::Path};
pub(super) fn collect(index: &JsonKeyUseIndex, path: &Path, program: &Program<'_>) -> JsonKeyUses {
    let aliases = program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ImportDeclaration(import) => import.specifiers.as_deref(),
            _ => None,
        })
        .flatten()
        .filter_map(|specifier| match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(specifier) => {
                let name = specifier.imported.name().as_str();
                index
                    .accessors
                    .contains(name)
                    .then_some((specifier.local.name.as_str(), name))
            }
            _ => None,
        })
        .collect();
    let mut visitor = KeyVisitor {
        index,
        aliases,
        assets: AssetBindings::new(path, &index.assets, program),
        enclosing_accessor: None,
        direct_callee: None,
        uses: JsonKeyUses::default(),
    };
    visitor.visit_program(program);
    visitor.uses.assets = visitor.assets.finish();
    visitor.uses
}

struct KeyVisitor<'a> {
    index: &'a JsonKeyUseIndex,
    aliases: HashMap<&'a str, &'a str>,
    assets: AssetBindings<'a>,
    enclosing_accessor: Option<&'a str>,
    direct_callee: Option<Span>,
    uses: JsonKeyUses,
}

impl<'a> KeyVisitor<'a> {
    fn reference(&mut self, name: &str, span: Span) {
        if self.direct_callee != Some(span) {
            self.escape(name);
        }
    }

    fn escape(&mut self, name: &str) {
        let accessor = self.aliases.get(name).copied().unwrap_or(name);
        if self.index.accessors.contains(accessor) {
            self.uses.escaped.insert(accessor.to_string());
        }
    }
}

impl<'a> Visit<'a> for KeyVisitor<'a> {
    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        let outer = self.enclosing_accessor;
        if let Some(name) = function.id.as_ref().map(|id| id.name.as_str()) {
            self.enclosing_accessor = self.index.accessors.contains(name).then_some(name);
        }
        walk::walk_function(self, function, flags);
        self.enclosing_accessor = outer;
    }

    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        let name = identifier.name.as_str();
        self.assets.reference(name, self.enclosing_accessor);
        self.reference(name, identifier.span);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        self.reference(member.property.name.as_str(), member.span);
        walk::walk_static_member_expression(self, member);
    }

    fn visit_computed_member_expression(&mut self, member: &ComputedMemberExpression<'a>) {
        if let Some(name) = string_literal(&member.expression) {
            self.reference(name, member.span);
        }
        walk::walk_computed_member_expression(self, member);
    }

    fn visit_export_named_declaration(&mut self, export: &ExportNamedDeclaration<'a>) {
        for specifier in &export.specifiers {
            let local = specifier.local.name().as_str();
            self.assets.reference(local, None);
            if specifier.local.name() != specifier.exported.name() {
                self.escape(local);
            }
        }
    }

    fn visit_export_from_declaration(&mut self, export: &ExportFromDeclaration<'a>) {
        self.assets.opaque_source(export.source.value.as_str());
        for specifier in &export.specifiers {
            if specifier.local.name() != specifier.exported.name() {
                self.escape(specifier.local.name().as_str());
            }
        }
    }

    fn visit_export_all_declaration(&mut self, export: &ExportAllDeclaration<'a>) {
        self.assets.opaque_source(export.source.value.as_str());
    }

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        self.assets.opaque_source(string_literal(&import.source));
        walk::walk_import_expression(self, import);
    }

    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        if let Some(key) = literal
            .value
            .as_str()
            .filter(|key| self.index.keys.contains(*key))
        {
            self.uses.literals.insert(key.to_string());
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(name) = callee_name(&call.callee) {
            if name == "require" {
                self.assets.opaque_source(
                    call.arguments
                        .first()
                        .and_then(Argument::as_expression)
                        .and_then(string_literal),
                );
            }
            let accessor = self.aliases.get(name).copied().unwrap_or(name);
            if self.index.accessors.contains(accessor) {
                match call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .and_then(key_argument)
                {
                    Some(key) => {
                        let keys = self.uses.calls.entry(accessor.to_string()).or_default();
                        keys.extend(self.index.keys.contains(key).then(|| key.to_string()));
                    }
                    None => {
                        self.uses.dynamic.insert(accessor.to_string());
                    }
                }
            }
        }
        let outer = self
            .direct_callee
            .replace(call.callee.without_parentheses().span());
        walk::walk_call_expression(self, call);
        self.direct_callee = outer;
    }
}

fn callee_name<'a>(expression: &'a Expression<'_>) -> Option<&'a str> {
    match expression.without_parentheses() {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        Expression::ComputedMemberExpression(member) => string_literal(&member.expression),
        _ => None,
    }
}

fn key_argument<'a>(expression: &'a Expression<'_>) -> Option<&'a str> {
    let Expression::ObjectExpression(object) = expression.without_parentheses() else {
        return string_literal(expression);
    };
    let mut id = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            // A spread may overwrite a previous id.
            id = None;
            continue;
        };
        match property.key.static_name() {
            Some(name) if name == "id" => id = string_literal(&property.value),
            Some(_) => {}
            None => id = None,
        }
    }
    id
}

fn string_literal<'a>(expression: &'a Expression<'_>) -> Option<&'a str> {
    match expression.without_parentheses() {
        Expression::StringLiteral(literal) => literal.value.as_str(),
        _ => None,
    }
}
