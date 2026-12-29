use crate::parser::{parse, Parser};
use crate::barrel::run;

pub fn local() {
    parse();
    let parse = 1;
    let _ = parse;
    let run = 2;
    let _ = run;
}
pub fn param(parse: usize) {
    let _ = parse;
}
pub fn patterns() {
    let _ = |parse: u8| parse;
    match Some(1) {
        Some(parse) => { let _ = parse; }
        None => {}
    }
    if let Some(parse) = Some(1) {
        let _ = parse;
    }
    for parse in [1] {
        let _ = parse;
    }
    parse();
    run();
}
pub fn generic<Parser: Read>(x: Parser) {
    x.read();
    Parser::read(&x);
}
pub trait Read { fn read(&self); }
pub fn constant<const parse: usize>() -> usize {
    parse
}
pub fn nested() {
    fn parse() {}
    parse();
}
pub fn foreign() {
    use crate::other::parse;
    parse();
}
pub fn renamed() {
    use crate::parser::parse as launch;
    launch();
}
pub fn glob() {
    use crate::other::*;
    parse();
}
pub fn both(known: Parser, make: fn() -> Parser) {
    known.read(); make().read();
    make().read(); known.read();
    make().read();
}
pub trait Parse { fn parse(&self); }
pub fn qualified<Parser: Parse>(input: &Parser) {
    Parser::parse(input);
}
pub trait Forward { fn forward(&self); }
impl<Parser: Parse> Forward for Parser {
    fn forward(&self) {
        Self::parse(self);
    }
}
