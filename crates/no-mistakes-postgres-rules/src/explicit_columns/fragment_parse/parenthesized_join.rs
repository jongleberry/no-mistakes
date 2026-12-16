use super::context::{consume_from_factor, extract_context_from_tokens};
use super::FragmentContext;
use sqlparser::tokenizer::TokenWithSpan;

pub(super) fn extract(
    inner: &[TokenWithSpan],
    outer_alias: Option<&str>,
    ctx: &mut FragmentContext,
) {
    let mut sub = parse(inner);
    if let Some(alias) = outer_alias {
        sub.join_aliases.clear();
        let derived_alias = sub.from_relations.is_empty().then(|| alias.to_owned());
        sub.derived_aliases = derived_alias.into_iter().collect();
        for (table, binding) in &mut sub.from_relations {
            ctx.join_aliases.push((alias.to_string(), table.clone()));
            *binding = Some(alias.to_string());
        }
        for aliased in &mut sub.column_aliased_relations {
            aliased.relation.1 = Some(alias.to_string());
        }
        let repeated_aliased_table = sub.column_aliased_relations.iter().any(|aliased| {
            sub.from_relations
                .iter()
                .filter(|(table, _)| table == &aliased.relation.0)
                .count()
                > 1
        });
        if repeated_aliased_table {
            sub.column_aliased_relations.clear();
            sub.has_derived_from = true;
        }
    }
    ctx.from_relations.extend(sub.from_relations);
    ctx.join_aliases.extend(sub.join_aliases);
    ctx.derived_aliases.extend(sub.derived_aliases);
    ctx.column_aliased_relations
        .extend(sub.column_aliased_relations);
    ctx.explicit_columns.extend(sub.explicit_columns);
    ctx.has_derived_from |= sub.has_derived_from;
    ctx.derived_queries.extend(sub.derived_queries);
    ctx.function_arguments.extend(sub.function_arguments);
}

pub(super) fn parse(inner: &[TokenWithSpan]) -> FragmentContext {
    let mut sub = FragmentContext::default();
    if let Some(next_i) = consume_from_factor(inner, 0, false, false, &mut sub) {
        extract_context_from_tokens(&inner[next_i..], &mut sub);
    }
    sub
}
