use crate::safe::Safe;

pub fn open(safe: Safe) {
    safe.unlock_safe();
}
