//! Keep one decision per binding, even when several projected fields are read.
use super::{unwrap_ts_wrappers, ScopeVisitor};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, BinaryOperator, BindingIdentifier, BindingPattern,
    CallExpression, Declaration, Expression, ForOfStatement, ForStatementLeft, FormalParameter,
    IdentifierReference, ObjectPropertyKind, Program, Statement, TSLiteral, TSType, TSTypeQuery,
    TSTypeQueryExprName, TemplateLiteral, UnaryOperator, VariableDeclarator,
};
use std::sync::Arc;
mod arrays;
mod find;
mod types;
mod uses;

type Row = FxHashMap<String, String>;
#[derive(Clone)]
struct Rows {
    items: Vec<Row>,
    count: usize,
}
#[derive(Clone)]
struct Domain {
    id: u32,
    rows: Arc<Rows>,
    field: Option<String>,
    typed: bool,
    after: u32,
}
#[derive(Default)]
pub(in crate::embedded::walk) struct Domains {
    // An entry proves the tuple shape. Its set lists fields widened by assertions.
    widened_fields: FxHashMap<String, FxHashSet<String>>,
    exported: FxHashSet<String>,
    stable_locals: FxHashSet<u32>,
    arrays: FxHashMap<String, Arc<Rows>>,
    frames: Vec<FxHashMap<String, Domain>>,
    guards: FxHashMap<u32, u32>,
    missing: Vec<FxHashMap<String, String>>,
}
impl Domains {
    pub(super) fn push(&mut self) {
        self.frames.push(Default::default());
        self.missing.push(Default::default());
    }
    pub(super) fn pop(&mut self) {
        self.frames.pop();
        self.missing.pop();
    }
}
pub(in crate::embedded::walk) struct Column {
    pub id: u32,
    pub count: usize,
    pub values: Vec<String>,
    pub typed: bool,
}

impl ScopeVisitor<'_> {
    fn domains(&self) -> &Domains {
        &self.literal_objects.closed.domains
    }
    fn domain_scope(&self, name: &str) -> Option<usize> {
        self.scopes.iter().rposition(|s| s.contains_key(name))
    }
    fn array_rows(&self, name: &str) -> Option<Arc<Rows>> {
        if !self.function_scopes.is_empty() && self.domains().exported.contains(name) {
            return None;
        }
        (self.domain_scope(name) == Some(0)).then(|| self.domains().arrays.get(name).cloned())?
    }
    fn missing_domain(&mut self, name: &str, reason: String) {
        if let Some(frame) = self.literal_objects.closed.domains.missing.last_mut() {
            frame.insert(name.to_owned(), reason);
        }
    }
    pub(in crate::embedded::walk) fn missing_identifier(
        &self,
        expr: &Expression<'_>,
    ) -> Option<String> {
        let id = match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => id,
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(id) = unwrap_ts_wrappers(&m.object) else {
                    return None;
                };
                id
            }
            _ => return None,
        };
        let name = id.name.as_str();
        self.domains()
            .missing
            .get(self.domain_scope(name)?)?
            .get(name)
            .cloned()
    }
    fn domain_bind(&mut self, name: &str, domain: Domain) {
        if let Some(frame) = self.literal_objects.closed.domains.frames.last_mut() {
            frame.insert(name.to_owned(), domain);
        }
    }
    pub(in crate::embedded::walk) fn bind_domain_loop(&mut self, stmt: &ForOfStatement<'_>) {
        let ForStatementLeft::VariableDeclaration(decl) = &stmt.left else {
            return;
        };
        let Expression::Identifier(xs) = unwrap_ts_wrappers(&stmt.right) else {
            return;
        };

        let [item] = decl.declarations.as_slice() else {
            return;
        };
        let Some(rows) = self.array_rows(xs.name.as_str()) else {
            if let BindingPattern::BindingIdentifier(id) = &item.id {
                self.missing_domain(
                    id.name.as_str(),
                    format!(
                        "{} is not a resolved, unchanged module-level const array of literals",
                        xs.name
                    ),
                );
            }
            return;
        };
        if !decl.kind.is_const() || stmt.r#await {
            return;
        }
        let domain = Domain {
            id: stmt.span.start,
            rows,
            field: None,
            typed: false,
            after: 0,
        };
        self.bind_row_pattern(&item.id, domain);
    }
    fn bind_row_pattern(&mut self, pattern: &BindingPattern<'_>, domain: Domain) {
        match pattern {
            BindingPattern::BindingIdentifier(binding) => {
                self.domain_bind(binding.name.as_str(), domain)
            }
            BindingPattern::ObjectPattern(pattern) => {
                for prop in &pattern.properties {
                    if prop.key.is_computed() {
                        continue;
                    }
                    if let (Some(field), BindingPattern::BindingIdentifier(binding)) =
                        (static_property_key_name(&prop.key), &prop.value)
                    {
                        self.domain_bind(
                            binding.name.as_str(),
                            Domain {
                                field: Some(field.to_string()),
                                ..domain.clone()
                            },
                        );
                    }
                }
            }
            _ => {}
        }
    }
    pub(in crate::embedded::walk) fn domain_column(&self, expr: &Expression<'_>) -> Option<Column> {
        let (id, field) = match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => (id, None),
            Expression::StaticMemberExpression(m) if !m.optional => {
                let Expression::Identifier(id) = unwrap_ts_wrappers(&m.object) else {
                    return None;
                };
                (id, Some(m.property.name.as_str()))
            }
            _ => return None,
        };
        let name = id.name.as_str();
        let domain = self
            .domains()
            .frames
            .get(self.domain_scope(name)?)?
            .get(name)?;
        if id.span.start < domain.after || (field.is_some() && domain.field.is_some()) {
            return None;
        }
        let key = field.or(domain.field.as_deref()).unwrap_or("");
        let values = domain
            .rows
            .items
            .iter()
            .map(|r| r.get(key).cloned())
            .collect::<Option<Vec<_>>>()?;
        Some(Column {
            id: domain.id,
            count: domain.rows.count,
            values,
            typed: domain.typed,
        })
    }
}
