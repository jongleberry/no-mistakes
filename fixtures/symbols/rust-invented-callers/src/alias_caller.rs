use crate::badge::Badge;

type Alias = Badge;

pub fn make() -> Badge {
    Alias::internal_new()
}
