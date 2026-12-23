pub(crate) const STEP: u64 = 3;

pub(crate) struct Cap;

pub(crate) fn ceiling() -> Option<u64> {
    Some(STEP)
}

pub(crate) fn clamp(value: u64) -> u64 {
    value.min(9)
}
