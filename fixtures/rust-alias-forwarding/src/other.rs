use crate::owners::Container;

impl Container<String> {
    pub fn check() {}
}
impl Container<Vec<String>> {
    pub fn check() {}
}
impl Container<u8, String> {
    pub fn check() {}
}
impl Container<String, String> {
    pub fn check() {}
}
impl Container<&String> {
    pub fn check() {}
}
impl Container<[String; 2]> {
    pub fn check() {}
}
