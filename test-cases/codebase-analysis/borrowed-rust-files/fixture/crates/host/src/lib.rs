pub mod helper;
mod loading;

macro_rules! shared {
    () => {
        include!("../../kit/src/shared.rs");
    };
}
shared!();

macro_rules! load {
    ($path:literal) => {
        include!($path);
    };
}
load!("../../kit/src/passed.rs");

macro_rules! forward {
    ($path:literal) => {
        load!($path);
    };
}
forward!("../../kit/src/forwarded.rs");

macro_rules! fixed {
    () => {
        load!("../../kit/src/fixed.rs");
    };
}
fixed!();

macro_rules! joined {
    ($name:ident) => {
        include!(concat!("../../kit/src/", stringify!($name), ".rs"));
    };
}
joined!(joined);

macro_rules! below_manifest {
    () => {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../kit/src/manifest.rs"));
    };
}
below_manifest!();

macro_rules! again {
    () => {};
    ($($rest:tt)+) => {
        again!();
        include!("../../kit/src/again.rs");
    };
}
again!(once);

macro_rules! named {
    ($name:ident) => {
        #[path = "../../kit/src/named.rs"]
        mod $name;
    };
}
named!(renamed);

macro_rules! grouped {
    () => {
        mod group {
            #[path = "../../../kit/src/grouped.rs"]
            mod grouped;
        }
    };
}
grouped!();

cfg_if::cfg_if! {
    if #[cfg(unix)] {
        #[path = "../../kit/src/chosen.rs"]
        mod chosen;
    } else {
        include!("../../kit/src/chosen_include.rs");
    }
}
