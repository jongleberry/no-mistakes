use dashmap::DashMap;
use oxc_ast::ast::*;
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct JsonKeyUses {
    pub literals: BTreeSet<String>,
    pub calls: BTreeSet<(String, String)>,
    pub dynamic: BTreeSet<String>,
}

/// Key observations collected during the planner's existing TS fact pass.
#[derive(Debug)]
pub struct JsonKeyUseIndex {
    keys: HashSet<String>,
    accessors: HashSet<String>,
    files: DashMap<PathBuf, JsonKeyUses>,
}

impl JsonKeyUseIndex {
    pub fn new(keys: HashSet<String>, accessors: HashSet<String>) -> Self {
        Self {
            keys,
            accessors,
            files: DashMap::new(),
        }
    }

    pub(crate) fn record(&self, path: &Path, program: &Program<'_>) {
        if self.files.contains_key(path) {
            return;
        }
        let uses = {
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
                        self.accessors
                            .contains(name)
                            .then_some((specifier.local.name.as_str(), name))
                    }
                    _ => None,
                })
                .collect();
            let mut visitor = KeyVisitor {
                index: self,
                aliases,
                uses: JsonKeyUses::default(),
            };
            visitor.visit_program(program);
            visitor.uses
        };
        self.files.entry(path.to_path_buf()).or_insert(uses);
    }

    pub fn with_uses<R>(&self, path: &Path, visit: impl FnOnce(&JsonKeyUses) -> R) -> Option<R> {
        self.files.get(path).map(|uses| visit(&uses))
    }
}

struct KeyVisitor<'a> {
    index: &'a JsonKeyUseIndex,
    aliases: HashMap<&'a str, &'a str>,
    uses: JsonKeyUses,
}

impl<'a> Visit<'a> for KeyVisitor<'a> {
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
            let accessor = self.aliases.get(name).copied().unwrap_or(name);
            if self.index.accessors.contains(accessor) {
                match call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .and_then(key_argument)
                {
                    Some(key) if self.index.keys.contains(key) => {
                        self.uses
                            .calls
                            .insert((accessor.to_string(), key.to_string()));
                    }
                    Some(_) => {}
                    None => {
                        self.uses.dynamic.insert(accessor.to_string());
                    }
                }
            }
        }
        walk::walk_call_expression(self, call);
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
