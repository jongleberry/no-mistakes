use super::super::{
    finding::{fragment_uncertainty, relation_message, sql_finding},
    fragment_ast::types::FragmentStarKind,
    fragment_ast::FragmentStar,
    fragment_parse::FragmentContext,
};
use super::advisory::{advisory, is_placeholder_relation, resolved_relations};
use super::{FileScanner, JoinedPieces};

mod local;
#[path = "finding/row_wildcard.rs"]
mod row_wildcard;

impl FileScanner<'_> {
    pub(super) fn resolve_star(
        &mut self,
        star: &FragmentStar,
        ctx: &FragmentContext,
        pieces: &JoinedPieces,
        index: usize,
        line: usize,
        origin: u32,
    ) {
        let (kind, verb) = if star.returning {
            ("RETURNING *", "returns")
        } else {
            ("SELECT *", "reads")
        };
        match &star.kind {
            FragmentStarKind::UnrecognizedExpr => {
                self.emit_advisory(
                    origin,
                    line,
                    &format!("unknown-row-wildcard:{kind}"),
                    star.returning,
                    format!(
                        "unknown-row-wildcard: {kind} expands a row expression whose columns cannot be determined statically; expand a known relation or list explicit columns"
                    ),
                );
            }
            FragmentStarKind::StaticCast => {
                self.resolve_static_cast(star, line, origin, kind, verb);
            }
            FragmentStarKind::ParenthesizedIdent { .. } => {
                self.resolve_parenthesized_star(
                    star,
                    ctx,
                    pieces,
                    (index, line, origin),
                    (kind, verb),
                );
            }
            FragmentStarKind::Relation => {
                let candidates = resolved_relations(star, ctx);
                if candidates.is_empty() {
                    if star
                        .qualifier
                        .as_deref()
                        .is_some_and(|q| pieces.declares(q))
                    {
                        return;
                    }
                    let detail = match &star.qualifier {
                        Some(q) => format!("unresolved relation `{q}` for {kind} in SQL fragment"),
                        None => format!("unresolved relation for {kind} in SQL fragment"),
                    };
                    self.emit_advisory(
                        origin,
                        line,
                        &format!("unresolved:{kind}"),
                        star.returning,
                        detail,
                    );
                    return;
                }
                for (relation, is_physical_target) in candidates {
                    if self.is_local_relation_alias(
                        star,
                        ctx,
                        pieces,
                        index,
                        &relation,
                        is_physical_target,
                    ) {
                        continue;
                    }
                    if is_placeholder_relation(&relation) {
                        let alias = star
                            .qualifier
                            .as_deref()
                            .map(|q| format!(" (`{q}.*`)"))
                            .unwrap_or_default();
                        self.emit_advisory(origin, line, &format!("placeholder:{kind}"), star.returning,
                            format!("unresolved interpolated relation for {kind}{alias} in SQL fragment"));
                    } else {
                        self.emit_for_relation(origin, line, star.returning, &relation, kind, verb);
                    }
                }
            }
        }
    }

    pub(super) fn emit_for_relation(
        &mut self,
        origin: u32,
        line: usize,
        returning: bool,
        relation: &str,
        kind: &str,
        verb: &str,
    ) {
        if is_placeholder_relation(relation) {
            self.emit_advisory(
                origin,
                line,
                &format!("placeholder:{kind}"),
                returning,
                format!("unresolved interpolated relation for {kind} in SQL fragment"),
            );
            return;
        }
        if let Some(text) = relation_message(kind, verb, relation, self.opts, self.catalog) {
            if self.advise_only {
                self.assumed_narrowing
                    .push((origin, line, returning, relation.to_string()));
            } else if self
                .seen
                .insert((origin, line, returning, relation.to_string()))
            {
                self.findings
                    .push(sql_finding(self.rel, line, &text, relation));
            }
        } else if let Some(detail) =
            fragment_uncertainty(self.catalog, relation, self.opts.max_columns, kind)
        {
            // A star narrowed by unseen SQL stays advice even with the table known.
            self.needs_table_facts |=
                !self.advise_only && crate::relations::unknown_user_table(self.catalog, relation);
            self.emit_advisory(
                origin,
                line,
                &format!("unresolved:{relation}"),
                returning,
                detail,
            );
        }
    }

    pub(super) fn flush_assumed_narrowing(&mut self) {
        for star in std::mem::take(&mut self.assumed_narrowing) {
            if self.seen.contains(&star) {
                continue;
            }
            let (origin, line, returning, relation) = star;
            let kind = if returning { "RETURNING *" } else { "SELECT *" };
            self.emit_advisory(
                origin,
                line,
                &format!("assumed-narrowing:{relation}"),
                returning,
                format!("{kind} on `{relation}` may be narrowed by SQL the analyzer cannot see in this builder. List the required columns from `{relation}` in the inner projection."),
            );
        }
    }

    fn emit_advisory(
        &mut self,
        origin: u32,
        line: usize,
        key: &str,
        returning: bool,
        detail: String,
    ) {
        if self.seen.insert((origin, line, returning, key.to_string())) {
            self.advisories.push(advisory(
                self.opts,
                self.rel,
                self.source,
                line,
                returning,
                detail,
            ));
        }
    }
}
