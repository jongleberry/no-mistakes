use super::{is_placeholder_ident_at, Resolver, Sourced};
use crate::idents::{unwrap_expr, visit_child_exprs};
use crate::statements::row_variant::is_row_variant;
use crate::statements::{SqlBareRead, SqlPinSource, SqlQualifiedRead};
use sqlparser::ast::{Expr, FunctionArguments};
use std::collections::BTreeSet;

/// What an expression refers to among the FROM items.
#[derive(Default)]
struct Refs {
    items: BTreeSet<usize>,
    /// A column the FROM items cannot explain: an outer reference or an ambiguous bare name.
    unknown: bool,
    /// Bare columns that subqueries of the expression read, if no table of theirs has them.
    reads: Vec<SqlBareRead>,
    qualified_reads: Vec<SqlQualifiedRead>,
    /// Keep a qualified column of an enclosing query as a read instead of an unknown.
    correlated: bool,
    bare_sites: Vec<sqlparser::tokenizer::Location>,
}

impl Resolver {
    fn refs(&self, expr: &Expr, pinned: Option<usize>, found: &mut Refs) {
        match unwrap_expr(expr) {
            // A scalar subquery is a value the statement does not size, unless it reads the row.
            Expr::Subquery(query) => {
                let reads = self.reads(query);
                found.unknown |= reads.certain;
                found.reads.extend(reads.bare);
                found.qualified_reads.extend(reads.qualified);
            }
            Expr::Exists { .. } => {}
            Expr::CompoundFieldAccess { root, access_chain } => {
                if let Some((base, indexes)) =
                    super::super::array::argument_base(root, access_chain)
                {
                    self.refs(&base, pinned, found);
                    for index in indexes {
                        self.refs(index, pinned, found);
                    }
                } else {
                    visit_child_exprs(expr, &mut |child| self.refs(child, pinned, found));
                }
            }
            // An explicit collation changes what `=` matches, whatever the key's own collation
            // (`email = $1 COLLATE "case_insensitive"`): the value fixes no row.
            Expr::Collate { .. } => found.unknown = true,
            // A function that differs per row is not a fixed value, and `ARRAY(SELECT …)` is the
            // rows of a query, not a value the caller sized.
            Expr::Function(function)
                if is_row_variant(&function.name)
                    || matches!(function.args, FunctionArguments::Subquery(_)) =>
            {
                found.unknown = true;
            }
            // A bind, whether `$1` or an interpolation recovered from a template literal.
            Expr::Identifier(ident)
                if is_placeholder_ident_at(ident, self.positions.as_deref()) => {}
            expr @ (Expr::Identifier(_) | Expr::CompoundIdentifier(_)) => match self.column(expr) {
                Some((item, column)) => {
                    if !self.caller_outputs[item].contains(&column) {
                        if self.has_outer
                            && found.correlated
                            && pinned == Some(item)
                            && matches!(unwrap_expr(expr), Expr::Identifier(_))
                        {
                            if let Expr::Identifier(ident) = unwrap_expr(expr) {
                                found.bare_sites.push(ident.span.start);
                            }
                        } else {
                            found.items.insert(item);
                        }
                    }
                }
                None => match self.outer_read(expr).filter(|_| found.correlated) {
                    Some(read) => found.qualified_reads.push(read),
                    None if self.has_outer && found.correlated => {
                        if let Expr::Identifier(ident) = unwrap_expr(expr) {
                            found.bare_sites.push(ident.span.start);
                        } else {
                            found.unknown = true;
                        }
                    }
                    None => found.unknown = true,
                },
            },
            other => visit_child_exprs(other, &mut |child| self.refs(child, pinned, found)),
        }
    }

    /// What `value` is sized by. A column of an enclosing query is one value for each of its
    /// rows: the catalog side credits it only after it finds the enclosing relation.
    pub(in super::super) fn source(&self, value: &Expr, pinned: usize) -> Option<Sourced> {
        self.source_excluding(value, Some(pinned))
    }

    pub(in super::super) fn outer_read(&self, column: &Expr) -> Option<SqlQualifiedRead> {
        let Expr::CompoundIdentifier(parts) = column else {
            return None;
        };
        let [qualifier, _] = parts.as_slice() else {
            return None;
        };
        (!self
            .join_aliases
            .contains(&crate::idents::ident_key(qualifier)))
        .then(|| SqlQualifiedRead {
            qualifier: qualifier.to_string(),
            outer_table: None,
            scopes: Vec::new(),
        })
    }

    /// List bodies are checked independently. Retain the owner behind an alias
    /// so an unknown table cannot supply evidence for a key lookup.
    pub(in super::super::super) fn list_reads(
        &self,
        query: &sqlparser::ast::Query,
        items: &[crate::SqlBoundItem],
    ) -> Vec<SqlQualifiedRead> {
        use crate::SqlBoundItemKind;
        let mut reads = self.reads(query).qualified;
        reads.retain_mut(|read| {
            let qualifier = crate::sql_names::decoded_parts(&read.qualifier);
            let Some(index) = self.item_named(&qualifier) else {
                return false;
            };
            match &items[index].kind {
                SqlBoundItemKind::Table(name) => read.outer_table = Some(name.clone()),
                SqlBoundItemKind::Opaque => return false,
                SqlBoundItemKind::Query(_) | SqlBoundItemKind::Other => {}
            }
            true
        });
        reads
    }

    /// Stored-array syntax retains self-owned dependencies without finite-key credit.
    pub(in super::super) fn stored_source(&self, value: &Expr) -> Option<Sourced> {
        self.source_excluding(value, None)
    }

    fn source_excluding(&self, value: &Expr, pinned: Option<usize>) -> Option<Sourced> {
        let mut found = Refs {
            correlated: pinned.is_some(),
            ..Refs::default()
        };
        self.refs(value, pinned, &mut found);
        found.qualified_reads.sort();
        found.qualified_reads.dedup();
        found.bare_sites.sort();
        found.bare_sites.dedup();
        if found.unknown || pinned.is_some_and(|pinned| found.items.contains(&pinned)) {
            return None;
        }
        let source = if !found.bare_sites.is_empty() {
            SqlPinSource::BareOuter {
                items: found.items.into_iter().collect(),
                sites: found.bare_sites,
            }
        } else if found.items.is_empty() {
            SqlPinSource::Value
        } else {
            SqlPinSource::Items(found.items.into_iter().collect())
        };
        Some(Sourced {
            source,
            reads: found.reads,
            qualified_reads: found.qualified_reads,
        })
    }
}
