use super::{
    helpers::{ExpandedArgs, HelperValue, OPAQUE_SPREAD},
    Effects, Frame, Modules, Runtime,
};
use crate::test_flow::{CallbackKind, NavigationCall, Value};

const PAGE: &str = "could not establish one page for the configured navigation helper";

impl NavigationCall {
    pub(super) fn receiver(&self) -> &Value {
        match &self.callee {
            Value::Member(owner, _) => owner,
            _ => &Value::Other,
        }
    }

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
        page.ok_or(PAGE)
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
        let receiver = self.value(call.receiver(), line, modules, effects)?;
        let args = self.expand_args(&call.args, call.awaited, line, modules, effects)?;
        let page = call
            .page(&receiver, &args, |value| match value {
                Runtime::Page(id) => Some(*id),
                _ => None,
            })
            .inspect_err(|_| effects.note_call(Some(&call.name)))?;
        // A declaration is a fallback. Commit source effects only if the
        // whole helper succeeds, including any calls that receive its page.
        if matches!(call.callee, Value::Import(_)) {
            let mut trial = effects.clone();
            let result = self.call_function(&call.callee, args.clone(), line, modules, &mut trial);
            effects.object_expansions = trial.object_expansions;
            if let Ok(value) = result {
                *effects = trial;
                return Ok(value);
            }
        }
        args.escape_records();
        let line = line.ok_or("the navigation location is unavailable")?;
        effects.declared_navigation(page, line, &call.name);
        Ok(Runtime::OpaqueFixture)
    }
}
