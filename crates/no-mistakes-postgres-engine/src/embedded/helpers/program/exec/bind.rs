//! Binding one call's arguments to a helper's parameters.

use super::super::{silent, Expr, Field, Program};
use super::ops::member;
use super::val::{empty_sql, Obj, Path, Text, Val};
use super::Machine;
use crate::embedded::helpers::dag::{Container, Memo};
use crate::embedded::helpers::SiteArg;

/// Every name the parameters bind.
pub(super) fn names(program: &Program) -> Vec<String> {
    let mut names = Vec::with_capacity(program.params.len());
    for param in &program.params {
        match &param.fields {
            Some(fields) => names.extend(fields.iter().map(|field| field.name.clone())),
            None => names.push(param.name.clone()),
        }
    }
    names
}

impl Machine<'_> {
    /// The starting path, and the heap slot of each builder a parameter was
    /// given, itself or in an object.
    pub(super) fn bind_arguments(
        &mut self,
        program: &Program,
        args: &[SiteArg],
    ) -> Option<(Path, Vec<(usize, usize)>)> {
        let mut path = Path::new();
        let mut builders = Vec::new();
        for (index, param) in program.params.iter().enumerate() {
            let value = match args.get(index) {
                Some(SiteArg::Builder) => {
                    if !param.builder {
                        return None;
                    }
                    builders.push((index, path.heap.len()));
                    path.new_builder(empty_sql(), Some(index))
                }
                Some(SiteArg::Undefined) | None => {
                    self.default_value(param.default.as_ref(), &mut path)?
                }
                Some(arg) => {
                    let first = path.heap.len();
                    let value = arg_value(arg, &mut path, &mut Memo::default());
                    builders.extend((first..path.heap.len()).map(|slot| (index, slot)));
                    self.skip_default(param.default.as_ref(), &value)?;
                    value
                }
            };
            match &param.fields {
                Some(fields) => self.destructure(fields, &value, &mut path)?,
                None => path.bind(&param.name, proven_data(value, param.scalar, param.array)),
            }
        }
        Some((path, builders))
    }

    /// `None` for a value whose properties are not modelled, including the
    /// `null` or `undefined` that JavaScript refuses to destructure.
    fn destructure(&mut self, fields: &[Field], value: &Val, path: &mut Path) -> Option<()> {
        match value {
            Val::Obj(_) | Val::Unknown | Val::Plain | Val::Hidden(_) => {}
            Val::Str(_) | Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef | Val::Scalar => {
                return None
            }
            Val::Free | Val::Arr(_) | Val::Sql(_) | Val::ScalarArray => return None,
        }
        for field in fields {
            let value = member(value, &field.key)?;
            self.skip_default(field.default.as_ref(), &value)?;
            let value = match value {
                Val::Undef => self.default_value(field.default.as_ref(), path)?,
                value if field.builder && value.is_unknown() => Val::Free,
                value => proven_data(value, field.scalar, field.array),
            };
            path.bind(&field.name, value);
        }
        Some(())
    }

    /// A value that is not known may be `undefined`, and then its default runs.
    /// `None` when a strict run cannot leave out what that default does.
    fn skip_default(&self, default: Option<&Expr>, value: &Val) -> Option<()> {
        let runs = self.strict && value.is_unknown();
        (!runs || default.is_none_or(silent::expr)).then_some(())
    }

    fn default_value(&mut self, default: Option<&Expr>, path: &mut Path) -> Option<Val> {
        let Some(default) = default else {
            return Some(Val::Undef);
        };
        let mut results = self.eval(default, path.clone())?;
        let (next, value) = results.pop().filter(|_| results.is_empty())?;
        *path = next;
        Some(value)
    }
}

fn proven_data(value: Val, scalar: bool, array: bool) -> Val {
    if !matches!(value, Val::Unknown | Val::Plain) {
        return value;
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

fn arg_value(arg: &SiteArg, path: &mut Path, seen: &mut Memo<Val>) -> Val {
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

#[cfg(test)]
#[path = "bind_tests.rs"]
mod tests;
