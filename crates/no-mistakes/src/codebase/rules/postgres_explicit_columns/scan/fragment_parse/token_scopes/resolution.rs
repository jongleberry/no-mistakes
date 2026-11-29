use super::super::{find_qualified, FragmentContext};

pub(in super::super) fn resolve_qualified_relations(
    ctx: &FragmentContext,
    name: &str,
    returning: bool,
) -> Vec<(String, bool)> {
    let target = || find_qualified(ctx.mutation_target.as_slice(), name);
    if returning {
        if let Some(found) = target() {
            return vec![(found, true)];
        }
    }
    let local = resolve_scope(name, &ctx.from_relations, &ctx.join_aliases);
    if !local.is_empty() {
        return local;
    }
    if !returning {
        if let Some(found) = target() {
            return vec![(found, false)];
        }
    }
    if ctx.derived_aliases.iter().any(|alias| alias == name) {
        return Vec::new();
    }
    for level in &ctx.outer_scopes {
        if let Some(found) = find_qualified(level.mutation_target.as_slice(), name) {
            return vec![(found, true)];
        }
        let resolved = resolve_scope(name, &level.relations, &level.join_aliases);
        if !resolved.is_empty() {
            return resolved;
        }
        if level.derived_aliases.iter().any(|alias| alias == name) {
            break;
        }
    }
    Vec::new()
}

fn resolve_scope(
    name: &str,
    relations: &[(String, Option<String>)],
    join_aliases: &[(String, String)],
) -> Vec<(String, bool)> {
    let joined: Vec<_> = join_aliases
        .iter()
        .filter(|(alias, _)| alias == name)
        .map(|(_, relation)| (relation.clone(), false))
        .collect();
    if !joined.is_empty() {
        return joined;
    }
    find_qualified(relations, name)
        .into_iter()
        .map(|relation| (relation, false))
        .collect()
}

pub(in super::super) fn is_known_cte_or_derived(ctx: &FragmentContext, q: &str) -> bool {
    ctx.ctes.iter().any(|c| c == q)
        || ctx.derived_aliases.iter().any(|a| a == q)
        || ctx
            .outer_scopes
            .iter()
            .any(|s| s.derived_aliases.iter().any(|a| a == q))
}
