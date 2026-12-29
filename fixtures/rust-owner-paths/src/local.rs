pub struct Reader;
pub struct Builder;
impl Reader {
    pub fn read(&self) {}
    pub fn open() {}
    pub fn parse(&self) {}
}
impl Builder {
    pub fn read(&self) {}
    pub fn open() {}
}
pub fn parse() {}
pub trait Print {
    fn emit(&self);
    type Output;
}
pub fn emit() {}
pub type Output = ();
