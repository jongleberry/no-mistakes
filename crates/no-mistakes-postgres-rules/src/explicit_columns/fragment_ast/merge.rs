use super::{dml, factors, items, FragmentStar, Scope};
use sqlparser::ast::{Merge, OutputClause};

pub(super) fn collect(merge: &Merge, scope: Scope<'_>, out: &mut Vec<FragmentStar>) {
    let mut visible: Vec<_> = dml::target_rel(&merge.table).into_iter().collect();
    factors::push_factor(&merge.source, scope, &mut visible, None, out);
    if let Some(OutputClause::Returning { select_items, .. }) = &merge.output {
        items::collect_items(select_items, &visible, scope, true, false, out);
    }
}
