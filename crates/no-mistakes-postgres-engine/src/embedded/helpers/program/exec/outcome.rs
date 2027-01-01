//! What a finished path tells the caller of its helper.

use super::alias::{builders_in, may_hold_sql};
use super::val::{Obj, Path, Val};
use super::{Machine, Outcome, Ret};
use crate::embedded::helpers::dag::{Container, Memo};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;

/// The parameter that brought each builder a helper was given, and its slot.
type Given = [(usize, usize)];

impl Machine<'_> {
    /// The caller-visible result of a finished path.
    pub(super) fn outcome(&self, path: Path, given: &Given) -> Option<Outcome> {
        let ret = match &path.returned {
            Some(value) if returns_lent(value, &path, &mut Memo::default()) => return None,
            Some(value) => self.ret(value, &path, given),
            None => Ret::Void,
        };
        let suffixes = path.suffixes(given);
        Some(Outcome { ret, suffixes })
    }

    fn ret(&self, value: &Val, path: &Path, given: &Given) -> Ret {
        let holds = |value: &Val| self.held(value, given).map_or(Ret::Void, Ret::Held);
        match value {
            Val::Sql(id) => match path.heap[*id].param {
                Some(param) => Ret::Param(param),
                None => Ret::Sql(path.heap[*id].text.clone()),
            },
            Val::Str(text) => Ret::Str(text.value.clone(), text.prov.clone()),
            Val::Obj(object) => match text_of(object, path) {
                Some(text) => {
                    let mut rest = object.clone();
                    std::sync::Arc::make_mut(&mut rest.props).retain(|(key, _)| key != "text");
                    Ret::TextObj(text, self.held(&Val::Obj(rest), given))
                }
                None => holds(value),
            },
            Val::Arr(_) | Val::Hidden(_) => holds(value),
            Val::Bool(_) | Val::Num(_) | Val::Null | Val::Undef | Val::TypeName | Val::Typed(_) => {
                Ret::Void
            }
            Val::ScalarArray => Ret::Void,
            Val::Unknown | Val::Scalar | Val::Plain | Val::Free => Ret::Void,
        }
    }

    /// The parameters whose builders `value` may hold, or `None` when it holds
    /// no SQL at all. A strict run needs none: it never splices an unknown value.
    fn held(&self, value: &Val, given: &Given) -> Option<Vec<usize>> {
        if self.strict || !may_hold_sql(value) {
            return None;
        }
        let mut held = Vec::new();
        builders_in(value, &mut held);
        let mut params: Vec<usize> = given
            .iter()
            .filter(|(_, id)| held.contains(id))
            .map(|(param, _)| *param)
            .collect();
        params.dedup();
        Some(params)
    }
}

/// The proven SQL text of a closed object's `text` property.
fn text_of(object: &Obj, path: &Path) -> Option<RecoveredSql> {
    let mut props = object.props.iter().rev();
    let (_, value) = props.find(|(key, _)| key == "text" && !object.open)?;
    match value {
        Val::Str(text) => text.prov.clone(),
        Val::Sql(id) if path.heap[*id].param.is_none() => Some(path.heap[*id].text.clone()),
        _ => None,
    }
}

/// Whether the result is a builder that someone else may still append to, or one
/// whose text is lost, itself or as the text of an object.
fn returns_lent(value: &Val, path: &Path, seen: &mut Memo<bool>) -> bool {
    value.memo(seen, |seen| match value {
        Val::Sql(id) => {
            let heap = &path.heap[*id];
            heap.lent || heap.lost && heap.param.is_none()
        }
        Val::Obj(object) => {
            let mut props = object.props.iter();
            props.any(|(key, value)| key == "text" && returns_lent(value, path, seen))
        }
        _ => false,
    })
}

impl Path {
    /// What this helper did to the builders it was `given`: the text appended to
    /// one it received itself, and `None` for one whose text is lost.
    fn suffixes(&self, given: &Given) -> Vec<(usize, Option<RecoveredSql>)> {
        let suffix = |(param, id): &(usize, usize)| {
            let heap = &self.heap[*id];
            if heap.lost {
                return Some((*param, None));
            }
            let text = heap.param.is_some().then(|| heap.text.clone())?;
            Some((*param, Some(text)))
        };
        given.iter().filter_map(suffix).collect()
    }
}
