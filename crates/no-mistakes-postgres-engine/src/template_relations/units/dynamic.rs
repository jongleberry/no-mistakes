//! Parse a complete append chain with distinct identifiers at unread member
//! accesses. Only the position and access survive this separate parse.
use super::{line, receivers::appended_to};
use crate::template_relations::tags::{Bindings, Trust};
use crate::template_relations::TemplateRelationFacts;
use no_mistakes_postgres_sql::{
    template_relations::{render_template, sql_statement_relations, TemplateHole},
    SqlAccess,
};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, TemplateLiteral};
use oxc_span::GetSpan;
use std::collections::{BTreeSet, HashSet};

#[derive(Default)]
pub(super) struct Candidates {
    inner: HashSet<u32>,
    continued: HashSet<u32>,
    rows: BTreeSet<(Option<u32>, u32, String, SqlAccess)>,
}

impl Candidates {
    pub(super) fn publish(self, facts: &mut TemplateRelationFacts) {
        for (base, line, path, access) in self.rows {
            if base.is_none_or(|id| !self.continued.contains(&id)) {
                facts.dynamic_relations.insert((line, path, access));
            }
        }
    }

    pub(super) fn append<'a>(
        &mut self,
        bindings: &Bindings<'_, 'a>,
        call: &'a CallExpression<'a>,
        source: &str,
    ) {
        // Semantic nodes visit the outer call first. A prefix alone can
        // mistake a schema for a table when the next link adds ".items".
        if self.inner.contains(&call.span.end) {
            return;
        }
        let Some((base, links)) = self.links(bindings, call) else {
            return;
        };
        if bindings.tag(&base.tag) != Trust::Trusted {
            return;
        }
        let mut chain = Chain::default();
        chain.template(bindings, &base.quasi, source);
        for link in links.into_iter().rev() {
            let Some(expr) = argument(link) else { return };
            if let Some(path) = member_path(expr) {
                chain.member(path, line(source, expr.span().start as usize));
            } else if let Some((text, _)) = bindings.literal(expr) {
                chain.text.push_str(&text);
            } else if let Expression::TaggedTemplateExpression(tag) = unwrap_ts_wrappers(expr) {
                if bindings.tag(&tag.tag) != Trust::Trusted {
                    return;
                }
                chain.template(bindings, &tag.quasi, source);
            } else {
                return;
            }
        }
        if chain.members.is_empty() {
            return;
        }
        chain.quasis.push(chain.text);
        let rendered = render_template(&chain.quasis, &chain.holes);
        if !rendered.unread {
            self.collect(base.quasi.span.start, &rendered.sql, chain.members);
        }
    }

    fn links<'a>(
        &mut self,
        bindings: &Bindings<'_, 'a>,
        call: &'a CallExpression<'a>,
    ) -> Option<(
        &'a oxc_ast::ast::TaggedTemplateExpression<'a>,
        Vec<&'a CallExpression<'a>>,
    )> {
        let mut links = Vec::new();
        let mut current = call;
        loop {
            links.push(current);
            match unwrap_ts_wrappers(appended_to(current)?) {
                Expression::CallExpression(inner) => {
                    self.inner.insert(inner.span.end);
                    current = inner;
                }
                Expression::TaggedTemplateExpression(tag) => return Some((tag, links)),
                receiver => {
                    // Follow aliases even if visited before the initializer.
                    if !argument(current)
                        .and_then(|expr| bindings.literal(expr))
                        .is_some_and(|(text, _)| text.starts_with(delimiter))
                    {
                        bindings.pieces(receiver, &mut self.continued, &mut HashSet::new());
                    }
                    return None;
                }
            }
        }
    }

    fn collect(&mut self, base: u32, sql: &str, members: Vec<(String, u32, String)>) {
        let Some(found) = sql_statement_relations(sql) else {
            return;
        };
        let folded = sql.to_ascii_lowercase();
        for (marker, start, path) in members {
            // Reject collisions with user text, including quoted identifiers.
            if folded.matches(&marker).count() != 1 {
                continue;
            }
            // Only a trailing marker can grow through a separate append.
            let base = folded.ends_with(&marker).then_some(base);
            for row in &found.relations {
                if row.name == marker && row.access != SqlAccess::Unknown {
                    self.rows.insert((base, start, path.clone(), row.access));
                }
            }
        }
    }
}

/// Keep holes in context across template boundaries. A leading interpolation
/// in an appended template may take its FROM from the preceding template.
#[derive(Default)]
struct Chain {
    text: String,
    quasis: Vec<String>,
    holes: Vec<TemplateHole>,
    members: Vec<(String, u32, String)>,
}

impl Chain {
    fn member(&mut self, path: String, line: u32) {
        let marker = format!("nm_runtime_relation_{}_", self.members.len());
        self.text.push_str(&marker);
        self.members.push((marker, line, path));
    }

    fn template<'a>(
        &mut self,
        bindings: &Bindings<'_, 'a>,
        template: &'a TemplateLiteral<'a>,
        source: &str,
    ) {
        for (index, quasi) in template.quasis.iter().enumerate() {
            self.text
                .push_str(&no_mistakes_ts_facts::ast::template_quasi_text(quasi));
            let Some(expr) = template.expressions.get(index) else {
                continue;
            };
            if let Some(path) = member_path(expr) {
                self.member(path, line(source, expr.span().start as usize));
            } else {
                self.quasis.push(std::mem::take(&mut self.text));
                self.holes.push(TemplateHole {
                    known_fragment: bindings.is_fragment(expr, 0),
                    edges: bindings.edges(expr, 0),
                    newlines: 0,
                });
            }
        }
    }
}

fn delimiter(c: char) -> bool {
    c.is_ascii() && !c.is_ascii_alphanumeric() && !matches!(c, '.' | '_' | '$')
}

fn argument<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    let [arg] = call.arguments.as_slice() else {
        return None;
    };
    arg.as_expression()
}

pub(super) fn member_path(mut expr: &Expression<'_>) -> Option<String> {
    let mut parts = Vec::new();
    loop {
        match unwrap_ts_wrappers(expr) {
            Expression::StaticMemberExpression(member) => {
                parts.push(member.property.name.as_str());
                expr = &member.object;
            }
            Expression::Identifier(root) if !parts.is_empty() => {
                parts.push(root.name.as_str());
                parts.reverse();
                return Some(parts.join("."));
            }
            _ => return None,
        }
    }
}
