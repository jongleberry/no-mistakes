use crate::catalog::supplement::CatalogSupplement;
use crate::SchemaCoverageCategory as Category;

/// Ordering coverage proves column names and types but never comments or enum
/// definitions. A gap covered only by that partial evidence stays a gap for
/// rules whose checks need the unproven facets.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Full,
    OrderingPartial,
    Unresolved,
}

impl From<bool> for Resolution {
    fn from(resolved: bool) -> Self {
        if resolved {
            Resolution::Full
        } else {
            Resolution::Unresolved
        }
    }
}

/// A statement whose only uncertainty is the final definition of exactly
/// these routines resolves when catalog evidence carries each one; unbounded
/// mutations and replacements outside the catalog schema never qualify.
pub fn exact_routines_covered(
    exact: Option<&[(no_mistakes_postgres_sql::SchemaFunctionKey, bool)]>,
    covers: impl Fn(&no_mistakes_postgres_sql::SchemaFunctionKey) -> bool,
) -> bool {
    exact.is_some_and(|targets| !targets.is_empty() && targets.iter().all(|(key, _)| covers(key)))
}

/// Strict resolution for supplement-backed projections: exact routine
/// replacement scopes resolve through catalogued definitions, then targeted
/// and completeness evidence apply. A gap scoped to exact routines has no
/// other uncertainty, so relation coverage and object completeness never
/// clear it — only final catalog evidence for those routines does.
pub fn supplement_resolution(
    supplement: &CatalogSupplement,
    target: Option<&(String, String)>,
    category: Category,
    exact: Option<&[(no_mistakes_postgres_sql::SchemaFunctionKey, bool)]>,
    complete: impl Fn(Category) -> bool,
) -> Resolution {
    if exact.is_some_and(|targets| !targets.is_empty()) {
        return exact_routines_covered(exact, |key| supplement.covers_routine(key)).into();
    }
    (supplement.resolves_category(target, category) || complete(category)).into()
}
