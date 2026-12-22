use super::{
    expr::check_unknown_args, template::format_template, NavCount, NavFrame, NavPass, NavValue,
};
use crate::test_flow::evaluate::policy::TemplateMatch;
use crate::test_flow::evaluate::MAX_OBJECT_EXPANSIONS;
use crate::test_flow::Value;
use no_mistakes_ts_facts::fx::FxHashMap;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_call(
        &mut self,
        frame: &NavFrame<'a>,
        callee: &Value,
        args: &[Value],
        awaited: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let Value::Member(owner, method) = callee else {
            let (_, c_nav) = self.eval_value(frame, callee, line)?;
            let (args, a_nav) = self.eval_args(frame, args, line)?;
            check_unknown_args(&args)?;
            return Ok((NavValue::Other, c_nav.add(a_nav)));
        };
        let (receiver, r_nav) = self.eval_value(frame, owner, line)?;
        let (args, a_nav) = self.eval_args(frame, args, line)?;
        let mut total = r_nav.add(a_nav);
        let result = match receiver {
            NavValue::Page if matches!(method.as_str(), "goto" | "reload") => {
                if !awaited {
                    return Err("could not establish when the navigation promise completes");
                }
                total = total.add(NavCount::Exact(1));
                if method == "goto" && !self.policy.disallowed_navigation_targets.is_empty() {
                    self.check_goto_target(args.first(), line)?;
                }
                NavValue::Other
            }
            NavValue::Page if method == "context" => NavValue::Context,
            NavValue::Page if method == "mainFrame" => {
                return Err("could not analyze navigation or actions through a main frame");
            }
            NavValue::Page if method == "waitForEvent" => match args.first() {
                Some(NavValue::Text(ev)) if ev.as_ref() == "popup" => {
                    if !awaited {
                        return Err("could not establish when the popup promise completes");
                    }
                    NavValue::Page
                }
                Some(NavValue::Text(_)) => NavValue::Other,
                _ => NavValue::UnknownEvent,
            },
            NavValue::UnknownEvent => return Err("could not resolve the Playwright event name"),
            NavValue::Context if method == "newPage" => {
                if !awaited {
                    return Err("could not establish when the new page promise completes");
                }
                NavValue::Page
            }
            NavValue::Object(object) => {
                let body = object
                    .class
                    .methods
                    .get(method.as_str())
                    .and_then(Option::as_ref)
                    .ok_or("could not resolve a supported page-object method")?;
                if !awaited || !args.is_empty() {
                    return Err(
                        "the page-object method must be awaited and called without arguments",
                    );
                }
                if frame.depth >= 16 || self.object_expansions >= MAX_OBJECT_EXPANSIONS {
                    return Err("exceeded the page-object expansion limit");
                }
                self.object_expansions += 1;
                let mut child = NavFrame {
                    file: object.file,
                    bindings: FxHashMap::default(),
                    object: Some(object),
                    call_line: Some(line),
                    depth: frame.depth + 1,
                };
                let callee_counts = self.run_block(&mut child, body).map_err(|(_, r)| r)?;
                total = total.add(callee_counts.max_any());
                NavValue::Other
            }
            NavValue::ContainerWithFixture => {
                return Err("could not resolve a call on a container holding a Playwright fixture");
            }
            _ => {
                check_unknown_args(&args)?;
                NavValue::Other
            }
        };
        Ok((result, total))
    }

    fn check_goto_target(
        &mut self,
        arg: Option<&NavValue<'a>>,
        line: u32,
    ) -> Result<(), &'static str> {
        match arg {
            Some(NavValue::Text(target)) => {
                if let Some(pattern) = self.policy.match_exact(target) {
                    self.disallowed_targets
                        .push((line, target.to_string(), pattern.to_string()));
                }
                Ok(())
            }
            Some(NavValue::Template(segments)) => match self.policy.match_template(segments) {
                TemplateMatch::Disallowed(pattern) => {
                    self.disallowed_targets.push((
                        line,
                        format_template(segments),
                        pattern.to_string(),
                    ));
                    Ok(())
                }
                TemplateMatch::Clean => Ok(()),
                TemplateMatch::Incomplete => Err("could not read the Playwright navigation target"),
            },
            _ => Err("could not read the Playwright navigation target"),
        }
    }
}
