pub struct Item(&'static str);

impl Item {
    pub fn new(name: &'static str) -> Self {
        Self(name)
    }
}
