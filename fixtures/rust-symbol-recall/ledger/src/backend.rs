#[cfg(feature = "archive")]
pub type Storage = crate::archive::Archive;
#[cfg(not(feature = "archive"))]
pub type Storage = crate::record::Record;
