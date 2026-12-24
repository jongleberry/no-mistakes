pub mod widget;

include!(concat!("../../kit/src/", "joined.rs"));
include!(concat!(env!("SOURCES"), "/named.rs"));
include!(concat!(env!("OUT_DIR"), "/generated.rs"));
