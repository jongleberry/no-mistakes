use super::{table_matches, Query, Relation, RequiredMatch};
use no_mistakes_postgres_sql::{
    idents::relation_part_key,
    source::{
        PostgresSqlQueryClause as Clause, PostgresSqlQueryColumn as Column,
        PostgresSqlQueryEquality as Equality, PostgresSqlQueryJoinKind as Join,
    },
};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Proof {
    Missing,
    Unknown,
    Present,
}

pub(super) fn check(query: &Query, read: &Relation, pair: &RequiredMatch) -> Proof {
    if read.span.is_none() {
        return Proof::Unknown;
    }
    let mut proof = Proof::Missing;
    for eq in &query.equalities {
        if !mandatory(query, read, eq) {
            continue;
        }
        let (Some(left), Some(right)) = (&eq.left, &eq.right) else {
            continue;
        };
        for (source, target) in [(left, right), (right, left)] {
            if source.relation_id.is_some_and(|id| id != read.id)
                || target.relation_id == Some(read.id)
            {
                continue;
            }
            if !column_matches(source, &pair.source_column) || !column_matches(target, &pair.column)
            {
                continue;
            }
            let Some(peer) = target.relation_id.map(|id| &query.relations[id]) else {
                proof = Proof::Unknown;
                continue;
            };
            if peer.scope_id != eq.scope_id || !table_matches(peer, &pair.table) {
                continue;
            }
            if (eq.scope_id != read.scope_id && query.possible_empty_groups.contains(&eq.scope_id))
                || source.relation_id.is_none()
                || !read.column_aliases.is_empty()
                || !peer.column_aliases.is_empty()
            {
                proof = Proof::Unknown;
                continue;
            }
            return Proof::Present;
        }
    }
    proof.max(using_match(query, read, pair))
}

fn using_match(query: &Query, read: &Relation, pair: &RequiredMatch) -> Proof {
    if pair.source_column != pair.column {
        return Proof::Missing;
    }
    let mut proof = Proof::Missing;
    for join in &query.joins {
        if join.kind != Join::Inner || join.scope_id != read.scope_id {
            continue;
        }
        if !join.using_columns.iter().any(|name| {
            name.parts
                .last()
                .is_some_and(|part| relation_part_key(&part.identity) == pair.column)
        }) {
            continue;
        }
        let (side, peers) = if join.left.contains(&read.id) {
            (&join.left, &join.right)
        } else if join.right.contains(&read.id) {
            (&join.right, &join.left)
        } else {
            continue;
        };
        for &id in peers {
            let peer = &query.relations[id];
            if !table_matches(peer, &pair.table) {
                continue;
            }
            // USING names a column of each join input. A composite input can
            // expose another table's column or a merged output of a prior join.
            if side.len() == 1
                && peers.len() == 1
                && read.column_aliases.is_empty()
                && peer.column_aliases.is_empty()
            {
                return Proof::Present;
            }
            proof = Proof::Unknown;
        }
    }
    proof
}

fn column_matches(column: &Column, required: &str) -> bool {
    column
        .name
        .parts
        .last()
        .is_some_and(|part| relation_part_key(&part.identity) == required)
}

fn mandatory(query: &Query, read: &Relation, eq: &Equality) -> bool {
    if !eq.context.mandatory {
        return false;
    }
    if eq.scope_id == read.scope_id {
        return eq.clause == Clause::Where
            || (eq.clause == Clause::JoinOn
                && eq
                    .join_id
                    .is_some_and(|id| query.joins[id].kind == Join::Inner));
    }
    eq.clause == Clause::Where
        && query.scopes[eq.scope_id].clause == Clause::Where
        && query.exists.iter().any(|exists| {
            exists.scope_id == read.scope_id
                && exists.subquery_scope_id == eq.scope_id
                && exists.context.effective_mandatory == Some(true)
                && exists.effective_negated == Some(false)
        })
}
