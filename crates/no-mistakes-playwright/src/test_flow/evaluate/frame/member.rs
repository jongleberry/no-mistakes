use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::evaluate::calls::carries_fixture;

impl<'a> Frame<'a> {
    pub(super) fn member(
        &self,
        receiver: Runtime<'a>,
        name: &str,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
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
            Runtime::Sequence(items) if items.iter().any(carries_fixture) => {
                return Err(
                    "could not resolve a member of a container holding a Playwright fixture",
                );
            }
            Runtime::Record(record) => record.get(name).unwrap_or(Runtime::Other),
            Runtime::UnknownEvent => Runtime::UnknownEvent,
            Runtime::Page(id) if name == "keyboard" => Runtime::Keyboard(id),
            Runtime::Page(id) if name == "mouse" => Runtime::Mouse(id),
            Runtime::OpaqueFixture => Runtime::OpaqueFixture,
            Runtime::OpaqueAssertion if name == "not" => Runtime::OpaqueAssertion,
            assertion @ Runtime::Assertion(_) if name == "not" => assertion,
            _ => Runtime::Other,
        })
    }
}
