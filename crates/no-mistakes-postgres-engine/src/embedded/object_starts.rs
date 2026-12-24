//! How the argument of a call starts, as far as it is written in this file: the
//! `text` of an object query, `{ text, values }`, and the arms of a choice. It is
//! for queries that were not read.

use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, Expression, Program};
use oxc_ast_visit::Visit;
use std::collections::BTreeMap;

mod read;
pub use read::KnownStart;
use read::Written;
mod uses;
use uses::Uses;
mod visit;

/// What a name holds. A value that is not read off a constant is `Unknown`.
enum Value {
    Text(Written),
    /// With the offset of its declaration.
    Object(Written, u32),
    Unknown,
}

struct Starts<'e> {
    executors: &'e FxHashSet<(u32, u32)>,
    uses: Uses,
    scopes: Vec<FxHashMap<String, Value>>,
    found: BTreeMap<(u32, u32), KnownStart>,
}

/// What is known about the first argument of each call, keyed by the call span.
/// `executors` holds the spans of the calls that run a query.
pub(super) fn collect(
    program: &Program<'_>,
    executors: &FxHashSet<(u32, u32)>,
) -> BTreeMap<(u32, u32), KnownStart> {
    let mut starts = Starts {
        executors,
        uses: Uses::default(),
        scopes: Vec::new(),
        found: BTreeMap::new(),
    };
    starts.visit_program(program);
    starts.uses.apply(&mut starts.found);
    starts.found
}

impl Starts<'_> {
    fn declare(&mut self, name: &str, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), value);
        }
    }

    fn lookup(&self, name: &str) -> Option<&Value> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    /// A template keeps a marker for each value that is not a constant.
    fn text(&self, expression: &Expression<'_>) -> Option<Written> {
        let mut out = Written::default();
        match unwrap_ts_wrappers(expression) {
            Expression::StringLiteral(literal) => {
                out.text = no_mistakes_ts_facts::ast::js_literal(literal).into_owned();
                Some(out)
            }
            Expression::TemplateLiteral(template) => {
                for (index, quasi) in template.quasis.iter().enumerate() {
                    out.text.push_str(&super::tags::quasi_text(quasi, false));
                    if let Some(value) = template.expressions.get(index) {
                        out.push(self.text(value), index + 1);
                    }
                }
                Some(out)
            }
            Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
                out.push(self.text(&sum.left), 0);
                out.push(self.text(&sum.right), 0);
                Some(out)
            }
            Expression::Identifier(name) => match self.lookup(name.name.as_str()) {
                Some(Value::Text(text)) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    fn object(&self, expression: &Expression<'_>) -> Option<Written> {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => self.text(super::unproven::text_of(object)?),
            Expression::Identifier(name) => match self.lookup(name.name.as_str()) {
                Some(Value::Object(text, _)) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    fn object_id(&self, expression: &Expression<'_>) -> Option<u32> {
        let Expression::Identifier(name) = unwrap_ts_wrappers(expression) else {
            return None;
        };
        match self.lookup(name.name.as_str())? {
            Value::Object(_, id) => Some(*id),
            _ => None,
        }
    }

    /// Note each object that the query at `span` names, also in an arm of a choice.
    fn note_named(&mut self, expression: &Expression<'_>, span: (u32, u32)) {
        match unwrap_ts_wrappers(expression) {
            Expression::ConditionalExpression(choice) => {
                self.note_named(&choice.consequent, span);
                self.note_named(&choice.alternate, span);
            }
            Expression::Identifier(name) => {
                if let Some(id) = self.object_id(expression) {
                    self.uses.query(span, id, name.name.as_str());
                    if self.executors.contains(&span) {
                        self.uses.harmless(id);
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether every arm is written in full.
    fn arms(&self, expression: &Expression<'_>, out: &mut Vec<String>) -> bool {
        match unwrap_ts_wrappers(expression) {
            Expression::ConditionalExpression(choice) => {
                self.arms(&choice.consequent, out) & self.arms(&choice.alternate, out)
            }
            arm => {
                let written = self.object(arm).or_else(|| self.text(arm));
                let complete = written.as_ref().is_some_and(|written| !written.partial);
                out.extend(written.map(|written| written.text));
                complete
            }
        }
    }
}
