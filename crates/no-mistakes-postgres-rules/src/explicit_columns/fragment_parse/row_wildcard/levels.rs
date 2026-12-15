use super::{is_cte_relation, FragmentContext, FragmentScopeLevel};
pub(super) fn collect(ctx: &FragmentContext, returning: bool) -> Vec<FragmentScopeLevel> {
    FragmentScopeLevel {
        relations: token_scope_relations(ctx, returning),
        explicit_columns: ctx.explicit_columns.clone(),
        has_opaque: token_scope_is_opaque(ctx),
    }
    .into_levels()
    .into_iter()
    .chain(ctx.outer_scopes.iter().map(|scope| {
        let mut level = FragmentScopeLevel {
            has_opaque: scope.opaque_columns || !scope.derived_aliases.is_empty(),
            ..Default::default()
        };
        if let Some((target, _)) = &scope.mutation_target {
            level.relations.push(target.clone());
        }
        for (rel, _) in &scope.relations {
            if is_cte_relation(&scope.ctes, rel) {
                level.has_opaque = true;
            } else {
                level.relations.push(rel.clone());
            }
        }
        level
    }))
    .collect()
}
fn token_scope_relations(ctx: &FragmentContext, returning: bool) -> Vec<String> {
    let mut relations = Vec::new();
    if returning {
        if let Some((target, _)) = &ctx.mutation_target {
            relations.push(target.clone());
        }
    }
    for pair @ (rel, _) in &ctx.from_relations {
        if !is_cte_relation(&ctx.ctes, rel)
            && !ctx.column_aliased_relations.iter().any(|c| c == pair)
            && !relations.iter().any(|r| r == rel)
        {
            relations.push(rel.clone());
        }
    }
    relations
}

fn token_scope_is_opaque(ctx: &FragmentContext) -> bool {
    !ctx.derived_aliases.is_empty()
        || ctx.has_derived_from
        || ctx
            .from_relations
            .iter()
            .any(|(rel, _)| is_cte_relation(&ctx.ctes, rel))
}
