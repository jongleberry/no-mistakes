mod values;
use super::handles::{page_event, untracked, PageEvent, INLINE_CALLBACK, UNTRACKED};
use super::helpers::{HelperValue, OPAQUE_SPREAD};
use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::Value;
use values::{
    any_opaque, expect_value, is_fixture_container, is_tracked, page_listener_callback,
    record_user_action, user_action, web_first,
};
pub(super) use values::{
    carries_fixture, check_thrown, has_awaited_callback, has_opaque, is_keyboard_action,
    is_mouse_action, is_opaque, is_pending_call, is_pending_or_awaited_callback,
    tracked_container_fixture, unknown,
};

impl<'a> Frame<'a> {
    pub(super) fn call(
        &self,
        callee: &Value,
        args: &[Value],
        awaited: bool,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let Value::Member(owner, method) = callee else {
            let target = self.value(callee, line, modules, effects)?;
            let expanded = self.expand_args(args, awaited, line, modules, effects)?;
            return match target {
                Runtime::Expect => {
                    if expanded.opaque_spread {
                        return Err(OPAQUE_SPREAD);
                    }
                    Ok(expect_value(expanded.evaluated.first()))
                }
                Runtime::OpaqueFixture => {
                    unknown(&expanded.evaluated)?;
                    if awaited {
                        effects.note_opaque_call(line, self.helper.as_ref());
                    }
                    Ok(Runtime::OpaqueFixture)
                }
                _ if expanded.evaluated.iter().any(carries_fixture) => {
                    self.call_function(callee, expanded, line, modules, effects)
                }
                _ if awaited && is_pending_call(&target, &expanded.evaluated) => {
                    Err(INLINE_CALLBACK)
                }
                _ => {
                    unknown(&expanded.evaluated)?;
                    if awaited && any_opaque(&expanded.evaluated) {
                        effects.note_opaque_call(line, self.helper.as_ref());
                        Ok(Runtime::OpaqueFixture)
                    } else if is_pending_call(&target, &expanded.evaluated) {
                        Ok(Runtime::PendingCallback)
                    } else {
                        Ok(Runtime::Other)
                    }
                }
            };
        };
        let receiver = self.value(owner, line, modules, effects)?;
        let expanded = self.expand_args(args, awaited, line, modules, effects)?;
        if expanded.opaque_spread && is_tracked(&receiver) {
            return Err(OPAQUE_SPREAD);
        }
        self.call_member(
            receiver,
            method,
            (&expanded.evaluated, awaited),
            line,
            modules,
            effects,
        )
    }

    fn call_member(
        &self,
        receiver: Runtime<'a>,
        method: &str,
        invocation: (&[Runtime<'a>], bool),
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let (args, awaited) = invocation;
        if self.helper.is_some() && untracked(receiver.handle(), method) {
            return Err(UNTRACKED);
        }
        if page_listener_callback(&receiver, method, args)
            || (awaited && is_pending_or_awaited_callback(&receiver))
        {
            return Err(INLINE_CALLBACK);
        }
        if awaited && user_action(&receiver, method) {
            record_user_action(effects, &receiver, method, args, line, &self.helper);
            return Ok(Runtime::Other);
        }
        if let Some(locator) = super::locator::chain(&receiver, method, args) {
            return Ok(locator);
        }
        match receiver {
            Runtime::Locator(loc) if matches!(method, "and" | "or") => {
                return if matches!(args, [Runtime::Locator(o)] if loc.same_frame(o)) {
                    Ok(Runtime::Locator(loc.select("composition", args)))
                } else {
                    Err("could not establish a shared page and frame for composed locators")
                };
            }
            Runtime::Locator(loc) if method == "page" => return Ok(Runtime::Page(loc.page)),
            Runtime::Page(_) if method == "context" => return Ok(Runtime::Context),
            Runtime::Page(_) if method == "mainFrame" => {
                return Err("could not analyze navigation or actions through a main frame");
            }
            Runtime::Expect if method == "soft" => return Ok(expect_value(args.first())),
            Runtime::Page(page) if matches!(method, "goto" | "reload") => {
                if !awaited {
                    return Err("could not establish when the navigation promise completes");
                }
                let line = line.ok_or("the navigation location is unavailable")?;
                effects.note_navigation(page, line, self.helper.as_ref());
            }
            Runtime::Page(page) if method == "waitForURL" && awaited => effects.confirm_page(page),
            Runtime::Page(page) if method == "waitForEvent" => {
                let Some(Runtime::Text(event)) = args.first() else {
                    return Ok(Runtime::UnknownEvent);
                };
                if event.as_ref() != "popup" {
                    return match page_event(event) {
                        PageEvent::SamePage if self.helper.is_some() => Ok(Runtime::Page(page)),
                        PageEvent::Frame if self.helper.is_some() => Err(UNTRACKED),
                        _ => Ok(Runtime::Other),
                    };
                }
                if !awaited {
                    return Err("could not establish when the popup promise completes");
                }
                return Ok(effects.new_page());
            }
            Runtime::UnknownEvent => return Err("could not resolve the Playwright event name"),
            Runtime::Context if method == "newPage" => {
                if !awaited {
                    return Err("could not establish when the new page promise completes");
                }
                return Ok(effects.new_page());
            }
            Runtime::Assertion(Some((page, locator))) if awaited && web_first(method, locator) => {
                effects.confirm_page(page);
            }
            Runtime::OpaqueAssertion
                if awaited && (web_first(method, true) || web_first(method, false)) =>
            {
                effects.note_opaque_confirmation(line);
            }
            Runtime::OpaqueFixture => {
                unknown(args)?;
                if awaited {
                    effects.note_opaque_call(line, self.helper.as_ref());
                }
                return Ok(Runtime::OpaqueFixture);
            }
            Runtime::Registrar if method == "step" => {
                return Err("could not analyze Playwright operations inside test.step");
            }
            Runtime::Object(object) => {
                return self.call_object(object, method, invocation, line, modules, effects);
            }
            Runtime::Callback(awaited_uses_param) if method == "bind" => {
                unknown(args).inspect_err(|_| effects.note_call(Some(&method.into())))?;
                return Ok(Runtime::Callback(
                    awaited_uses_param || args.iter().any(is_pending_or_awaited_callback),
                ));
            }
            receiver if is_fixture_container(&receiver) => {
                return Err("could not resolve a call on a container holding a Playwright fixture");
            }
            Runtime::PendingAssertion => {
                return self.call_pending_assertion(method, invocation, effects);
            }
            receiver => {
                if let Runtime::Record(ref record) = receiver {
                    record.escape();
                }
                unknown(args).inspect_err(|_| effects.note_call(Some(&method.into())))?;
                if is_pending_call(&receiver, args) {
                    if awaited {
                        return Err(INLINE_CALLBACK);
                    }
                    return Ok(Runtime::PendingCallback);
                }
                if awaited && any_opaque(args) {
                    effects.note_opaque_call(line, self.helper.as_ref());
                    return Ok(Runtime::OpaqueFixture);
                }
                return Ok(Runtime::Other);
            }
        }
        Ok(Runtime::Other)
    }
}
