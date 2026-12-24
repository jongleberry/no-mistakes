pub mod helper;

macro_rules! embeds {
    () => {
        assets::embed!("../../kit/src/embedded.rs");
    };
}
embeds!();

macro_rules! hands {
    ($path:literal) => {
        assets::embed!($path);
    };
}
hands!("../../kit/src/handed.rs");
