use super::calls::{
    callback_kind, carries_fixture, has_nested_callback_effect, is_pending_or_awaited_callback,
};
use super::helpers::{
    self, bind, impl_helper_value, ExpandedArgs, MAX_DEPTH, OPAQUE_SPREAD, UNAWAITED,
};
use super::{Effects, Frame, Modules, Runtime, MAX_OBJECT_EXPANSIONS};
use crate::test_flow::{Function, Param, Value};
use std::{path::Path, rc::Rc, sync::Arc};

mod paths;

impl_helper_value!(Runtime<'_>, carries_fixture, callback_kind, Boolean);

impl<'a> Frame<'a> {
    /// A call of a plain identifier or import that was handed a fixture.
    pub(super) fn call_function(
        &self,
        callee: &Value,
        mut args: ExpandedArgs<'_, Runtime<'a>>,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let (name, target) = helpers::resolve(modules, self.file, callee, |id| {
            match self.bindings.get(&id) {
                Some(Runtime::Imported(file, name)) => Some((*file, *name)),
                _ => None,
            }
        });
        let result = match (name.clone(), target) {
            (Some(name), Some(target)) => target.and_then(|target| {
                if args.opaque_spread {
                    return Err(OPAQUE_SPREAD);
                }
                helpers::with_records(&args.sources, &mut args.evaluated, |value| {
                    self.value(value, line, modules, effects)
                })?;
                self.follow((name, target), &args, line, modules, effects)
            }),
            _ => super::calls::unknown(&args.evaluated),
        };
        result.inspect_err(|_| effects.note_call(name.as_ref()))
    }

    fn follow(
        &self,
        (name, (file, function)): (Arc<str>, (&'a Path, &'a Function)),
        args: &ExpandedArgs<'_, Runtime<'a>>,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        if self.depth >= MAX_DEPTH {
            return Err("exceeded the helper nesting limit");
        }
        validate_callbacks(modules, file, function, &args.evaluated, self.depth)?;
        let params = bind(&function.params, function.rest, &args.evaluated)?;
        let static_vals = modules
            .file_facts(file)
            .map(|facts| &facts.static_values)
            .into_iter()
            .flatten();
        let bindings = static_vals
            .map(|(&id, val)| (id, helpers::static_to_value(val)))
            .chain(params)
            .collect();
        if effects.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the helper expansion limit");
        }
        effects.object_expansions += 1;
        // The single-file lint rules skip a test that calls a helper.
        effects.cross_file = true;
        let before = effects.snapshot();
        let mut frame = Frame {
            file,
            bindings,
            object: None,
            call_line: line,
            depth: self.depth + 1,
            helper: Some(name.clone()),
            execution: self.execution,
        };
        let result = frame
            .run_helper(&function.body, modules, effects)
            .inspect_err(|_| effects.note_call(Some(&name)))?;
        if args.awaited && is_pending_or_awaited_callback(&result) {
            return Err(super::handles::INLINE_CALLBACK);
        }
        if !args.awaited && before != effects.snapshot() {
            return Err(UNAWAITED);
        }
        Ok(result)
    }

    pub(super) fn call_closure(
        &self,
        closure: Rc<super::closure::CallbackClosure<'a, Runtime<'a>>>,
        args: ExpandedArgs<'_, Runtime<'a>>,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        validate_callbacks(
            modules,
            closure.file,
            &closure.function,
            &args.evaluated,
            self.depth,
        )?;
        if !args.awaited {
            return Err(super::handles::INLINE_CALLBACK);
        }
        if args.opaque_spread {
            return Err(OPAQUE_SPREAD);
        }
        if self.depth >= MAX_DEPTH {
            return Err("exceeded the helper nesting limit");
        }
        if effects.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the helper expansion limit");
        }
        effects.object_expansions += 1;
        let params = bind(
            &closure.function.params,
            closure.function.rest,
            &args.evaluated,
        )?;
        let static_vals = modules
            .file_facts(closure.file)
            .map(|facts| &facts.static_values)
            .into_iter()
            .flatten();
        let bindings = static_vals
            .map(|(&id, val)| (id, helpers::static_to_value(val)))
            .chain(closure.captures.clone())
            .chain(params)
            .collect();
        let mut frame = Frame {
            file: closure.file,
            bindings,
            object: None,
            call_line: line,
            depth: self.depth + 1,
            helper: self.helper.clone(),
            execution: self.execution,
        };
        let result = frame.run_helper(&closure.function.body, modules, effects)?;
        if is_pending_or_awaited_callback(&result) {
            return Err(super::handles::INLINE_CALLBACK);
        }
        Ok(result)
    }
}

fn validate_callbacks<'a>(
    modules: &dyn Modules<'a>,
    file: &'a Path,
    function: &Function,
    args: &[Runtime<'a>],
    depth: u8,
) -> Result<(), &'static str> {
    for (index, arg) in args.iter().enumerate() {
        if has_nested_callback_effect(arg) {
            let inert = matches!(function.params.get(index), Some(Param::Name(symbol, _))
                if super::callback_proof::param_is_only_returned(function, *symbol));
            if !inert {
                return Err(super::handles::INLINE_CALLBACK);
            }
        }
        if let Runtime::Closure(closure) = arg {
            if closure.kind == crate::test_flow::CallbackKind::Safe {
                continue;
            }
            let valid = matches!(function.params.get(index), Some(Param::Name(symbol, _))
            if super::callback_proof::proves_single_use(
                modules,
                file,
                function,
                *symbol,
                depth + 1,
            ));
            if !valid {
                return Err(super::handles::INLINE_CALLBACK);
            }
        }
    }
    Ok(())
}
