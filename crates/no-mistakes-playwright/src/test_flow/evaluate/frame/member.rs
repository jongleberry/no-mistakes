use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::TemplatePart;
use std::sync::Arc;

impl<'a> Frame<'a> {
    pub(super) fn member(
        &self,
        receiver: Runtime<'a>,
        name: &str,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects<'_>,
    ) -> Result<Runtime<'a>, &'static str> {
        Ok(match receiver {
            Runtime::Object(object) => {
                if let Some(value) = object.properties.borrow().get(name) {
                    return Ok(value.clone());
                }
                let (key, field) = object
                    .class
                    .fields
                    .get_key_value(name)
                    .ok_or("could not resolve the page-object field")?;
                let mut frame = self.in_object(std::rc::Rc::clone(&object), line, effects)?;
                frame.bindings.clone_from(&object.params);
                let value = frame.value(field, line, modules, effects)?;
                // Locator fields are initialized once per instance. Never cache an object
                // here, since a field can reference its own receiver.
                if matches!(value, Runtime::FrameLocator(_) | Runtime::Locator(_)) {
                    object
                        .properties
                        .borrow_mut()
                        .insert(key.as_str(), value.clone());
                }
                value
            }
            Runtime::ContainerWithFixture { .. } => {
                return Err(
                    "could not resolve a member of a container holding a Playwright fixture",
                );
            }
            Runtime::UnknownEvent => Runtime::UnknownEvent,
            Runtime::Page(id) if name == "keyboard" => Runtime::Keyboard(id),
            Runtime::Page(id) if name == "mouse" => Runtime::Mouse(id),
            assertion @ Runtime::Assertion(_) if name == "not" => assertion,
            _ => Runtime::Other,
        })
    }

    pub(super) fn eval_template(&self, parts: &[TemplatePart]) -> Runtime<'a> {
        let mut out = String::new();
        for part in parts {
            match part {
                TemplatePart::Text(text) => out.push_str(text),
                TemplatePart::Substitution { binding, raw } => {
                    if let Some(Runtime::Text(text) | Runtime::TemplateText(text)) =
                        binding.and_then(|id| self.bindings.get(&id))
                    {
                        out.push_str(text);
                    } else {
                        out.push_str(raw);
                    }
                }
            }
        }
        Runtime::TemplateText(Arc::from(out))
    }
}
