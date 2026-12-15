use rustc_hash::{FxHashMap, FxHashSet};

pub const SUBJECT: u8 = 1;
pub const TEST_LOCATION: u8 = 2;
pub const SOURCE_LOCATION: u8 = 4;
pub const MANIFEST: u8 = 8;
pub const EXISTING_SOURCE: u8 = 16;

#[derive(Default)]
pub struct AuditPaths {
    pub uncertain: FxHashSet<String>,
    pub coverage: FxHashMap<String, u8>,
}

impl AuditPaths {
    pub(super) fn merge_into(
        self,
        uncertain: &mut FxHashSet<String>,
        coverage: &mut FxHashMap<String, u8>,
    ) {
        uncertain.extend(self.uncertain);
        for (file, bits) in self.coverage {
            *coverage.entry(file).or_default() |= bits;
        }
    }
}
