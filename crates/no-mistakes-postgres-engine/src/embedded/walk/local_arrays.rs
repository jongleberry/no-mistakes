//! What the scopes of a module prove about arrays declared inside a function:
//! which are plain lists of SQL text, and which holes print a whole number.
use crate::explain_write_rollback::embedded::handle_syntax;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{BindingPattern, Program};
use oxc_ast::AstKind;
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, Span};

mod guard;
mod length;
mod lists;
mod numbers;

#[derive(Default)]
pub(super) struct LocalArrays {
    /// The separator every `join` of a list uses, by the span of the list's
    /// declared name and of each call that pushes to it.
    separators: FxHashMap<Span, String>,
    joins: FxHashSet<Span>,
    pub(super) nonempty_joins: FxHashSet<Span>,
    /// Reads of the `length` of a list.
    lengths: FxHashSet<Span>,
    numbers: FxHashSet<Span>,
}

impl LocalArrays {
    pub(super) fn collect(program: &Program<'_>, source: &str, head_calls_only: bool) -> Self {
        let mut found = Self::default();
        // Scopes cost a walk, and most modules with SQL have neither form.
        if head_calls_only || !(source.contains(".join") || source.contains("$${")) {
            return found;
        }
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        for node in semantic.nodes().iter() {
            match node.kind() {
                AstKind::VariableDeclarator(declarator) => {
                    let BindingPattern::BindingIdentifier(name) = &declarator.id else {
                        continue;
                    };
                    let Some(list) = handle_syntax::is_const(&semantic, node.id())
                        .then(|| lists::list(&semantic, node.id(), declarator, name))
                        .flatten()
                    else {
                        continue;
                    };
                    found
                        .nonempty_joins
                        .extend(guard::proven(&semantic, node.id(), &list));
                    for span in list.pushes.into_iter().chain([name.span]) {
                        found.separators.insert(span, list.separator.clone());
                    }
                    found.joins.extend(list.joins);
                    found.lengths.extend(list.lengths);
                }
                AstKind::TemplateLiteral(template) => {
                    for (quasi, hole) in template.quasis.iter().zip(&template.expressions) {
                        if quasi.value.raw.ends_with('$') && numbers::whole(&semantic, hole, 8) {
                            found.numbers.insert(hole.span());
                        }
                    }
                }
                _ => {}
            }
        }
        found
    }

    pub(super) fn separator(&self, span: Span) -> Option<&str> {
        self.separators.get(&span).map(String::as_str)
    }

    pub(super) fn is_join(&self, call: Span) -> bool {
        self.joins.contains(&call)
    }

    pub(super) fn is_number(&self, hole: Span) -> bool {
        self.numbers.contains(&hole)
    }
}
