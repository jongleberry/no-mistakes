pub use crate::limits::STEP as exported_fmt;
use crate::limits::STEP as local_fmt;

pub fn label_dual() -> String {
    format!("{local_fmt}")
}
