use crate::parser::{Parser, Reader};
pub fn run() {
    let p = Parser;
    p.parse();
    crate::parse();
    Reader::open();
    Parser::open();
    crate::parser::unique();
}
pub struct Screen;
impl crate::parser::Printer for Screen {
    fn emit(&self) {}
    fn flush(&self) {}
}
pub fn indirect(value: impl std::ops::Deref<Target = Parser>) {
    value.read();
}
pub fn known(value: Reader) {
    value.read();
}
