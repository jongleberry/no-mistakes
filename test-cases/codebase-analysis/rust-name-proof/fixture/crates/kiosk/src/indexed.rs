// A field that is indexed inside a macro is not a call.
use crate::config::Config;

pub struct Row {
    pub total: [u32; 1],
}

pub fn indexed(_config: Config, row: Row) -> String {
    format!("{}", row.total[0])
}
