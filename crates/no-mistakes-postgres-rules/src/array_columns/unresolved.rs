use super::scan::element_type;
use super::Compiled;
use no_mistakes_postgres_sql::decoded_parts;

pub(super) enum Deferral {
    Policy,
    MatchingAllowance,
}

// An explicit array needs no type lookup unless its element might be an
// exempt enum. A generated PostgreSQL array name can hide the array itself.
pub(super) fn deferral(data_type: &str, allow_enums: bool, allowed: &[String]) -> Option<Deferral> {
    if let Some(element) = element_type(data_type) {
        return (allow_enums && !Compiled::listed(allowed, element)).then_some(Deferral::Policy);
    }
    if decoded_parts(data_type)
        .last()
        .is_some_and(|name| name.starts_with('_'))
    {
        Some(Deferral::Policy)
    } else {
        Some(Deferral::MatchingAllowance)
    }
}

impl Deferral {
    pub(super) fn warns(self, matches_allowance: impl FnOnce() -> bool) -> bool {
        matches!(self, Self::Policy) || matches_allowance()
    }
}
