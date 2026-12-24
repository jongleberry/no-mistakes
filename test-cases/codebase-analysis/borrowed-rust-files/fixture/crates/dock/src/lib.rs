pub mod helper;

#[cfg_attr(unix, path = "../../kit/src")]
pub mod parts {
    pub mod moved;
}

#[cfg_attr(true, path = "../../kit/src/always.rs")]
mod always;

pub fn dock() {
    #[path = "../../kit/src/from_block.rs"]
    mod from_block;
    from_block::from_block();
}

#[path = "../../kit/src/both.rs"]
mod both;
