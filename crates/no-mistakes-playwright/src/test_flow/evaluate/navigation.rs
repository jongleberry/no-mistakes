use super::{
    helpers::{ExpandedArgs, HelperValue, OPAQUE_SPREAD},
    Effects, Frame, Modules, Runtime,
};
use crate::test_flow::{CallbackKind, NavigationCall};

const PAGE: &str = "could not establish one page for the configured navigation helper";

impl NavigationCall {
    pub(super) fn page<T: HelperValue>(
        &self,
        receiver: &T,
        args: &ExpandedArgs<'_, T>,
        page_id: impl Fn(&T) -> Option<u32>,
    ) -> Result<u32, &'static str> {
        if !self.awaited {
            return Err("could not establish when the navigation promise completes");
        }
        if args.opaque_spread {
            return Err(OPAQUE_SPREAD);
        }
        let mut page = page_id(receiver);
        if page.is_none() && (self.page_receiver || receiver.carries()) {
            return Err(PAGE);
        }
        for arg in &args.evaluated {
            if let Some(id) = page_id(arg) {
                if page.replace(id).is_some() {
                    return Err(PAGE);
                }
            } else if arg.carries()
                || arg.is_opaque_fixture()
                || arg.is_unknown_event()
                || arg.callback_kind() != CallbackKind::Safe
            {
                return Err(
                    "could not exclude Playwright operations in navigation helper arguments",
                );
            }
        }
        let page = page.ok_or(PAGE)?;
        // The declaration covers navigation only. The helper can mutate options.
        for record in args.evaluated.iter().filter_map(HelperValue::as_record) {
            record.escape();
        }
        Ok(page)
    }
}

impl<'a> Frame<'a> {
    pub(super) fn navigation(
        &self,
        call: &NavigationCall,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        effects.cross_file = true;
        let receiver = self.value(&call.receiver, line, modules, effects)?;
        let args = self.expand_args(&call.args, call.awaited, line, modules, effects)?;
        let page = call
            .page(&receiver, &args, |value| match value {
                Runtime::Page(id) => Some(*id),
                _ => None,
            })
            .inspect_err(|_| effects.note_call(Some(&call.name)))?;
        effects.note_navigation(
            page,
            line.ok_or("the navigation location is unavailable")?,
            Some(&call.name),
        );
        Ok(Runtime::Other)
    }
}
