//! Structural cache keys. Two equal arguments need the same hash even if only
//! one shares its children. Memoize subtree hashes and pairs during comparison.

use super::dag::{Container, Memo, Pairs};
use super::SiteArg;
use std::hash::{DefaultHasher, Hash, Hasher};

impl Hash for SiteArg {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.digest(&mut Memo::default()).hash(state);
    }
}

impl SiteArg {
    fn digest(&self, seen: &mut Memo<u64>) -> u64 {
        self.memo(seen, |seen| {
            let mut state = DefaultHasher::new();
            std::mem::discriminant(self).hash(&mut state);
            match self {
                Self::Object(props) | Self::OpenObject(props) => {
                    for (key, value) in props.iter() {
                        key.hash(&mut state);
                        value.digest(seen).hash(&mut state);
                    }
                }
                Self::AfterRead(read) => {
                    read.0.hash(&mut state);
                    read.1.digest(seen).hash(&mut state);
                }
                Self::ImportedCall(call) => {
                    call.0.hash(&mut state);
                    for item in &call.1 {
                        item.digest(seen).hash(&mut state);
                    }
                }
                Self::Choice(items) | Self::Array(items) => {
                    for item in items.iter() {
                        item.digest(seen).hash(&mut state);
                    }
                }
                Self::Bool(value) => value.hash(&mut state),
                Self::Literal(value) => value.hash(&mut state),
                Self::Fragment(value) => value.hash(&mut state),
                Self::CallResults(names) => names.hash(&mut state),
                Self::WrittenImports(names) => names.hash(&mut state),
                Self::Imported(value) => value.hash(&mut state),
                Self::Null
                | Self::Undefined
                | Self::Spread
                | Self::ProvenScalar
                | Self::Scalar
                | Self::Plain
                | Self::Builder
                | Self::Hidden => {}
            }
            state.finish()
        })
    }

    pub(in crate::embedded) fn same(&self, other: &Self, seen: &mut Pairs<bool>) -> bool {
        self.pair(
            other,
            seen,
            || true,
            |seen| match (self, other) {
                (Self::Object(a), Self::Object(b)) | (Self::OpenObject(a), Self::OpenObject(b)) => {
                    a.len() == b.len()
                        && a.iter()
                            .zip(b.iter())
                            .all(|((key, left), (other_key, right))| {
                                key == other_key && left.same(right, seen)
                            })
                }
                (Self::AfterRead(a), Self::AfterRead(b)) => a.0 == b.0 && a.1.same(&b.1, seen),
                (Self::ImportedCall(a), Self::ImportedCall(b)) => {
                    a.0 == b.0
                        && a.1.len() == b.1.len()
                        && a.1.iter().zip(&b.1).all(|(x, y)| x.same(y, seen))
                }
                (Self::Choice(a), Self::Choice(b)) | (Self::Array(a), Self::Array(b)) => {
                    a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.same(y, seen))
                }
                (Self::Bool(a), Self::Bool(b)) => a == b,
                (Self::Literal(a), Self::Literal(b)) => a == b,
                (Self::Fragment(a), Self::Fragment(b)) => a == b,
                (Self::CallResults(a), Self::CallResults(b)) => a == b,
                (Self::WrittenImports(a), Self::WrittenImports(b)) => a == b,
                (Self::Imported(a), Self::Imported(b)) => a == b,
                (Self::Null, Self::Null)
                | (Self::Undefined, Self::Undefined)
                | (Self::Spread, Self::Spread)
                | (Self::ProvenScalar, Self::ProvenScalar)
                | (Self::Scalar, Self::Scalar)
                | (Self::Plain, Self::Plain)
                | (Self::Builder, Self::Builder)
                | (Self::Hidden, Self::Hidden) => true,
                _ => false,
            },
        )
    }
}

impl PartialEq for SiteArg {
    fn eq(&self, other: &Self) -> bool {
        self.same(other, &mut Pairs::default())
    }
}
