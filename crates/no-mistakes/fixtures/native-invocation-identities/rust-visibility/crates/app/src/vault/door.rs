mod lock;

pub(super) use lock::*;

pub(in crate::vault) fn open() -> u8 {
    1
}
