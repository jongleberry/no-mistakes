use super::{BaseRel, StarScope};
use crate::idents::{ident_key, relation_part_key, relation_suffix_key};
use crate::statements::{SqlStarColumnAliasedRelation, SqlStarScopeLevel};
use sqlparser::ast::Ident;

impl StarScope {
    pub(in crate::statements::select::stars) fn to_level(&self) -> SqlStarScopeLevel {
        SqlStarScopeLevel {
            relations: self.relation_names(),
            column_aliased_relations: self
                .rels
                .iter()
                .filter(|rel| !rel.column_aliases.is_empty())
                .map(|rel| SqlStarColumnAliasedRelation {
                    relation: rel.table.clone(),
                    column_aliases: rel.column_aliases.clone(),
                })
                .collect(),
            explicit_columns: self.explicit_columns.clone(),
            has_opaque: self.has_opaque_relation,
        }
    }

    pub(in crate::statements::select::stars) fn resolve_parenthesized<'a>(
        ident: &Ident,
        scope: &'a Self,
        outer_scopes: &'a [Self],
    ) -> (&'a str, bool) {
        let key = relation_part_key(&ident_key(ident));
        if key.is_empty() {
            return ("", false);
        }
        for level in std::iter::once(scope).chain(outer_scopes.iter()) {
            let mut bases = level.rels.iter().filter(|rel| matches_rel(rel, &key));
            let first_base = bases.next();
            let multiple_bases = bases.next().is_some();
            let non_base = level.local_non_base_names.iter().any(|n| n == &key);
            if level.join_aliases.contains(&key)
                || multiple_bases
                || (first_base.is_some() && non_base)
            {
                return ("", false);
            }
            if let Some(rel) = first_base {
                return (rel.table.as_str(), false);
            }
            if non_base {
                return ("", true);
            }
        }
        ("", false)
    }
}

fn matches_rel(rel: &BaseRel, key: &str) -> bool {
    !rel.hidden_by_join_alias
        && match rel.alias.as_deref() {
            Some(alias) => alias == key,
            None => rel.table == key || relation_suffix_key(&rel.table) == key,
        }
}
