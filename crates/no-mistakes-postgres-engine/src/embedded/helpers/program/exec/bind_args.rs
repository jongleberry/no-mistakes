//! Abstract call-site arguments turned into execution values.

use super::super::ScalarType;
use super::val::{Obj, Path, Text, Val};
use crate::embedded::helpers::dag::{Container, Memo};
use crate::embedded::helpers::SiteArg;

pub(super) fn proven_data(
    value: Val,
    scalar: bool,
    array: bool,
    kind: Option<ScalarType>,
    scalar_input: bool,
) -> Val {
    if !matches!(value, Val::Unknown | Val::Scalar | Val::Plain) {
        return value;
    }
    if let Some(kind) = kind.filter(|_| scalar || scalar_input) {
        return Val::Typed(kind);
    }
    if scalar {
        return Val::Scalar;
    }
    if array {
        // One proven scalar element stands for every element the annotation
        // proves: the array can never be or hold SQL, but it stays a
        // container a helper reads or passes on.
        return Val::ScalarArray;
    }
    value
}

/// The call-site proof that the value is not a builder, before the callee's
/// own scalar type says what primitive it is.
pub(super) fn scalar_input(arg: &SiteArg) -> bool {
    match arg {
        SiteArg::Literal(_)
        | SiteArg::Bool(_)
        | SiteArg::Null
        | SiteArg::Undefined
        | SiteArg::Scalar
        | SiteArg::ProvenScalar
        | SiteArg::Plain => true,
        SiteArg::Choice(items) | SiteArg::Array(items) => items.iter().all(scalar_input),
        _ => false,
    }
}

/// An argument that may be given to a statement call which is not run. A builder
/// in one, as in an object with unknown properties, is then lost unless the
/// helper is silent.
pub(super) fn primitive(arg: &SiteArg) -> bool {
    fn check(arg: &SiteArg, seen: &mut Memo<bool>) -> bool {
        arg.memo(seen, |seen| match arg {
            SiteArg::Choice(items) | SiteArg::Array(items) => {
                items.iter().all(|item| check(item, seen))
            }
            SiteArg::Spread
            | SiteArg::AfterRead(_)
            | SiteArg::CallResults(_)
            | SiteArg::WrittenImports(_)
            | SiteArg::ImportedCall(_)
            | SiteArg::Object(_)
            | SiteArg::Builder
            | SiteArg::Fragment(_) => false,
            _ => true,
        })
    }
    check(arg, &mut Memo::default())
}

pub(super) fn arg_value(arg: &SiteArg, path: &mut Path, seen: &mut Memo<Val>) -> Val {
    arg.memo(seen, |seen| {
        let mut object = |props: &[(String, SiteArg)], open| {
            Val::Obj(Obj {
                props: props
                    .iter()
                    .map(|(key, value)| (key.clone(), arg_value(value, path, seen)))
                    .collect::<Vec<_>>()
                    .into(),
                open,
            })
        };
        match arg {
            SiteArg::Literal(literal) => Val::Str(Text {
                value: literal.text.clone(),
                prov: None,
            }),
            SiteArg::Bool(value) => Val::Bool(*value),
            SiteArg::Null => Val::Null,
            SiteArg::Undefined => Val::Undef,
            SiteArg::Object(props) => object(props, false),
            SiteArg::OpenObject(props) => object(props, true),
            SiteArg::Array(items) => Val::Arr(
                items
                    .iter()
                    .map(|item| arg_value(item, path, seen))
                    .collect(),
            ),
            SiteArg::Fragment(fragment) => path.lend((*fragment.0).clone()),
            SiteArg::Choice(_)
            | SiteArg::Spread
            | SiteArg::AfterRead(_)
            | SiteArg::CallResults(_)
            | SiteArg::WrittenImports(_)
            | SiteArg::ImportedCall(_)
            | SiteArg::Hidden => Val::Hidden(vec![path.hidden_slot()]),
            SiteArg::ProvenScalar => Val::Scalar,
            SiteArg::Plain => Val::Plain,
            SiteArg::Scalar | SiteArg::Imported(_) | SiteArg::Builder => Val::Unknown,
        }
    })
}
