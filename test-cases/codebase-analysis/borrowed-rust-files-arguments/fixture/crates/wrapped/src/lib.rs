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

macro_rules! states {
    ($first:stmt, $path:literal) => {
        assets::embed!($path);
    };
}
states!(let first = 1, "../../kit/src/stated.rs");

macro_rules! relays {
    ($path:literal) => {
        states!(let first = 1, $path);
    };
}
relays!("../../kit/src/relayed.rs");

assets::embed!("./../../kit/src/dotted.rs");

macro_rules! makes {
    ($name:ident) => {
        macro_rules! $name {
            () => {
                include!("../../../kit/src/generated.rs");
            };
        }
    };
}
makes!(made);

mod deep;

macro_rules! hoards {
    () => {};
    ($head:literal $($tail:literal)*) => {
        assets::embed!($head);
        hoards!($($tail)*);
    };
}
hoards!("../../kit/src/hoarded.rs" "../../kit/src/later.rs");
