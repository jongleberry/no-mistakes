pub(crate) const STEP: u64 = 3;

pub(crate) struct Cap;

pub(crate) fn clamp(value: u64) -> u64 {
    value.min(9)
}
