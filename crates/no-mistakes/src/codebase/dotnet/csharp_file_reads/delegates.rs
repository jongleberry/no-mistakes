use super::{CSharpPathHelper, DelegateArg, HelperDelegate, PathTemplate};

pub(super) fn resolve_local_delegates(helpers: &mut [CSharpPathHelper]) {
    for _ in 0..6 {
        let mut changed = false;
        let snapshot: Vec<CSharpPathHelper> = helpers.to_vec();
        for helper in helpers.iter_mut() {
            if helper.template.is_some() {
                continue;
            }
            if let Some((resolved, reader)) = helper
                .delegate
                .as_ref()
                .and_then(|d| resolve_delegate(d, &snapshot))
            {
                helper.template = Some(resolved);
                helper.is_reader |= reader;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

fn resolve_delegate(
    delegate: &HelperDelegate,
    helpers: &[CSharpPathHelper],
) -> Option<(PathTemplate, bool)> {
    let target = helpers.iter().find(|candidate| {
        candidate.name == delegate.name
            && candidate.template.is_some()
            && (delegate.receiver.is_none()
                || candidate.owner.as_deref() == delegate.receiver.as_deref())
    })?;
    let mut resolved_args = Vec::with_capacity(delegate.args.len());
    let mut reader = target.is_reader;
    for arg in &delegate.args {
        let value = match arg {
            Some(DelegateArg::Template(t)) => Some(t.clone()),
            Some(DelegateArg::Call(call)) => resolve_delegate(call, helpers).map(|(t, r)| {
                reader |= r;
                t
            }),
            None => None,
        };
        resolved_args.push(value);
    }
    Some((target.template.as_ref()?.compose(&resolved_args)?, reader))
}
