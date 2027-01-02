use super::{CSharpPathHelper, DelegateArg, HelperDelegate, PathTemplate};

pub(super) fn resolve_local_delegates(helpers: &mut [CSharpPathHelper]) {
    for _ in 0..6 {
        let mut changed = false;
        let snapshot: Vec<CSharpPathHelper> = helpers.to_vec();
        for helper in helpers.iter_mut() {
            if helper.template.is_some() {
                continue;
            }
            if let Some((resolved, reader)) = helper.delegate.as_ref().and_then(|d| {
                resolve_delegate(d, &|call| {
                    snapshot
                        .iter()
                        .filter(|candidate| {
                            candidate.name == call.name
                                && candidate.template.is_some()
                                && call
                                    .receiver
                                    .as_ref()
                                    .is_none_or(|r| candidate.owner.as_ref() == Some(r))
                        })
                        .collect()
                })
            }) {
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

pub(crate) fn resolve_delegate<'a>(
    delegate: &HelperDelegate,
    lookup: &impl Fn(&HelperDelegate) -> Vec<&'a CSharpPathHelper>,
) -> Option<(PathTemplate, bool)> {
    lookup(delegate)
        .into_iter()
        .find_map(|helper| helper.apply(delegate, lookup))
}

impl CSharpPathHelper {
    pub(crate) fn apply<'a>(
        &self,
        delegate: &HelperDelegate,
        lookup: &impl Fn(&HelperDelegate) -> Vec<&'a CSharpPathHelper>,
    ) -> Option<(PathTemplate, bool)> {
        let template = self.template.as_ref()?;
        let mut reader = self.is_reader;
        let args = delegate.args.iter().map(|(label, arg)| {
            let value = match arg {
                Some(DelegateArg::Template(t)) => Some(t.clone()),
                Some(DelegateArg::Call(call)) => resolve_delegate(call, lookup).map(|(t, r)| {
                    reader |= r;
                    t
                }),
                None => None,
            };
            (label.as_deref(), value)
        });
        let bound = super::parameters::bind(&self.params, args)?;
        Some((template.compose(&bound)?, reader))
    }
}
