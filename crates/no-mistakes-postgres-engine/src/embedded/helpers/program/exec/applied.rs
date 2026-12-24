//! What a callee that was run did, seen from its caller.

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
        Ret::TextObj(text) => Val::Obj(Obj {
            props: vec![(
                "text".to_string(),
                Val::Str(Text {
                    value: text.sql.clone(),
                    prov: Some(text),
                }),
            )],
            open: true,
        }),
        Ret::Param(index) => values.get(index)?.clone(),
    };
    Some((path, value))
}
