use super::{Effects, Frame, Modules, Runtime};

impl<'a> Frame<'a> {
    pub(super) fn member(
        &self,
        receiver: Runtime<'a>,
        name: &str,
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        Ok(match receiver {
            Runtime::Object(object) => {
                if let Some(value) = object.properties.get(name) {
                    return Ok(value.clone());
                }
                let field = object
                    .class
                    .fields
                    .get(name)
                    .ok_or("could not resolve the page-object field")?;
                let mut frame = self.in_object(std::rc::Rc::clone(&object), line, effects)?;
                frame.bindings.clone_from(&object.params);
                frame.value(field, line, modules, effects)?
            }
            Runtime::ContainerWithFixture { .. } => {
                return Err(
                    "could not resolve a member of a container holding a Playwright fixture",
                );
            }
            Runtime::Page(id) if name == "keyboard" => Runtime::Keyboard(id),
            Runtime::Page(id) if name == "mouse" => Runtime::Mouse(id),
            assertion @ Runtime::Assertion(_) if name == "not" => assertion,
            _ => Runtime::Other,
        })
    }
}
