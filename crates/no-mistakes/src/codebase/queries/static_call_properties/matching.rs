//! Which calls a requested callee matches, and what a property of the object
//! argument holds when such a call runs.

use crate::codebase::ts_source::facts::static_calls::{
    CallArgument, Callee, ObjectEntry, PropertyValue, StaticCallFact,
};
use anyhow::{ensure, Result};

/// One `NAME` or `NAME=MODULE` request.
pub(super) struct CalleeSpec {
    pub(super) name: String,
    pub(super) from: Option<String>,
}

impl CalleeSpec {
    pub(super) fn parse(callee: &str) -> Result<Self> {
        let (name, from) = match callee.split_once('=') {
            Some((name, from)) => (name, Some(from)),
            None => (callee, None),
        };
        let identifier = !name.starts_with(|c: char| c.is_ascii_digit())
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$');
        ensure!(
            !name.is_empty() && identifier && from.is_none_or(|from| !from.is_empty()),
            "invalid callee `{callee}`: expected NAME or NAME=MODULE, where NAME is one identifier"
        );
        Ok(Self {
            name: name.to_string(),
            from: from.map(str::to_string),
        })
    }

    /// Whether the call is this callee, as `(proven, direct)` of its best
    /// candidate.
    fn matches(&self, call: &StaticCallFact) -> Option<(bool, bool)> {
        call.candidates
            .iter()
            .filter(|candidate| match (&self.from, &candidate.callee) {
                (None, Callee::Written(written)) => *written == self.name,
                (Some(from), Callee::Imported { module, name }) => {
                    from == module && name.as_ref().is_none_or(|name| *name == self.name)
                }
                _ => false,
            })
            .map(|candidate| {
                let certain = candidate.certain
                    && !matches!(&candidate.callee, Callee::Imported { name: None, .. });
                (certain, !candidate.indirect)
            })
            .max()
    }
}

/// The requested callee this call is reported for, preferring a proven one and
/// then one with a module. The reason is why its arguments cannot be read.
pub(super) fn matched<'s>(
    specs: &'s [CalleeSpec],
    call: &StaticCallFact,
) -> Option<(&'s CalleeSpec, Option<&'static str>)> {
    let (spec, (certain, direct)) = specs
        .iter()
        .filter_map(|spec| Some((spec, spec.matches(call)?)))
        .min_by_key(|(spec, (certain, direct))| (!certain, !direct, spec.from.is_none()))?;
    let reason = if !certain {
        Some("unresolved-callee")
    } else if !direct {
        Some("indirect-call")
    } else {
        None
    };
    Some((spec, reason))
}

/// The value of `property` on the object at `position`, or why it is not known.
pub(super) fn value_of(
    call: &StaticCallFact,
    position: usize,
    property: &str,
) -> Result<String, &'static str> {
    let before = call.arguments.iter().take(position.saturating_add(1));
    // A spread makes every position from it onwards unknown.
    if before
        .into_iter()
        .any(|argument| matches!(argument, CallArgument::Spread))
    {
        return Err("spread-argument");
    }
    match call.arguments.get(position) {
        None => Err("missing-argument"),
        Some(CallArgument::Object(entries)) => own_property(entries, property),
        Some(CallArgument::Imported) => Err("imported-value"),
        Some(CallArgument::Spread | CallArgument::Other) => Err("not-object-literal"),
    }
}

/// Entries apply in order, as when JavaScript builds the object.
fn own_property(entries: &[ObjectEntry], property: &str) -> Result<String, &'static str> {
    let mut defined: Option<&PropertyValue> = None;
    // Why a later entry may have replaced `defined`.
    let mut replaced = None;
    // Why the property may exist although nothing defines it by name.
    let mut hidden = None;
    for entry in entries {
        let unknown = match entry {
            ObjectEntry::Spread => "spread",
            ObjectEntry::Prototype => {
                hidden = hidden.or(Some("prototype"));
                continue;
            }
            ObjectEntry::Property { key: None, .. } => "computed-key",
            ObjectEntry::Property {
                key: Some(key),
                value,
            } => {
                if key == property {
                    // A setter joins an earlier getter instead of replacing it.
                    let joins =
                        *value == PropertyValue::Setter && defined == Some(&PropertyValue::Getter);
                    if !joins {
                        defined = Some(value);
                        replaced = None;
                    }
                }
                continue;
            }
        };
        if defined.is_some() {
            replaced = Some(unknown);
        } else {
            hidden = Some(unknown);
        }
    }
    if let Some(reason) = replaced {
        return Err(reason);
    }
    match defined {
        Some(PropertyValue::Static(value)) => Ok(value.clone()),
        Some(PropertyValue::Imported) => Err("imported-value"),
        Some(PropertyValue::NotStatic) => Err("not-static-string"),
        Some(PropertyValue::Method) => Err("method"),
        Some(PropertyValue::Getter) => Err("getter"),
        Some(PropertyValue::Setter) => Err("setter"),
        None => Err(hidden.unwrap_or("missing-property")),
    }
}
