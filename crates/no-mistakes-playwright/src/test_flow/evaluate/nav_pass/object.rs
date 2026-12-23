use super::{expr::carries_fixture, NavCount, NavFrame, NavObject, NavPass, NavValue};
use crate::schema::ImportRef;
use crate::test_flow::evaluate::helpers::MAX_DEPTH;
use crate::test_flow::evaluate::MAX_OBJECT_EXPANSIONS;
use crate::test_flow::Value;
use no_mistakes_ts_facts::fx::FxHashMap;
use std::rc::Rc;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_member(
        &mut self,
        frame: &NavFrame<'a>,
        receiver: NavValue<'a>,
        name: &str,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        Ok(match receiver {
            NavValue::Object(object) => {
                if let Some(value) = object.properties.borrow().get(name) {
                    return Ok((value.clone(), NavCount::Exact(0)));
                }
                let (key, field) = object
                    .class
                    .fields
                    .get_key_value(name)
                    .ok_or("could not resolve the page-object field")?;
                let mut child = self.in_object(frame, Rc::clone(&object), line)?;
                child.bindings.extend(object.params.clone());
                let (value, nav) = self.eval_value(&child, field, line)?;
                if matches!(value, NavValue::FrameLocator(_) | NavValue::Locator(_)) {
                    object
                        .properties
                        .borrow_mut()
                        .insert(key.as_str(), value.clone());
                }
                (value, nav)
            }
            NavValue::ContainerWithFixture => {
                return Err(
                    "could not resolve a member of a container holding a Playwright fixture",
                );
            }
            NavValue::Record(record) => (
                record.get(name).unwrap_or(NavValue::Other),
                NavCount::Exact(0),
            ),
            NavValue::UnknownEvent => (NavValue::UnknownEvent, NavCount::Exact(0)),
            NavValue::Page(id) if name == "keyboard" => {
                (NavValue::Keyboard(id), NavCount::Exact(0))
            }
            NavValue::Page(id) if name == "mouse" => (NavValue::Mouse(id), NavCount::Exact(0)),
            NavValue::Assertion if name == "not" => (NavValue::Assertion, NavCount::Exact(0)),
            _ => (NavValue::Other, NavCount::Exact(0)),
        })
    }

    pub(super) fn eval_new(
        &mut self,
        frame: &NavFrame<'a>,
        import: Option<&ImportRef>,
        args: &[Value],
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (args, nav) = self.eval_args(frame, args, line)?;
        if args.iter().any(|arg| matches!(arg, NavValue::UnknownEvent)) {
            return Err("could not resolve the Playwright event name");
        }
        if !args.iter().any(carries_fixture) {
            return Ok((NavValue::Other, nav));
        }
        let (file, class) = import
            .and_then(|import| self.modules.class(frame.file, import))
            .ok_or("could not resolve a supported page-object class or constructor")?;
        let properties = class
            .constructor_properties
            .iter()
            .map(|(name, index)| {
                (
                    name.as_str(),
                    args.get(*index).cloned().unwrap_or(NavValue::Other),
                )
            })
            .collect::<FxHashMap<_, _>>();
        if !properties.values().any(|p| matches!(p, NavValue::Page(_))) {
            return Err("could not bind the page fixture to a page-object constructor property");
        }
        let params = class
            .params
            .iter()
            .filter_map(|(symbol, index)| Some((*symbol, args.get(*index)?.clone())))
            .collect();
        Ok((
            NavValue::Object(Rc::new(NavObject {
                file,
                class,
                properties: properties.into(),
                params,
            })),
            nav,
        ))
    }

    pub(super) fn in_object(
        &mut self,
        frame: &NavFrame<'a>,
        object: Rc<NavObject<'a>>,
        line: u32,
    ) -> Result<NavFrame<'a>, &'static str> {
        if frame.depth >= MAX_DEPTH {
            return Err("exceeded the page-object nesting limit");
        }
        if self.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the page-object expansion limit");
        }
        self.object_expansions += 1;
        let mut bindings = FxHashMap::default();
        if let Some(const_strings) = self.modules.const_strings(object.file) {
            bindings.extend(
                const_strings
                    .iter()
                    .map(|(&id, text)| (id, NavValue::Text(text.clone()))),
            );
        }
        Ok(NavFrame {
            file: object.file,
            bindings,
            object: Some(object),
            call_line: Some(line),
            depth: frame.depth + 1,
            helper: frame.helper.clone(),
        })
    }
}
