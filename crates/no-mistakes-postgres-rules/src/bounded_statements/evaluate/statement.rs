use super::{
    accepts::DomainAccept, evaluate, possible_temporary, scalar_reads, target, Offender, ViewBounds,
};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlBoundFact};

pub struct Judgment {
    pub offenders: Vec<Offender>,
    pub accepts: Vec<DomainAccept>,
}

pub fn judgment_with_views(
    fact: &SqlBoundFact,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Judgment {
    judgment(fact, catalog, views, false)
}

pub fn variant_judgment_with_views(
    fact: &SqlBoundFact,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Judgment {
    judgment(fact, catalog, views, true)
}

/// The relations that make `fact` unbounded. A relation the catalog does not know is not
/// judged, and it bounds nothing either: it can supply every value of a column pinned to it.
pub fn offenders(fact: &SqlBoundFact, catalog: &SchemaCatalog) -> Vec<Offender> {
    judgment(fact, catalog, &ViewBounds::default(), false).offenders
}

pub fn offenders_with_views(
    fact: &SqlBoundFact,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Vec<Offender> {
    judgment(fact, catalog, views, false).offenders
}

pub fn variant_offenders_with_views(
    fact: &SqlBoundFact,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
) -> Vec<Offender> {
    judgment(fact, catalog, views, true).offenders
}

pub(super) fn judgment(
    fact: &SqlBoundFact,
    catalog: &SchemaCatalog,
    views: &ViewBounds,
    precise_columns: bool,
) -> Judgment {
    let temporary = possible_temporary::project(&fact.query, catalog);
    let query = scalar_reads::project(&temporary, fact.scalar_reads.as_ref(), catalog);
    let query = super::body_reads::project(&query, &fact.lateral_qualified_reads, catalog, views);
    let complete_target = views.complete_sets.target(fact, &query, catalog);
    let mut evaluation = evaluate(
        &query,
        catalog,
        views,
        precise_columns || complete_target.is_some(),
        fact.target,
    );
    let complete_target = complete_target.filter(|_| {
        fact.target
            .is_some_and(|index| !target::proven_bounded(&query, index, &evaluation, catalog))
    });
    let offenders = if let Some((table, line, column)) = complete_target {
        let mut inputs = std::mem::take(&mut evaluation.offenders);
        inputs.retain(|offender| {
            (offender.table.as_str(), offender.line, offender.column) != (table, line, column)
        });
        for input in &mut inputs {
            input.complete_set_input = true;
        }
        inputs
    } else {
        match fact.target {
            Some(target_index) => {
                target::offenders(&query, target_index, &evaluation, catalog, views)
            }
            None => std::mem::take(&mut evaluation.offenders),
        }
    };
    Judgment {
        offenders,
        accepts: evaluation.accepts,
    }
}
