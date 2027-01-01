use super::{
    check_unknown_args, page_event, pending_call_result, NavCount, NavFrame, NavPass, NavValue,
    PageEvent, UNTRACKED,
};

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_page_call(
        &mut self,
        frame: &NavFrame<'a>,
        (page, method): (u32, &str),
        args: &[NavValue<'a>],
        awaited: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let zero = NavCount::Exact(0);
        match method {
            "goto" | "reload" => {
                if !awaited {
                    return Err("could not establish when the navigation promise completes");
                }
                if method == "goto" && !self.policy.disallowed_navigation_targets.is_empty() {
                    self.check_goto_target(args.first(), line, frame.helper.as_ref());
                }
                Ok((NavValue::Other, NavCount::Exact(1)))
            }
            "context" => Ok((NavValue::Context, zero)),
            "mainFrame" => Err("could not analyze navigation or actions through a main frame"),
            "waitForURL" if awaited => Ok((NavValue::Other, zero)),
            "waitForEvent" => match args.first() {
                Some(NavValue::Text(ev)) if ev.as_ref() == "popup" && awaited => {
                    Ok((self.new_page(), zero))
                }
                Some(NavValue::Text(ev)) if ev.as_ref() == "popup" => {
                    Err("could not establish when the popup promise completes")
                }
                Some(NavValue::Text(ev)) => match (page_event(ev), frame.helper.is_some()) {
                    (PageEvent::SamePage, true) => Ok((NavValue::Page(page), zero)),
                    (PageEvent::Frame, true) => Err(UNTRACKED),
                    _ => Ok((NavValue::Other, zero)),
                },
                _ => Ok((NavValue::UnknownEvent, zero)),
            },
            _ => {
                check_unknown_args(args).inspect_err(|_| self.note_call(Some(&method.into())))?;
                Ok((pending_call_result(&NavValue::Other, args, awaited)?, zero))
            }
        }
    }
}
