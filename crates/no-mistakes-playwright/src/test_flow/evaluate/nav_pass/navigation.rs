use super::{NavCount, NavPass, NavValue};
use crate::playwright_urls::callee::{
    destination_slot, is_candidate_url, search_targets, Destination,
};
use crate::test_flow::evaluate::policy::TemplateSegment;
use crate::test_flow::NavigationCall;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn try_navigation(
        &mut self,
        call: &NavigationCall,
        receiver: &NavValue<'a>,
        args: &crate::test_flow::evaluate::helpers::ExpandedArgs<'_, NavValue<'a>>,
        line: u32,
        dispatch: impl FnOnce(&mut Self) -> Result<(NavValue<'a>, NavCount), &'static str>,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let outer = self.call.take();
        let outer_progress =
            std::mem::replace(&mut self.progress, super::counts::Progress::empty());
        let result = dispatch(self);
        let count = std::mem::replace(&mut self.progress, outer_progress).maximum;
        self.call = outer;
        if let Ok(answer) = result {
            return Ok(answer);
        }
        call.page(receiver, args, |value| match value {
            NavValue::Page(id) => Some(*id),
            _ => None,
        })
        .inspect_err(|_| self.note_call(Some(&call.name)))?;
        // A completed prefix establishes a lower bound. A limit above
        // that bound still needs the part of the helper we could not read.
        if count != NavCount::Exact(0)
            && self
                .policy
                .max_navigations_per_test
                .is_some_and(|limit| !count.exceeds(limit))
        {
            self.incomplete.get_or_insert((
                line,
                "could not establish the full navigation count after a partial helper",
                Some(call.name.clone()),
            ));
        }
        args.escape_records();
        self.helpers.insert(call.name.clone());
        if count == NavCount::Exact(0) && !self.policy.disallowed_navigation_targets.is_empty() {
            self.check_goto_target(
                target(&args.evaluated, call.destination),
                line,
                Some(&call.name),
            );
        }
        Ok((NavValue::OpaqueFixture, count.max(NavCount::Exact(1))))
    }
}

fn target<'v, 'a>(args: &'v [NavValue<'a>], index: Option<usize>) -> Option<&'v NavValue<'a>> {
    let page_first = matches!(args.first(), Some(NavValue::Page(_)));
    match destination_slot(index, page_first, args.len()) {
        Destination::Slot(i) => args.get(i),
        Destination::Missing => None,
        Destination::Search(start) => {
            // An unreadable earlier candidate may be a label or the URL.
            // Only apply target patterns when the selected slot is certain.
            let mut target = None;
            let mut ambiguous = false;
            search_targets(
                args[start..].iter().map(std::iter::once),
                candidate,
                |arg| {
                    ambiguous |= target.replace(arg).is_some() || candidate(arg).is_none();
                },
            );
            if ambiguous {
                None
            } else {
                target
            }
        }
    }
}

fn candidate(arg: &NavValue<'_>) -> Option<bool> {
    match arg {
        NavValue::Text(text) => Some(is_candidate_url(text)),
        NavValue::Template(parts) => match parts.first() {
            Some(TemplateSegment::Known(text)) if is_candidate_url(text) => Some(true),
            _ => None,
        },
        NavValue::Other => None,
        _ => Some(false),
    }
}
