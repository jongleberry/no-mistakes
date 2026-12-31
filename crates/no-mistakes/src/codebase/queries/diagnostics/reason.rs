//! Why a file leaves a reverse query incomplete. The set is closed and matches
//! `QueryIncompleteReason` in `packages/no-mistakes/query-types.d.ts`.

use serde::{Serialize, Serializer};
use std::fmt;

macro_rules! reasons {
    ($($variant:ident => $name:literal,)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum Reason {
            $($variant,)+
        }

        impl Reason {
            #[cfg(test)]
            pub(crate) const ALL: &'static [Self] = &[$(Self::$variant,)+];

            pub(crate) fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)+
                }
            }
        }
    };
}

reasons! {
    OperationalError => "operational-error",
    ParseError => "parse-error",
    ComponentResourceGap => "component-resource-gap",
    MissingFacts => "missing-facts",
    MissingSymbols => "missing-symbols",
    ComputedCreatedRequire => "computed-created-require",
    JsdocImport => "jsdoc-import",
    IncompleteCjsExports => "incomplete-cjs-exports",
    UnknownTypesVersion => "unknown-types-version",
    ComputedImport => "computed-import",
    UnreadInclude => "unread-include",
    UnresolvedGlob => "unresolved-glob",
    UnprovenPythonReceiver => "unproven-python-receiver",
    AutoImportDeclaration => "auto-import-declaration",
    BuildOutputImportsSkipped => "build-output-imports-skipped",
    // Only the named-file queries (`stringLiterals`, `staticCallProperties`),
    // which publish their own unions.
    UnsupportedFile => "unsupported-file",
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

impl Serialize for Reason {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
