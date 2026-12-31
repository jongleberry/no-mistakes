macro_rules! expose { ($item:item) => { $item }; }
expose! { pub mod count; }
pub mod other;
expose! { pub mod renamed; }
