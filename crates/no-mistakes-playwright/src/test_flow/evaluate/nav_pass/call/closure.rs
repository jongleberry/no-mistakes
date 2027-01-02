use super::super::expr::{
    carries_fixture, check_unknown_args, is_awaited_callback_call, pending_call_result,
};
use super::super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::closure::CallbackClosure;
use crate::test_flow::evaluate::handles::INLINE_CALLBACK;
use crate::test_flow::evaluate::helpers::ExpandedArgs;
use std::rc::Rc;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_closure_call(
        &mut self,
        frame: &NavFrame<'a>,
        closure: Rc<CallbackClosure<'a, NavValue<'a>>>,
        expanded: ExpandedArgs<'_, NavValue<'a>>,
        awaited: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        if frame.depth != 0 {
            if !awaited {
                return Err(INLINE_CALLBACK);
            }
            return self.call_closure(frame, closure, expanded, line);
        }
        if expanded.evaluated.iter().any(carries_fixture) {
            return self.call_closure(frame, closure, expanded, line);
        }
        check_unknown_args(&expanded.evaluated)?;
        let marker = NavValue::Callback(closure.kind);
        if awaited && is_awaited_callback_call(&marker, &expanded.evaluated) {
            return Err(INLINE_CALLBACK);
        }
        Ok((
            pending_call_result(&marker, &expanded.evaluated, false)?,
            NavCount::Exact(0),
        ))
    }
}
