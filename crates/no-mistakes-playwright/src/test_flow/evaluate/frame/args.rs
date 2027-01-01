use super::{Effects, Frame, Modules, Object, Runtime};
use crate::test_flow::evaluate::helpers::{self, ExpandedArgs};
use crate::test_flow::Value;
use std::rc::Rc;

impl<'a> Frame<'a> {
    pub(super) fn template_value(
        &self,
        operations: &crate::test_flow::ContainerReferences,
    ) -> Result<Runtime<'a>, &'static str> {
        if self.references_fixture_op(operations) {
            return Err("could not analyze Playwright operations inside a template substitution");
        }
        Ok(Runtime::Other)
    }

    pub(super) fn import_value(
        &self,
        import: &crate::schema::ImportRef,
        modules: &dyn Modules<'a>,
    ) -> Runtime<'a> {
        if modules.expect(self.file, import) {
            Runtime::Expect
        } else if modules.registrar(self.file, import) == Ok(true) {
            Runtime::Registrar
        } else {
            Runtime::Other
        }
    }

    pub(super) fn console_log(
        &self,
        method: &std::sync::Arc<str>,
        args: &[Value],
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let args = self.expand_args(args, false, line, modules, effects)?;
        super::super::check_logged(
            &args.evaluated,
            |value| {
                matches!(
                    value,
                    Runtime::ContainerWithFixture {
                        getter_only: true,
                        ..
                    }
                )
            },
            |items| super::super::calls::unknown(items).map(|_| ()),
        )
        .inspect_err(|_| effects.note_call(Some(method)))?;
        if args
            .evaluated
            .iter()
            .any(super::super::contains_pending_callback)
        {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(Runtime::Other)
    }

    pub(super) fn construct(
        &self,
        callee: &Value,
        raw_args: &[Value],
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let import = match callee {
            Value::Import(import) => Some(import),
            _ => None,
        };
        let target = self.value(callee, line, modules, effects)?;
        let args = self.expand_args(raw_args, false, line, modules, effects)?;
        let Some(constructed) =
            helpers::resolve_object(modules, self.file, import, &args, |value| {
                matches!(value, Runtime::Page(_))
            })?
        else {
            if super::super::calls::is_immediate_call(&target, &args.evaluated) {
                return Err(super::super::handles::INLINE_CALLBACK);
            }
            return Ok(
                if super::super::calls::is_pending_call(&target, &args.evaluated) {
                    Runtime::PendingCallback
                } else {
                    Runtime::Other
                },
            );
        };
        effects.cross_file = true;
        Ok(Runtime::Object(Rc::new(Object {
            file: constructed.file,
            class: constructed.class,
            properties: constructed.properties.into(),
            params: constructed.params,
        })))
    }

    pub(in crate::test_flow::evaluate) fn expand_args<'v>(
        &self,
        args: &'v [Value],
        awaited: bool,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<ExpandedArgs<'v, Runtime<'a>>, &'static str> {
        let mut evaluated = Vec::with_capacity(args.len());
        let mut sources = Vec::with_capacity(args.len());
        let mut opaque_spread = false;
        for arg in args {
            if let Value::Spread(inner) = arg {
                let value = self.value(inner, line, modules, effects)?;
                if let Runtime::Sequence(items) = value {
                    evaluated.extend(items.iter().cloned());
                    sources.extend(std::iter::repeat_n(None, items.len()));
                } else {
                    opaque_spread = true;
                    evaluated.push(value);
                    sources.push(None);
                }
            } else {
                evaluated.push(self.value(arg, line, modules, effects)?);
                sources.push(Some(arg));
            }
        }
        if awaited
            && evaluated
                .iter()
                .any(super::super::calls::has_awaited_callback)
        {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(ExpandedArgs {
            evaluated,
            sources,
            opaque_spread,
            awaited,
        })
    }
}
