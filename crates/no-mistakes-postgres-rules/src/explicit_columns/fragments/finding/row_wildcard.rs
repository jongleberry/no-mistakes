use super::super::super::{
    fragment_ast::types::FragmentStarKind,
    fragment_ast::FragmentStar,
    fragment_parse::{context_level, FragmentContext},
    resolve::{
        resolve_known_relation, resolve_parenthesized_ident, ParenthesizedIdentQuery,
        ResolvedStarTarget, ScopeLevelRef,
    },
};
use super::super::advisory::resolved_relations;
use super::super::{FileScanner, JoinedPieces};

impl FileScanner<'_> {
    pub(super) fn resolve_static_cast(
        &mut self,
        star: &FragmentStar,
        line: usize,
        origin: u32,
        kind: &str,
        verb: &str,
    ) {
        let rel = star.relation.as_deref().unwrap_or_default();
        if let Some(resolved_rel) = resolve_known_relation(rel, self.opts, self.catalog) {
            self.emit_for_relation(origin, line, star.returning, &resolved_rel, kind, verb);
        } else {
            self.emit_advisory(
                origin,
                line,
                &format!("unknown-row-wildcard:cast:{rel}"),
                star.returning,
                format!(
                    "unknown-row-wildcard: {kind} casts to `{rel}` which is not a known relation in the schema catalog; list explicit columns or add the relation to the catalog"
                ),
            );
        }
    }

    pub(super) fn resolve_parenthesized_star(
        &mut self,
        star: &FragmentStar,
        ctx: &FragmentContext,
        pieces: &JoinedPieces,
        (index, line, origin): (usize, usize, u32),
        (kind, verb): (&str, &str),
    ) {
        let FragmentStarKind::ParenthesizedIdent {
            ident,
            scope_levels,
            matched_local_non_base,
            needs_ctx_fallback,
        } = &star.kind
        else {
            return;
        };
        let mut saw_local_non_base = *matched_local_non_base;
        let candidates: Vec<_> = resolved_relations(star, ctx)
            .into_iter()
            .filter(|(rel, phys)| {
                let is_local = self.is_local_relation_alias(star, ctx, pieces, index, rel, *phys);
                saw_local_non_base |= is_local;
                !is_local
            })
            .map(|(rel, _)| rel)
            .collect();
        let mut levels = scope_levels.clone();
        if *needs_ctx_fallback {
            let fallback = context_level(ctx, star.returning);
            if !fallback.is_empty() {
                levels.push(fallback);
            }
        }
        if candidates.is_empty() && levels.is_empty() && !saw_local_non_base {
            if star
                .qualifier
                .as_deref()
                .is_some_and(|q| pieces.declares(q))
            {
                return;
            }
            self.emit_advisory(
                origin,
                line,
                &format!("unresolved:{kind}"),
                star.returning,
                format!("unresolved relation `{ident}` for {kind} in SQL fragment; list explicit columns or make the relation and its output columns statically visible"),
            );
            return;
        }
        let matched = (candidates.len() == 1).then(|| candidates[0].as_str());
        let level_refs: Vec<_> = levels
            .iter()
            .map(|level| ScopeLevelRef {
                relations: &level.relations,
                column_aliased_relations: &level.column_aliased_relations,
                explicit_columns: &level.explicit_columns,
                has_opaque: level.has_opaque,
            })
            .collect();
        match resolve_parenthesized_ident(
            &ParenthesizedIdentQuery {
                ident,
                matched_relation: matched,
                scope_levels: &level_refs,
                matched_local_non_base: saw_local_non_base,
                kind,
            },
            self.opts,
            self.catalog,
        ) {
            ResolvedStarTarget::NonTableColumn => {}
            ResolvedStarTarget::Relation(relation) => {
                self.emit_for_relation(origin, line, star.returning, &relation, kind, verb);
            }
            ResolvedStarTarget::Uncertain(detail) => {
                self.emit_advisory(
                    origin,
                    line,
                    &format!("unknown-row-wildcard:{ident}"),
                    star.returning,
                    detail,
                );
            }
        }
    }
}
