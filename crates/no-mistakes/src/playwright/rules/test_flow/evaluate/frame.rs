use super::{Effects, Frame, Modules, Object, Runtime, MAX_OBJECT_EXPANSIONS};
use crate::codebase::testing_analysis::reliability::playwright_provenance::ImportRef;
use crate::fx::FxHashMap;
use crate::playwright::test_flow::{ContainerFacts, ContainerReferences, Statement, Value};
use std::rc::Rc;

impl<'a> Frame<'a> {
    pub(super) fn run(
        &mut self,
        statements: &[Statement],
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, (u32, &'static str)> {
        for statement in statements {
            let (line, value) = match statement {
                Statement::Bind(_, line, value)
                | Statement::Call(line, value)
                | Statement::Return(line, value) => (self.call_line.unwrap_or(*line), value),
            };
            let result = self
                .value(value, Some(line), modules, effects)
                .map_err(|reason| (line, reason))?;
            match statement {
                Statement::Bind(id, _, _) => {
                    self.bindings.insert(*id, result);
                }
                Statement::Return(..) => return Ok(result),
                Statement::Call(..) => {}
            }
        }
        Ok(Runtime::Other)
    }

    pub(super) fn value(
        &self,
        value: &Value,
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        Ok(match value {
            Value::Binding(id) => self.bindings.get(id).cloned().unwrap_or(Runtime::Other),
            Value::Import(import) if modules.expect(self.file, import) => Runtime::Expect,
            Value::Boolean(value) => Runtime::Boolean(*value),
            Value::PopupEvent => Runtime::PopupEvent,
            Value::This => self.object.clone().map_or(Runtime::Other, Runtime::Object),
            Value::Container(container) => {
                self.check_container_operations(container)?;
                let trial = super::trial::resolve_trial(&self.bindings, container.trial);
                if self.references_fixture(&container.references) {
                    Runtime::ContainerWithFixture { trial }
                } else {
                    Runtime::Options(trial)
                }
            }
            Value::Member(owner, name) => {
                match self.value(owner, line, modules, effects)? {
                    Runtime::Object(object) => {
                        if let Some(value) = object.properties.get(name.as_str()) {
                            return Ok(value.clone());
                        }
                        let field = object
                            .class
                            .fields
                            .get(name)
                            .ok_or("could not resolve the page-object field")?;
                        let mut frame = self.in_object(Rc::clone(&object), line, effects)?;
                        frame.bindings.clone_from(&object.params);
                        frame.value(field, line, modules, effects)?
                    }
                    Runtime::ContainerWithFixture { .. } => {
                        return Err("could not resolve a member of a container holding a Playwright fixture");
                    }
                    Runtime::Page(id) if name == "keyboard" => Runtime::Keyboard(id),
                    Runtime::Page(id) if name == "mouse" => Runtime::Mouse(id),
                    assertion @ Runtime::Assertion(_) if name == "not" => assertion,
                    _ => Runtime::Other,
                }
            }
            Value::Call(callee, args, awaited) => {
                self.call(callee, args, *awaited, line, modules, effects)?
            }
            Value::New(import, args) => {
                self.construct(import.as_ref(), args, line, modules, effects)?
            }
            Value::Template(operations) => {
                if self.references_fixture(operations) {
                    return Err(
                        "could not analyze Playwright operations inside a template substitution",
                    );
                }
                Runtime::Other
            }
            _ => Runtime::Other,
        })
    }

    fn check_container_operations(&self, container: &ContainerFacts) -> Result<(), &'static str> {
        if self.references_fixture(&container.operations)
            || container.locator_receivers.iter().any(|receiver| {
                self.bindings.get(receiver).is_some_and(|binding| {
                    super::calls::container_fixture(binding)
                        && !matches!(binding, Runtime::Page(_) | Runtime::Locator(_))
                })
            })
        {
            return Err("could not analyze Playwright operations inside an object or array");
        }
        Ok(())
    }

    fn references_fixture(&self, references: &ContainerReferences) -> bool {
        (references.uses_this && self.object.is_some())
            || references.bindings.iter().any(|id| {
                self.bindings
                    .get(id)
                    .is_some_and(super::calls::container_fixture)
            })
    }

    fn construct(
        &self,
        import: Option<&ImportRef>,
        args: &[Value],
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let args = self.arguments(args, line, modules, effects)?;
        if !args.iter().any(super::calls::carries_fixture) {
            return Ok(Runtime::Other);
        }
        let (file, class) = import
            .and_then(|import| modules.class(self.file, import))
            .ok_or("could not resolve a supported page-object class or constructor")?;
        let properties = class
            .constructor_properties
            .iter()
            .map(|(name, index)| {
                (
                    name.as_str(),
                    args.get(*index).cloned().unwrap_or(Runtime::Other),
                )
            })
            .collect::<FxHashMap<_, _>>();
        if !properties
            .values()
            .any(|property| matches!(property, Runtime::Page(_)))
        {
            return Err("could not bind the page fixture to a page-object constructor property");
        }
        effects.cross_file = true;
        let params = class
            .params
            .iter()
            .filter_map(|(symbol, index)| Some((*symbol, args.get(*index)?.clone())))
            .collect();
        Ok(Runtime::Object(Rc::new(Object {
            file,
            class,
            properties,
            params,
        })))
    }

    pub(super) fn arguments(
        &self,
        args: &[Value],
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Vec<Runtime<'a>>, &'static str> {
        args.iter()
            .map(|arg| self.value(arg, line, modules, effects))
            .collect()
    }

    pub(super) fn in_object(
        &self,
        object: Rc<Object<'a>>,
        line: Option<u32>,
        effects: &mut Effects,
    ) -> Result<Self, &'static str> {
        if self.depth >= 16 {
            return Err("exceeded the page-object nesting limit");
        }
        if effects.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the page-object expansion limit");
        }
        effects.object_expansions += 1;
        Ok(Self {
            file: object.file,
            bindings: FxHashMap::default(),
            object: Some(object),
            call_line: line,
            depth: self.depth + 1,
        })
    }
}
