//! Parse a complete append chain with distinct identifiers at unread member
//! accesses. Only the position and access survive this separate parse.
use super::{line, receivers::appended_to};
use crate::template_relations::tags::{Bindings, Trust};
use crate::template_relations::TemplateRelationFacts;
use no_mistakes_postgres_sql::{template_relations::sql_statement_relations, SqlAccess};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;
use std::collections::{BTreeSet, HashSet};

#[derive(Default)]
pub(super) struct Candidates {
    inner: HashSet<u32>,
    rows: BTreeSet<(u32, String, SqlAccess)>,
}

impl Candidates {
    pub(super) fn publish(self, facts: &mut TemplateRelationFacts) {
        facts.dynamic_relations.extend(self.rows);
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
        let Some((base, links)) = self.links(call) else {
            return;
        };
        if bindings.tag(&base.tag) != Trust::Trusted {
            return;
        }
        if !links
            .iter()
            .any(|link| argument(link).and_then(member_path).is_some())
        {
            return;
        }
        let rendered = bindings.template(&base.quasi, source).rendered;
        if rendered.unread {
            return;
        }
        let mut sql = rendered.sql;
        let mut members = Vec::new();
        for link in links.into_iter().rev() {
            let Some(expr) = argument(link) else { return };
            if let Some(path) = member_path(expr) {
                let marker = format!("nm_runtime_relation_{}_", members.len());
                sql.push_str(&marker);
                members.push((marker, line(source, expr.span().start as usize), path));
            } else if let Some((text, _)) = bindings.literal(expr) {
                sql.push_str(&text);
            } else if let Expression::TaggedTemplateExpression(tag) = unwrap_ts_wrappers(expr) {
                if bindings.tag(&tag.tag) != Trust::Trusted {
                    return;
                }
                let rendered = bindings.template(&tag.quasi, source).rendered;
                if rendered.unread {
                    return;
                }
                sql.push_str(&rendered.sql);
            } else {
                return;
            }
        }
        self.collect(&sql, members);
    }

    fn links<'a>(
        &mut self,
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
                _ => return None,
            }
        }
    }

    fn collect(&mut self, sql: &str, members: Vec<(String, u32, String)>) {
        let Some(found) = sql_statement_relations(sql) else {
            return;
        };
        let folded = sql.to_ascii_lowercase();
        for (marker, start, path) in members {
            // Reject collisions with user text, including quoted identifiers.
            if folded.matches(&marker).count() != 1 {
                continue;
            }
            for row in &found.relations {
                if row.name == marker && row.access != SqlAccess::Unknown {
                    self.rows.insert((start, path.clone(), row.access));
                }
            }
        }
    }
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
