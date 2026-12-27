pub struct Row;

impl Row {
    pub fn measure(&self) {}
}

include!(concat!(env!("PARTS"), "/reader.rs"));
