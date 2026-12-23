// The parent imports the type, and the child names it through `super`.
use crate::catalog::Item;

mod lines;

pub struct Cart(pub Vec<Item>);
