use crate::local::Print as LocalPrint;
use crate::local::{self, Reader as Local};
use crate::other::{self, Reader};

pub fn typed(r: csv::Reader, imported: Reader, actual: Local) {
    r.read();
    imported.read();
    actual.read();
    let value = other::Reader;
    value.read();
    let value = other::Reader {};
    value.read();
    other::Reader {}.read();
    other::Reader::open();
    Reader::open();
    Local::open();
    local::Reader::open();
    other::parse();
    local::parse();
    crate::alias();
    other::alias();
    {
        use crate::local::Reader;
        Reader::open();
        imported.read();
    }
}

impl other::Reader {
    pub fn foreign(&self) {
        self.read();
        Self::open();
    }
}
impl local::Reader {
    pub fn known(&self) {
        self.read();
        Self::open();
    }
}
pub struct Screen;
impl other::Print for Screen {
    fn emit(&self) {}
    type Output = ();
}
impl local::Print for Screen {
    fn emit(&self) {}
    type Output = ();
}
pub type Foreign = <Screen as other::Print>::Output;
pub type Known = <Screen as local::Print>::Output;
pub fn imported_trait(s: &Screen) {
    LocalPrint::emit(s);
    other::Print::emit(s);
    csv::Reader::open();
    let value: Local = local::Reader;
    value.read();
    local::Reader {}.read();
    let value = Local {};
    value.read();
}
