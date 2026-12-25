pub mod helper;

macro_rules! picks {
    ($file:ident, $other:ident) => {
        include!(concat!("../../kit/src/", stringify!($file), ".rs"));
        pub fn $other() {}
    };
}
picks!(alpha, beta);

macro_rules! forwards {
    ($file:ident) => {
        picks!($file, forwarded);
    };
}
forwards!(real);

macro_rules! each {
    ($($name:ident),* $(,)?) => {
        $( include!(concat!("../../kit/src/", stringify!($name), ".rs")); )*
    };
}
each!(one, two,);

macro_rules! pair {
    ($folder:ident / $name:ident) => {
        include!(concat!("../../kit/src/", stringify!($folder), "/", stringify!($name), ".rs"));
    };
}
pair!(group / pair);

macro_rules! ruled {
    (@take $name:ident) => {
        include!(concat!("../../kit/src/", stringify!($name), ".rs"));
    };
    ($name:ident) => {
        ruled!(@take $name);
    };
}
ruled!(ruled);

macro_rules! load {
    ($path:literal) => {
        include!($path);
    };
    ($path:expr) => {
        include!($path);
    };
}
load!("../../kit/src/by_literal.rs");
load!(concat!("../../kit/src/", "computed.rs"));
