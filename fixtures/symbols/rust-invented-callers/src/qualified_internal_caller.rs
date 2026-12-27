use crate::badge::Badge;

pub fn make_qualified() -> Badge {
    <Badge>::internal_new()
}
