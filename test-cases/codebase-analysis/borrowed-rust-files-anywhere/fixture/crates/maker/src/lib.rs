#[macro_export]
macro_rules! opens {
    () => {
        include!(concat!(env!("PARTS"), "/spread.rs"));
    };
}
