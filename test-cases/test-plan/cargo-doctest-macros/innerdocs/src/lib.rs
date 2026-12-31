macro_rules! documented {
    ($($item:item)*) => { $($item)* };
}

documented! {
    pub mod inner {
        #![doc = "```"]
        #![doc = "assert!(true);"]
        #![doc = "```"]
    }
}
