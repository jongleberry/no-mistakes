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

mod continuations;

#[derive(Default)]
pub(super) struct Candidates {
    inner: HashSet<u32>,
    continued: continuations::Continuations,
    rows: BTreeSet<(Option<u32>, u32, String, SqlAccess)>,
}

impl Candidates {
    pub(super) fn publish(self, facts: &mut TemplateRelationFacts) {
        for (base, line, path, access) in self.rows {
            if base.is_none_or(|id| !self.continued.extended.contains(&id)) {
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
        let optional = links.iter().any(|link| link.optional || matches!(
            unwrap_ts_wrappers(&link.callee), Expression::StaticMemberExpression(m) if m.optional
        ));
        chain.template(bindings, &base.quasi, source);
        for link in links.into_iter().rev() {
            let Some(expr) = argument(link) else { return };
            if let Some(path) = if optional {
                super::identifiers::member_path(expr)
            } else {
                bindings.relation_path(expr)
            } {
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
                    let base = self.continued.record(bindings, receiver, &links)?;
                    // A named base is normally read alone. Include its first chain
                    // only for a configured identifier with a proven receiver.
                    if !base.quasi.expressions.is_empty()
                        || !bindings.identifier_chain(receiver, &links)
                    {
                        links.clear();
                    } else {
                        // We parse this first use as part of the base itself.
                        // Only a later append can extend its final identifier.
                        self.continued.extended.remove(&base.quasi.span.start);
                    }
                    return Some((base, links));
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
            let Some((_, suffix)) = folded.split_once(&marker) else {
                continue;
            };
            if suffix.contains(&marker) {
                continue;
            }
            // A dot can still qualify the name across SQL spacing or comments.
            let base =
                (suffix.is_empty() || super::edges::closes(suffix).is_none()).then_some(base);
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
            if let Some(path) = bindings.relation_path(expr) {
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

pub(super) fn argument<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    let [arg] = call.arguments.as_slice() else {
        return None;
    };
    arg.as_expression()
}
