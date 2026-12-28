//! What a callee that was run did, seen from its caller.

use super::ops::SPREAD;
use super::val::{Obj, Path, Text, Val};
use super::{Outcome, Ret};

/// Records the call at `mark` as the origin of the text it contributed.
pub(super) fn noted(mut outcome: Outcome, mark: u32) -> Outcome {
    let suffixes = outcome.suffixes.iter_mut();
    let suffixes = suffixes.filter_map(|(_, suffix)| suffix.as_mut());
    let returned = match &mut outcome.ret {
        Ret::Sql(text) | Ret::Str(_, Some(text)) => Some(text),
        _ => None,
    };
    for text in suffixes.chain(returned) {
        text.invocations.record(text.sql.len(), mark);
    }
    outcome
}

pub(super) fn apply(mut path: Path, values: &[Val], outcome: Outcome) -> Option<(Path, Val)> {
    path.append_suffixes(values, outcome.suffixes);
    let value = match outcome.ret {
        Ret::Void => Val::Undef,
        Ret::Str(value, prov) => Val::Str(Text { value, prov }),
        Ret::Sql(text) => path.new_builder(text, None),
        Ret::Held(params) => path.returned_holder(values, &params),
        Ret::TextObj(text, held) => {
            let holder = held.map(|params| path.returned_holder(values, &params));
            let mut props: Vec<_> = holder
                .map(|value| (SPREAD.into(), value))
                .into_iter()
                .collect();
            let value = text.sql.clone();
            let prov = Some(text);
            props.push(("text".into(), Val::Str(Text { value, prov })));
            Val::Obj(Obj {
                props: props.into(),
                open: true,
            })
        }
        Ret::Param(index) => values.get(index)?.clone(),
    };
    Some((path, value))
}
