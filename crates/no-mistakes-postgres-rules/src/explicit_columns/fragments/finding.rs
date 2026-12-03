use super::super::{
    finding::{relation_message, sql_finding},
    fragment_ast::FragmentStar,
    fragment_parse::FragmentContext,
};
use super::advisory::{advisory, is_placeholder_relation, resolved_relations};
use super::{FileScanner, JoinedPieces};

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
            if !is_physical_target
                && no_mistakes_postgres_sql::idents::relation_suffix_key(&relation) == relation
                && (ctx.ctes.iter().any(|cte| cte == &relation)
                    || pieces.declares_cte(index, star.line, &relation)
                    || star.relation.is_none()
                        && (pieces.declares_named(star, &relation)
                            || ctx.derived_aliases.iter().any(|a| a == &relation)))
            {
                continue;
            }
            if is_placeholder_relation(&relation) {
                self.emit_advisory(
                    origin,
                    line,
                    &format!("placeholder:{kind}"),
                    star.returning,
                    format!("unresolved interpolated relation for {kind} in SQL fragment"),
                );
                continue;
            }
            if let Some(text) = relation_message(kind, verb, &relation, self.opts, self.catalog) {
                if self.advise_only {
                    self.assumed_narrowing
                        .push((origin, line, star.returning, relation));
                } else if self
                    .seen
                    .insert((origin, line, star.returning, relation.clone()))
                {
                    self.findings
                        .push(sql_finding(self.rel, line, &text, &relation));
                }
            } else if self.catalog.relation(&relation).is_none()
                && self.catalog.view_relation(&relation).is_none()
        && self.catalog.builtin_relation(&relation).is_none()
            {
                self.emit_advisory(
                    origin,
                    line,
                    &format!("unresolved:{relation}"),
                    star.returning,
                    format!("unresolved relation `{relation}` for {kind} in SQL fragment"),
                );
            }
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
                format!("{kind} on `{relation}` may be narrowed by SQL the analyzer cannot see in this builder"),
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
