//! An exported SQL constant or a value that may contain a fragment.
//!
//! Importers use the fragment flag even when no text can be recovered.
//! Binding such a value as a scalar could hide a lock.

use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

#[derive(Clone, PartialEq, Eq)]
pub struct ExportedConstant {
    /// Static default export read to verify against a namespace in the importing pass.
    #[doc(hidden)]
    pub member_read: Option<Box<(String, String)>>,
    #[doc(hidden)]
    pub sql: RecoveredSql,
    /// `sql\`...\`` statement object, not a string literal. A constant that
    /// only holds one, such as an object with a fragment key, sets it too,
    /// with an empty `sql` no importer may splice.
    #[doc(hidden)]
    pub fragment: bool,
    /// A numeric export can fill a scalar hole but cannot be a statement.
    #[doc(hidden)]
    pub numeric: bool,
}
