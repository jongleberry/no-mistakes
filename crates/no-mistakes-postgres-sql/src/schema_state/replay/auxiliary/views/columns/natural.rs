use super::{reads, BTreeSet, Query, RelationKey, SchemaState, SetExpr, TableFactor};
use std::collections::BTreeMap;

pub(in super::super) struct NaturalJoin {
    pub(in super::super) keys: BTreeSet<String>,
    pub(in super::super) owners: BTreeMap<String, RelationKey>,
}

// PostgreSQL freezes a NATURAL join at creation and deparses it with USING.
// Limit the proof to one join between two bound, fully known inputs.
pub(in super::super) fn natural_join_columns(
    query: &Query,
    state: &SchemaState,
    dependencies: &BTreeSet<RelationKey>,
) -> Option<NaturalJoin> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [from] = select.from.as_slice() else {
        return None;
    };
    let [join] = from.joins.as_slice() else {
        return None;
    };
    if !matches!(
        crate::usage::join_constraint(&join.join_operator),
        Some(sqlparser::ast::JoinConstraint::Natural)
    ) || query.with.is_some()
        || dependencies.len() != 2
        || ![&from.relation, &join.relation].iter().all(|factor| {
            matches!(factor, TableFactor::Table { args: None, alias, .. }
                if alias.as_ref().is_none_or(|alias| alias.columns.is_empty()))
        })
    {
        return None;
    }
    let columns = |key: &RelationKey| {
        let relation = &state.relations[key];
        relation.coverage.columns.is_proven().then(|| {
            relation
                .columns
                .iter()
                .map(|col| col.name.clone())
                .collect::<BTreeSet<_>>()
        })
    };
    let left = columns(dependencies.first()?)?;
    let right = columns(dependencies.last()?)?;
    // A later ADD COLUMN on the other input must not change name resolution.
    let mut owners = BTreeMap::new();
    if let Some(names) = select.selection.as_ref().and_then(reads::collect) {
        for name in names {
            let owner = match (left.contains(&name), right.contains(&name)) {
                (true, false) => dependencies.first()?,
                (false, true) => dependencies.last()?,
                _ => continue,
            };
            owners.insert(name, owner.clone());
        }
    }
    Some(NaturalJoin {
        keys: left.intersection(&right).cloned().collect(),
        owners,
    })
}
