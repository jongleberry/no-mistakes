//! How the text of a fragment meets the text around its interpolation.
use super::fragments::MAX_DEPTH;
use crate::template_relations::tags::{Bindings, Trust};
use no_mistakes_postgres_sql::template_relations::FragmentEdges;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;

const EMPTY: FragmentEdges = FragmentEdges {
    opens_apart: true,
    closes_apart: true,
    may_be_empty: true,
    empty: true,
};

/// What is left of `edges` once text may have been added at the end.
fn appended(edges: FragmentEdges) -> FragmentEdges {
    FragmentEdges {
        opens_apart: edges.opens_apart && !edges.may_be_empty,
        may_be_empty: true,
        ..FragmentEdges::default()
    }
}

/// What holds for a value that is either of two.
fn either(left: FragmentEdges, right: FragmentEdges) -> FragmentEdges {
    FragmentEdges {
        opens_apart: left.opens_apart && right.opens_apart,
        closes_apart: left.closes_apart && right.closes_apart,
        may_be_empty: left.may_be_empty || right.may_be_empty,
        empty: left.empty && right.empty,
    }
}

impl<'a> Bindings<'_, 'a> {
    /// None means only SQL spacing so far. The next link can still qualify the name.
    pub(super) fn closes_name(
        &self,
        expression: &'a ast::Expression<'a>,
        depth: usize,
    ) -> Option<bool> {
        if depth > MAX_DEPTH {
            return Some(false);
        }
        match unwrap_ts_wrappers(expression) {
            ast::Expression::TaggedTemplateExpression(tagged)
                if self.tag(&tagged.tag) == Trust::Trusted =>
            {
                let first = &tagged.quasi.quasis[0];
                let prefix = closes(&no_mistakes_ts_facts::ast::template_quasi_text(first));
                prefix.or_else(|| (!tagged.quasi.expressions.is_empty()).then_some(false))
            }
            ast::Expression::Identifier(name) => self
                .symbol(name)
                .and_then(|symbol| self.initializer(symbol))
                .map_or(Some(false), |init| self.closes_name(init, depth + 1)),
            ast::Expression::ConditionalExpression(choice) => {
                let left = self.closes_name(&choice.consequent, depth + 1);
                let right = self.closes_name(&choice.alternate, depth + 1);
                if left == right {
                    left
                } else {
                    Some(false)
                }
            }
            ast::Expression::CallExpression(call) => {
                let Some(receiver) = super::receivers::appended_to(call) else {
                    return Some(false);
                };
                self.closes_name(receiver, depth + 1).or_else(|| {
                    super::dynamic::argument(call)
                        .map_or(Some(false), |arg| self.closes_name(arg, depth + 1))
                })
            }
            _ => self
                .literal(expression)
                .map_or(Some(false), |(text, _)| closes(&text)),
        }
    }

    /// What is proven of every text a fragment can be. Nothing is proven of
    /// one that is not followed.
    pub(super) fn edges(&self, expression: &'a ast::Expression<'a>, depth: usize) -> FragmentEdges {
        let unproven = FragmentEdges {
            may_be_empty: true,
            ..FragmentEdges::default()
        };
        if depth > MAX_DEPTH {
            return unproven;
        }
        match unwrap_ts_wrappers(expression) {
            ast::Expression::TaggedTemplateExpression(tagged)
                if self.tag(&tagged.tag) == Trust::Trusted =>
            {
                template(&tagged.quasi)
            }
            ast::Expression::StringLiteral(literal) if literal.value.is_empty() => EMPTY,
            ast::Expression::ConditionalExpression(choice) => either(
                self.edges(&choice.consequent, depth + 1),
                self.edges(&choice.alternate, depth + 1),
            ),
            ast::Expression::LogicalExpression(logical) => {
                let right = self.edges(&logical.right, depth + 1);
                if logical.operator == ast::LogicalOperator::And {
                    right
                } else {
                    either(self.edges(&logical.left, depth + 1), right)
                }
            }
            ast::Expression::Identifier(name) => {
                let Some(symbol) = self.symbol(name) else {
                    return unproven;
                };
                let Some(init) = self.initializer(symbol) else {
                    return unproven;
                };
                let edges = self.edges(init, depth + 1);
                // A string cannot change; a builder can be appended to.
                if matches!(unwrap_ts_wrappers(init), ast::Expression::StringLiteral(_))
                    || self.only_copied(symbol)
                {
                    edges
                } else {
                    appended(edges)
                }
            }
            // Appended text can end any way, and starts what an empty one is.
            ast::Expression::CallExpression(call) => {
                let ast::Expression::StaticMemberExpression(member) =
                    call.callee.without_parentheses()
                else {
                    return unproven;
                };
                appended(self.edges(&member.object, depth + 1))
            }
            _ => unproven,
        }
    }
}

/// The edges of a template's own text. One that starts or ends with an
/// interpolation proves nothing on that side.
fn template(quasi: &ast::TemplateLiteral<'_>) -> FragmentEdges {
    let text = |part| no_mistakes_ts_facts::ast::template_quasi_text(part).into_owned();
    let first = quasi.quasis.first().map(text).unwrap_or_default();
    let last = quasi.quasis.last().map(text).unwrap_or_default();
    if quasi.expressions.is_empty() && first.is_empty() {
        return EMPTY;
    }
    FragmentEdges {
        opens_apart: first.starts_with(char::is_whitespace),
        closes_apart: last.ends_with(char::is_whitespace),
        may_be_empty: quasi.quasis.iter().all(|part| text(part).is_empty()),
        empty: false,
    }
}

fn delimiter(c: char) -> bool {
    c.is_ascii() && !c.is_ascii_alphanumeric() && !matches!(c, '.' | '_' | '$')
}

pub(super) fn closes(text: &str) -> Option<bool> {
    use sqlparser::{
        dialect::PostgreSqlDialect,
        tokenizer::{Token, Tokenizer},
    };
    if !text.starts_with(delimiter) {
        return Some(false);
    }
    let mut tokens = Vec::new();
    // A template prefix may end mid-token. Only its first token matters.
    let result =
        Tokenizer::new(&PostgreSqlDialect {}, text).tokenize_with_location_into_buf(&mut tokens);
    for token in tokens {
        if !matches!(token.token, Token::Whitespace(_)) {
            return Some(token.token != Token::Period);
        }
    }
    result.is_err().then_some(false)
}
