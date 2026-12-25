//! A view key exists only when the definition gives at most one row for each base primary key.
mod join;
mod projection;
use join::{joined_tables, plain_table};
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::CatalogLifecycleLookup;
use projection::{projected, Others};
use sqlparser::ast::{GroupByExpr, Select, SetExpr};

/// How much of a view definition is read.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// The shape that makes an uncapped read of the view a finding.
    Reportable,
    /// The same shape with no inheritance parent, where an alias also hides its table name,
    /// so the key holds.
    Strict,
    /// Also inner joins, join chains, and other items that keep one row for each base row.
    /// It proves keys only, so it never adds a finding.
    Wide,
}

/// The base relation, its primary key, and the view's names for these columns, in one order.
pub(super) struct ViewKey {
    pub(super) base: String,
    pub(super) physical: Vec<String>,
    pub(super) visible: Vec<String>,
}

pub fn visible_key(catalog: &SchemaCatalog, name: &str) -> Option<Vec<String>> {
    view_key(catalog, name).map(|key| key.visible)
}

pub(super) fn view_key(catalog: &SchemaCatalog, name: &str) -> Option<ViewKey> {
    key_in(catalog, name, Shape::Strict).or_else(|| key_in(catalog, name, Shape::Wide))
}

/// Whether `name` is a supported view shape whose uncapped reads should be reported,
/// even when an inheritance parent prevents proving a unique key on it.
pub fn has_reportable_shape(catalog: &SchemaCatalog, name: &str) -> bool {
    key_in(catalog, name, Shape::Reportable).is_some()
}

fn key_in(catalog: &SchemaCatalog, name: &str, shape: Shape) -> Option<ViewKey> {
    let query = catalog.view_query(name)?;
    if query.with.is_some()
        || query.limit_clause.is_some()
        || query.fetch.is_some()
        || !query.pipe_operators.is_empty()
    {
        return None;
    }
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    if !one_relation(select) {
        return None;
    }
    let from = select.from.first()?;
    let (base_name, mut base_quals) = plain_table(&from.relation)?;
    if catalog.view_relation(&base_name).is_some()
        || (shape != Shape::Reportable && catalog.has_inheritance_descendants(&base_name))
    {
        return None;
    }
    let primary_key = catalog
        .bounded_relation(&base_name)?
        .primary_key
        .clone()
        .filter(|key| !key.is_empty())?;
    // An alias hides the table name, which a joined table may then use.
    if shape != Shape::Reportable {
        base_quals.drain(..base_quals.len().saturating_sub(1));
    }
    let joined = joined_tables(&from.joins, &base_quals, catalog, shape)?;
    let others = (shape == Shape::Wide).then(|| Others {
        joined,
        scalar_functions: catalog.scalar_function_names(),
    });
    if others
        .as_ref()
        .is_some_and(|others| !others.order_keeps_rows(&query))
    {
        return None;
    }
    let bare_columns = from.joins.is_empty();
    let visible = projected(
        select,
        &base_quals,
        &primary_key,
        bare_columns,
        others.as_ref(),
    )?;
    Some(ViewKey {
        base: base_name,
        physical: primary_key,
        visible,
    })
}

fn one_relation(select: &Select) -> bool {
    let grouped = match &select.group_by {
        GroupByExpr::Expressions(items, modifiers) => !items.is_empty() || !modifiers.is_empty(),
        GroupByExpr::All(_) => true,
    };
    !grouped
        && select.distinct.is_none()
        && select.top.is_none()
        && select.having.is_none()
        && select.qualify.is_none()
        && select.lateral_views.is_empty()
        && select.connect_by.is_empty()
        && select.from.len() == 1
}

#[cfg(test)]
mod tests;
