use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::playwright_urls::callee::{
    destination_slot, is_candidate_url, search_targets, Destination,
};
use crate::test_flow::evaluate::policy::TemplateSegment;
use crate::test_flow::NavigationCall;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn navigation(
        &mut self,
        frame: &NavFrame<'a>,
        call: &NavigationCall,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (receiver, before) = self.eval_value(frame, call.receiver(), line)?;
        let (args, during) = self.expand_args(frame, &call.args, call.awaited, line)?;
        call.page(&receiver, &args, |value| match value {
            NavValue::Page(id) => Some(*id),
            _ => None,
        })
        .inspect_err(|_| self.note_call(Some(&call.name)))?;
        let inputs = before.add(during);
        if matches!(call.callee, crate::test_flow::Value::Import(_)) {
            // Discard partial counts and pattern findings on a failed follow.
            let mut trial = self.clone();
            let result = trial.call_function(frame, &call.callee, args.clone(), line);
            self.object_expansions = trial.object_expansions;
            if let Ok((value, count)) = result {
                *self = trial;
                return Ok((value, inputs.add(count)));
            }
        }
        args.escape_records();
        self.helpers.insert(call.name.clone());
        if !self.policy.disallowed_navigation_targets.is_empty() {
            self.check_goto_target(
                target(&args.evaluated, call.destination),
                line,
                Some(&call.name),
            );
        }
        Ok((NavValue::OpaqueFixture, inputs.add(NavCount::Exact(1))))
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
