use super::{
    session::{Relation, Session},
    table_parents::TableParents,
    Origin,
};
use std::rc::Rc;

pub(super) fn record_origin<'a>(
    session: &mut Session<'a>,
    origin: (&'a str, usize),
    table: &'a [String; 2],
    qualified: bool,
) {
    // Replay can still place uncertain creations. Only a known temporary
    // relation is outside the permanent schema being compared.
    let relation = session.resolve(table, qualified);
    if relation != Relation::Temporary {
        let proof = if relation == Relation::Permanent {
            Origin::Proven
        } else {
            // DISCARD TEMP does not restore the search path.
            Origin::Uncertain(
                session
                    .temporaries
                    .first_opaque
                    .clone()
                    .or_else(|| session.search_path.lost_at.clone()),
            )
        };
        Rc::make_mut(&mut session.origins).insert(origin, proof);
    }
}

pub(super) fn opaque_execution(
    session: &mut Session<'_>,
    can_end_transaction: bool,
    file: &str,
    line: usize,
) {
    session.clear_definitions();
    session.parents = TableParents::unknown();
    let site = Rc::new(no_mistakes_postgres_sql::SchemaProvenance::new(file, line));
    session.doubt_origins(Some(site.clone()));
    session.search_path.lost_at.get_or_insert(site.clone());
    session.temporaries.first_opaque.get_or_insert(site.clone());
    session.temporaries.forget();
    if can_end_transaction {
        session.invalidate_transactions(Some(site));
        session.search_path.invalidate();
    } else {
        session.search_path.set(false, false);
    }
}
