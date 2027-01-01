use super::{
    helpers::{ExpandedArgs, HelperValue, OPAQUE_SPREAD},
    Effects, Runtime,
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
        if page.is_none() && receiver.carries() {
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
        page.ok_or(PAGE)
    }
}

impl Effects {
    pub(super) fn try_navigation<'a>(
        &mut self,
        call: &NavigationCall,
        receiver: &Runtime<'a>,
        args: &ExpandedArgs<'_, Runtime<'a>>,
        line: Option<u32>,
        dispatch: impl FnOnce(&mut Self) -> Result<Runtime<'a>, &'static str>,
    ) -> Result<Runtime<'a>, &'static str> {
        let before = self.navigations;
        let outer = self.call.take();
        let result = dispatch(self);
        self.call = outer;
        if let Ok(value) = result {
            return Ok(value);
        }
        self.cross_file = true;
        let page = call
            .page(receiver, args, |value| match value {
                Runtime::Page(id) => Some(*id),
                _ => None,
            })
            .inspect_err(|_| self.note_call(Some(&call.name)))?;
        args.escape_records();
        let line = line.ok_or("the navigation location is unavailable")?;
        self.declared_navigation(page, line, &call.name, before == self.navigations);
        Ok(Runtime::OpaqueFixture)
    }
}
