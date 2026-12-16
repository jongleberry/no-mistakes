use super::super::{FragmentColumnAliasedRelation, OuterScope};
use super::{is_cte_relation, FragmentContext, FragmentScopeLevel};
use no_mistakes_postgres_sql::statements::SqlStarColumnAliasedRelation;

pub(super) fn collect(ctx: &FragmentContext, returning: bool) -> Vec<FragmentScopeLevel> {
    context_level(ctx, returning)
        .into_levels()
        .into_iter()
        .chain(ctx.outer_scopes.iter().map(outer_level))
        .collect()
}

pub(in crate::explicit_columns) fn context_level(
    ctx: &FragmentContext,
    returning: bool,
) -> FragmentScopeLevel {
    let mut level = FragmentScopeLevel {
        relations: token_scope_relations(ctx, returning),
        explicit_columns: ctx.explicit_columns.clone(),
        has_opaque: token_scope_is_opaque(ctx),
        ..Default::default()
    };
    level.has_opaque |= split_column_aliased_relations(
        &ctx.ctes,
        &ctx.column_aliased_relations,
        &mut level.explicit_columns,
        &mut level.column_aliased_relations,
    );
    level
}

fn outer_level(scope: &OuterScope) -> FragmentScopeLevel {
    let mut level = FragmentScopeLevel {
        has_opaque: scope.opaque_columns
            || !scope.derived_aliases.is_empty()
            || scope
                .relations
                .iter()
                .any(|(rel, _)| is_cte_relation(&scope.ctes, rel)),
        ..Default::default()
    };
    if let Some((target, _)) = &scope.mutation_target {
        level.relations.push(target.clone());
    }
    level.has_opaque |= split_column_aliased_relations(
        &scope.ctes,
        &scope.column_aliased_relations,
        &mut level.explicit_columns,
        &mut level.column_aliased_relations,
    );
    push_base_relations(
        &scope.relations,
        &scope.ctes,
        &scope.column_aliased_relations,
        &mut level.relations,
    );
    level
}

fn split_column_aliased_relations(
    ctes: &[String],
    relations: &[FragmentColumnAliasedRelation],
    explicit_columns: &mut Vec<String>,
    column_aliased_relations: &mut Vec<SqlStarColumnAliasedRelation>,
) -> bool {
    let mut aliased_cte = false;
    for aliased in relations {
        if is_cte_relation(ctes, &aliased.relation.0) {
            aliased_cte = true;
            explicit_columns.extend(aliased.column_aliases.iter().cloned());
        } else {
            column_aliased_relations.push(SqlStarColumnAliasedRelation {
                relation: aliased.relation.0.clone(),
                column_aliases: aliased.column_aliases.clone(),
            });
        }
    }
    aliased_cte
}

fn token_scope_relations(ctx: &FragmentContext, returning: bool) -> Vec<String> {
    let mut relations = Vec::new();
    if returning {
        if let Some((target, _)) = &ctx.mutation_target {
            relations.push(target.clone());
        }
    }
    push_base_relations(
        &ctx.from_relations,
        &ctx.ctes,
        &ctx.column_aliased_relations,
        &mut relations,
    );
    relations
}

fn push_base_relations(
    relations: &[(String, Option<String>)],
    ctes: &[String],
    column_aliased_relations: &[FragmentColumnAliasedRelation],
    out: &mut Vec<String>,
) {
    for pair @ (rel, _) in relations {
        if !is_cte_relation(ctes, rel)
            && !column_aliased_relations
                .iter()
                .any(|c| c.relation.0 == pair.0 && c.relation.1 == pair.1)
            && !out.iter().any(|r| r == rel)
        {
            out.push(rel.clone());
        }
    }
}

fn token_scope_is_opaque(ctx: &FragmentContext) -> bool {
    !ctx.derived_aliases.is_empty()
        || ctx.has_derived_from
        || ctx
            .from_relations
            .iter()
            .any(|(rel, _)| is_cte_relation(&ctx.ctes, rel))
}
