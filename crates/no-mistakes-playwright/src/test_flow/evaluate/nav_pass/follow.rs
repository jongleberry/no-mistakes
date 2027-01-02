use super::args::returned_value;
use super::expr::{
    callback_kind, carries_fixture, check_unknown_args, is_pending_or_awaited_callback,
};
use super::{expr::has_nested_callback_effect, NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::helpers::{
    self, bind, impl_helper_value, ExpandedArgs, MAX_DEPTH, OPAQUE_SPREAD, UNAWAITED,
};
use crate::test_flow::evaluate::MAX_OBJECT_EXPANSIONS;
use crate::test_flow::{Function, Param, Value};
use std::{path::Path, rc::Rc, sync::Arc};

impl_helper_value!(NavValue<'_>, carries_fixture, callback_kind, Boolean);

impl<'a> NavPass<'a, '_, '_> {
    /// A call of a plain identifier or import that was handed a fixture.
    pub(super) fn call_function(
        &mut self,
        frame: &NavFrame<'a>,
        callee: &Value,
        mut args: ExpandedArgs<'_, NavValue<'a>>,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (name, target) = helpers::resolve(self.modules, frame.file, callee, |id| {
            match frame.bindings.get(&id) {
                Some(NavValue::Imported(file, name)) => Some((*file, *name)),
                _ => None,
            }
        });
        let result = match (name.clone(), target) {
            (Some(name), Some(target)) => target.and_then(|target| {
                if args.opaque_spread {
                    return Err(OPAQUE_SPREAD);
                }
                helpers::with_records(&args.sources, &mut args.evaluated, |value| {
                    Ok(self.eval_value(frame, value, line)?.0)
                })?;
                self.follow(frame, (name, target), &args, line)
            }),
            _ => {
                check_unknown_args(&args.evaluated).map(|()| (NavValue::Other, NavCount::Exact(0)))
            }
        };
        result.inspect_err(|_| self.note_call(name.as_ref()))
    }

    fn follow(
        &mut self,
        frame: &NavFrame<'a>,
        (name, (file, function)): (Arc<str>, (&'a Path, &'a Function)),
        args: &ExpandedArgs<'_, NavValue<'a>>,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        if frame.depth >= MAX_DEPTH {
            return Err("exceeded the helper nesting limit");
        }
        validate_callbacks(self.modules, file, function, &args.evaluated, frame.depth)?;
        let params = bind(&function.params, function.rest, &args.evaluated)?;
        if self.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the helper expansion limit");
        }
        self.object_expansions += 1;
        let static_vals = self
            .modules
            .file_facts(file)
            .map(|facts| &facts.static_values)
            .into_iter()
            .flatten();
        let mut child = NavFrame {
            file,
            bindings: static_vals
                .map(|(&id, val)| (id, helpers::static_to_value(val)))
                .chain(params)
                .collect(),
            object: None,
            call_line: Some(line),
            depth: frame.depth + 1,
            helper: Some(name.clone()),
            execution: frame.execution,
        };
        let outcome = self
            .run_block(&mut child, &function.body)
            .map_err(|(_, reason)| reason)
            .inspect_err(|_| self.note_call(Some(&name)))?;
        let count = outcome.counts.max_any();
        if count != NavCount::Exact(0) {
            if !args.awaited {
                return Err(UNAWAITED);
            }
            self.helpers.insert(name);
        }
        let returned = match returned_value(&outcome) {
            Ok(value) => value,
            Err(false) => NavValue::Other,
            Err(true) => return Err("could not resolve a consistent return value from the helper"),
        };
        if args.awaited && is_pending_or_awaited_callback(&returned) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok((returned, count))
    }

    pub(super) fn call_closure(
        &mut self,
        frame: &NavFrame<'a>,
        closure: Rc<crate::test_flow::evaluate::closure::CallbackClosure<'a, NavValue<'a>>>,
        args: ExpandedArgs<'_, NavValue<'a>>,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        validate_callbacks(
            self.modules,
            closure.file,
            &closure.function,
            &args.evaluated,
            frame.depth,
        )?;
        if !args.awaited {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        if args.opaque_spread {
            return Err(OPAQUE_SPREAD);
        }
        if frame.depth >= MAX_DEPTH || self.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the helper expansion limit");
        }
        self.object_expansions += 1;
        let params = bind(
            &closure.function.params,
            closure.function.rest,
            &args.evaluated,
        )?;
        let static_vals = self
            .modules
            .file_facts(closure.file)
            .map(|facts| &facts.static_values)
            .into_iter()
            .flatten();
        let mut child = NavFrame {
            file: closure.file,
            bindings: static_vals
                .map(|(&id, val)| (id, helpers::static_to_value(val)))
                .chain(closure.captures.clone())
                .chain(params)
                .collect(),
            object: None,
            call_line: Some(line),
            depth: frame.depth + 1,
            helper: frame.helper.clone(),
            execution: frame.execution,
        };
        let outcome = self
            .run_block(&mut child, &closure.function.body)
            .map_err(|(_, reason)| reason)?;
        let count = outcome.counts.max_any();
        let returned = match returned_value(&outcome) {
            Ok(value) => value,
            Err(false) => NavValue::Other,
            Err(true) => return Err("could not resolve a consistent return value from the helper"),
        };
        if is_pending_or_awaited_callback(&returned) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok((returned, count))
    }
}

fn validate_callbacks<'a>(
    modules: &dyn crate::test_flow::evaluate::Modules<'a>,
    file: &'a Path,
    function: &Function,
    args: &[NavValue<'a>],
    depth: u8,
) -> Result<(), &'static str> {
    for (index, arg) in args.iter().enumerate() {
        if has_nested_callback_effect(arg) {
            let inert = matches!(function.params.get(index), Some(Param::Name(symbol, _))
            if crate::test_flow::evaluate::callback_proof::param_is_only_returned(
                function, *symbol,
            ));
            if !inert {
                return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
            }
        }
        if let NavValue::Closure(closure) = arg {
            if closure.kind == crate::test_flow::CallbackKind::Safe {
                continue;
            }
            let valid = matches!(function.params.get(index), Some(Param::Name(symbol, _))
            if crate::test_flow::evaluate::callback_proof::proves_single_use(
                modules, file, function, *symbol, depth + 1,
            ));
            if !valid {
                return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
            }
        }
    }
    Ok(())
}
