pub trait Custom {
    fn new(&self);
}

impl Custom for Vec<u8> {
    fn new(&self) {
        crate::forbidden::forbidden();
    }
}

pub struct Local;

use std::default::Default as First;
use First as Second;

impl Second for Local {
    fn default() -> Self {
        crate::forbidden::forbidden();
        Self
    }
}

use std::string::String as Text;
use Text as Imported;
type Output = Imported;

impl From<Local> for Output {
    fn from(_: Local) -> Self {
        crate::forbidden::forbidden();
        String::new()
    }
}
