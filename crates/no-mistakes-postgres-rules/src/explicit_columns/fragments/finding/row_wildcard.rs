use super::super::super::{
    fragment_ast::FragmentStar,
    fragment_parse::FragmentContext,
    resolve::{
        resolve_known_relation, resolve_parenthesized_ident, ParenthesizedIdentQuery,
        ResolvedStarTarget,
    },
};
use super::super::advisory::resolved_relations;
use super::super::{FileScanner, JoinedPieces};
use super::FragmentStarKind;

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
            scope_relations,
            explicit_columns,
            has_opaque_scope_relation,
            matched_local_non_base,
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
        let (all_scope, all_explicit, has_opaque) = merge_parenthesized_context(
            scope_relations,
            explicit_columns,
            *has_opaque_scope_relation,
            star.returning,
            ctx,
        );
        if candidates.is_empty()
            && all_scope.is_empty()
            && all_explicit.is_empty()
            && !has_opaque
            && !saw_local_non_base
        {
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
                format!("unresolved relation `{ident}` for {kind} in SQL fragment"),
            );
            return;
        }
        let matched = (candidates.len() == 1).then(|| candidates[0].as_str());
        match resolve_parenthesized_ident(
            &ParenthesizedIdentQuery {
                ident,
                matched_relation: matched,
                scope_relations: &all_scope,
                scope_explicit_columns: &all_explicit,
                has_opaque_scope_relation: has_opaque,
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

fn merge_parenthesized_context(
    scope_relations: &[String],
    explicit_columns: &[String],
    has_opaque_scope_relation: bool,
    returning: bool,
    ctx: &FragmentContext,
) -> (Vec<String>, Vec<String>, bool) {
    let mut all_scope = scope_relations.to_vec();
    for pair @ (rel, _) in &ctx.from_relations {
        if !ctx.ctes.iter().any(|c| c == rel)
            && !ctx.column_aliased_relations.iter().any(|c| c == pair)
            && !all_scope.iter().any(|r| r == rel)
        {
            all_scope.push(rel.clone());
        }
    }
    if returning {
        if let Some((target, _)) = &ctx.mutation_target {
            if !all_scope.iter().any(|r| r == target) {
                all_scope.push(target.clone());
            }
        }
    }
    let mut all_explicit = explicit_columns.to_vec();
    for col in &ctx.explicit_columns {
        if !all_explicit.iter().any(|c| c == col) {
            all_explicit.push(col.clone());
        }
    }
    let has_opaque = has_opaque_scope_relation
        || !ctx.derived_aliases.is_empty()
        || ctx.has_derived_from
        || ctx
            .from_relations
            .iter()
            .any(|(r, _)| ctx.ctes.iter().any(|c| c == r));
    (all_scope, all_explicit, has_opaque)
}
