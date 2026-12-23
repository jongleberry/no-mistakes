use super::calls::carries_fixture;
use super::helpers::{self, bind, impl_helper_value, Arguments, MAX_DEPTH, UNAWAITED};
use super::{Effects, Frame, Modules, Runtime, MAX_OBJECT_EXPANSIONS};
use crate::test_flow::{Function, Value};
use std::{path::Path, sync::Arc};

mod paths;

impl_helper_value!(Runtime<'_>, carries_fixture, Boolean);

impl<'a> Frame<'a> {
    /// A call of a plain identifier or import that was handed a fixture.
    pub(super) fn call_function(
        &self,
        callee: &Value,
        mut args: Arguments<'_, Runtime<'a>>,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let (name, target) = helpers::resolve(modules, self.file, callee);
        let result = match (name.clone(), target) {
            (Some(name), Some(target)) => target.and_then(|target| {
                helpers::with_records(args.values, &mut args.evaluated, |value| {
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
        args: &Arguments<'_, Runtime<'a>>,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let bindings = bind(&function.params, &args.evaluated)?;
        if self.depth >= MAX_DEPTH {
            return Err("exceeded the helper nesting limit");
        }
        if effects.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the helper expansion limit");
        }
        effects.object_expansions += 1;
        let before = effects.snapshot();
        let navigations = effects.navigations;
        let mut frame = Frame {
            file,
            bindings,
            object: None,
            call_line: line,
            depth: self.depth + 1,
            helper: Some(name.clone()),
        };
        let result = frame
            .run_helper(&function.body, modules, effects)
            .inspect_err(|_| effects.note_call(Some(&name)))?;
        // Single-file lint rules cannot see a navigation inside a helper.
        effects.cross_file |= effects.navigations != navigations;
        if !args.awaited && before != effects.snapshot() {
            return Err(UNAWAITED);
        }
        Ok(result)
    }
}
