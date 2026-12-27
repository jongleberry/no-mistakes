pub use crate::alpha::spark as exported_fmt;
use crate::alpha::spark as local_fmt;

pub fn label_dual() -> String {
    format!("{local_fmt}")
}
